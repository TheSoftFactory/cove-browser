# Local WebAuthn verification

Use the test on a computer you control with a disposable browser profile. This interactive test requires Node.js 22 or later. Node is only used for the test server. The application runs without it.

From the repository root, install the locked test dependencies and run the check with the path to the executable inside the app.

```sh
npm ci --prefix tools/webauthn --ignore-scripts
node tools/webauthn/check.mjs /absolute/path/Cove.app/Contents/MacOS/cove
```

For Windows or Linux, give the path to the built executable instead. The server binds to IPv4 loopback on a random port. It opens a temporary Cove profile at a localhost origin. Only approve a credential operation on localhost.

1. Choose **Passkey**, then **Create test passkey**. Verify the system prompt and follow the device instructions. Choose **Sign in** to verify a fresh challenge. The passkey test requires a discoverable credential and user verification.
2. For a physical device, choose **USB security key** and use the connected security key for both operations. This case requests cross-platform attachment, discourages resident credentials and prefers user verification. Only report a hardware pass if you actually used the key.
3. Confirm both verified results in the server terminal. API detection or a prompt alone is insufficient. A failure or cancellation can have several causes. Avoid repeated attempts or guessing a device PIN.
4. Quit the test app. The server holds verification state in memory for up to 20 minutes. Delete the **Cove browser test** credential in your password manager or device manager when finished. Deleting a browser profile does not remove authenticator credentials.

The test uses SimpleWebAuthn to verify challenges, RP ID, expected origin and signatures. No application account, website password or authenticator private key goes to the test server. The server must receive the public registration and signed assertion to verify them. It logs only outcomes and the local address. This test does not establish third-party provider compatibility.
