// Local interactive WebAuthn verification. State lives only for this process.
import { createServer } from 'node:http';
import { randomBytes } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import {
  generateRegistrationOptions,
  verifyRegistrationResponse,
  generateAuthenticationOptions,
  verifyAuthenticationResponse,
} from '@simplewebauthn/server';
if (process.argv.length !== 3) throw Error('Specify the Cove executable to test');
const rpID = 'localhost',
  userID = randomBytes(32),
  nonce = randomBytes(24).toString('hex');
const bundle = readFileSync(
  new URL('./node_modules/@simplewebauthn/browser/dist/bundle/index.umd.min.js', import.meta.url),
);
let challenge, credential, origin;
const html = `<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content="width=device-width">
<title>Cove · Passkey check</title>
<style>body{font:16px/1.55 -apple-system,system-ui;color:#1c343d;background:#f1f6f7;margin:0;display:grid;place-items:center;min-height:100vh} main{max-width:550px;padding:28px 38px;background:white;border:1px solid #d2e2e3;border-radius:22px;box-shadow:0 12px 45px #164b4d0d} h1{font-size:30px;line-height:1.1;letter-spacing:-.8px}small{color:#187067;font-weight:600}button{background:#095f58;color:white;border:0;padding:12px 17px;border-radius:9px;font:inherit;font-weight:600;cursor:pointer}button:disabled{opacity:.45;cursor:default}#out{padding:14px 16px;background:#edf6f4;border-radius:10px}label{display:block;margin-bottom:15px}select{font:inherit;padding:4px}footer{font-size:14px;color:#485e68}</style>
<main><small>COVE &nbsp; / &nbsp; LOCALHOST</small><h1>Test a passkey</h1>
<p>Create a test credential, then sign in to confirm that this browser and the authenticator work together.</p>
<label>Method &nbsp;<select id=mode><option value=passkey>Passkey</option><option value=security>USB security key</option></select></label>
<button id=register>1 &nbsp; Create test passkey</button> <button disabled id=login>2 &nbsp; Sign in</button>
<p id=out role=status>Waiting for you to start.</p>
<footer>Only approve a request for <b>localhost</b>. You can delete the “Cove browser test” credential in your password manager afterward. This test never needs your website password.</footer></main>
<script src="/library"></script><script nonce="${nonce}">
const el=id=>document.getElementById(id);
const statusText=t=>el('out').textContent=t;
async function request(path,data){
 const r=await fetch('/'+path,{method:'POST',headers:{'Content-Type':'application/json','X-Local-Test':'${nonce}'},body:JSON.stringify(data)});
 if(!r.ok)throw Error('Verification failed');
 return r.json();
}
async function test(step){
 const create=step==='create';
 el('register').disabled=el('login').disabled=el('mode').disabled=true;
 statusText('Follow the system prompt for localhost…');
 try{
  const optionsJSON=await request(step,{kind:el('mode').value});
  const response=await (create?SimpleWebAuthnBrowser.startRegistration({optionsJSON}):SimpleWebAuthnBrowser.startAuthentication({optionsJSON}));
  await request('verify',response);
  el('login').disabled=false;
  statusText(create?'Credential verified. Select Sign in to finish.':'Success. The local server verified your sign-in. You may close this window.');
 }catch(e){
  const reason=e.cause?.name || e.name;
  statusText('Could not finish ('+reason+'). '+String(e.message).slice(0,180));
  await request('error',{reason}).catch(()=>{});
  if(!create)el('login').disabled=false;
 }finally{el('register').disabled=el('mode').disabled=false}
}
el('register').onclick=()=>test('create');el('login').onclick=()=>test('get');
el('mode').onchange=()=>{el('register').textContent=el('mode').value==='security'?'1  Register security key':'1  Create test passkey';el('login').disabled=true};
</script></html>`;
const server = createServer(async (req, res) => {
  const fail = () => {
    res.writeHead(400);
    res.end();
  };
  res.setHeader('Cache-Control', 'no-store');
  res.setHeader('Referrer-Policy', 'no-referrer');
  res.setHeader(
    'Content-Security-Policy',
    `default-src 'none'; script-src 'self' 'nonce-${nonce}'; style-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'`,
  );
  if ('http://' + req.headers.host !== origin) return fail();
  if (req.method === 'GET' && ['/', '/library'].includes(req.url)) {
    res.setHeader('Content-Type', req.url === '/' ? 'text/html; charset=utf-8' : 'application/javascript');
    return res.end(req.url === '/' ? html : bundle);
  }
  if (req.method !== 'POST' || req.headers.origin !== origin || req.headers['x-local-test'] !== nonce)
    return fail();
  try {
    let text = '';
    for await (const chunk of req) {
      text += chunk;
      if (text.length > 65536) return fail();
    }
    let input = JSON.parse(text),
      result = { ok: true };
    if (req.url === '/create') {
      const key = input.kind === 'security';
      credential = null;
      result = await generateRegistrationOptions({
        rpName: 'Cove browser test',
        rpID,
        userID,
        userName: 'Cove browser test',
        attestationType: 'none',
        timeout: 90000,
        authenticatorSelection: key
          ? {
              authenticatorAttachment: 'cross-platform',
              residentKey: 'discouraged',
              userVerification: 'preferred',
            }
          : { residentKey: 'required', userVerification: 'required' },
      });
      challenge = { op: 'create', value: result.challenge, uv: !key, at: Date.now() };
    } else if (req.url === '/get' && credential) {
      result = await generateAuthenticationOptions({
        rpID,
        userVerification: credential.uv ? 'required' : 'preferred',
        timeout: 90000,
        allowCredentials: [{ id: credential.value.id, transports: credential.value.transports }],
      });
      challenge = { op: 'get', value: result.challenge, uv: credential.uv, at: Date.now() };
    } else if (req.url === '/verify' && challenge) {
      const expected = challenge;
      challenge = null;
      if (Date.now() - expected.at > 120000) return fail();
      const options = {
        response: input,
        expectedChallenge: expected.value,
        expectedOrigin: origin,
        expectedRPID: rpID,
        requireUserVerification: expected.uv,
      };
      if (expected.op === 'create') {
        const check = await verifyRegistrationResponse(options);
        if (!check.verified || !check.registrationInfo) return fail();
        credential = { value: check.registrationInfo.credential, uv: expected.uv };
        console.log('PASS verified registration');
      } else {
        const check = await verifyAuthenticationResponse({ ...options, credential: credential.value });
        if (!check.verified) return fail();
        credential.value.counter = check.authenticationInfo.newCounter;
        console.log('PASS verified sign-in');
      }
    } else if (req.url === '/error') {
      challenge = null;
      console.log(
        'Client outcome',
        [
          'NotAllowedError',
          'SecurityError',
          'InvalidStateError',
          'NotSupportedError',
          'AbortError',
          'TypeError',
        ].includes(input.reason)
          ? input.reason
          : 'unavailable',
      );
    } else return fail();
    res.setHeader('Content-Type', 'application/json');
    res.end(JSON.stringify(result));
  } catch {
    console.log('Verification did not complete');
    fail();
  }
});
server.listen(0, '127.0.0.1', () => {
  origin = 'http://localhost:' + server.address().port;
  const profile = mkdtempSync(join(tmpdir(), 'cove-keys-'));
  const app = spawn(resolve(process.argv[2]), [origin], {
    env: { ...process.env, COVE_LAB_ROOT: profile },
    stdio: 'ignore',
  });
  console.log('Local check ready', origin);
  app.once('exit', () => {
    server.close();
    rmSync(profile, { recursive: true, force: true });
  });
  app.once('error', () => {
    console.error('Could not launch the specified Cove executable');
    server.close();
    rmSync(profile, { recursive: true, force: true });
  });
  setTimeout(
    () => {
      challenge = credential = null;
      server.close();
    },
    20 * 60 * 1000,
  ).unref();
});
