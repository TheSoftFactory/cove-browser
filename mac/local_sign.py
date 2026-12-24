"""One local Mac signing identity. Never change a login keychain or trust settings."""

import hashlib
import os
import secrets
import subprocess
import sys
import tempfile
from pathlib import Path

support = Path.home() / "Library/Application Support"
home = support / "CoveBuild"
if not home.exists() and (support / "CoveLabBuild").exists():
    home = support / "CoveLabBuild"
chain = home / "Signing.keychain-db"


def checked(*cmd, **opts):
    return subprocess.check_output(cmd, **opts)


def security(command):
    # The ephemeral passwords never appear in process arguments or diagnostics.
    run = subprocess.run(
        ["/usr/bin/security", "-i"],
        input=(command + "\n").encode(),
        capture_output=True,
        check=False,
        cwd=home,
    )
    if run.returncode or b"SecKeychain" in run.stderr or b"SecItem" in run.stderr:
        raise RuntimeError("Local identity operation failed: " + command.split()[0])


def valid(path):
    return (
        not path.is_symlink()
        and path.stat().st_uid == os.getuid()
        and not (path.stat().st_mode & 0o077)
    )


def create():
    os.umask(0o077)
    home.mkdir(mode=0o700, exist_ok=False)
    passwd = secrets.token_hex(32)
    (home / "unlock").write_text(passwd)
    with tempfile.TemporaryDirectory(dir=home) as temp:
        tmp = Path(temp)
        (tmp / "request.cnf").write_text("""[req]
prompt=no
distinguished_name=name
x509_extensions=sign
[name]
CN=Cove Local Development
[sign]
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature
extendedKeyUsage=critical,codeSigning
subjectKeyIdentifier=hash
""")
        secret = secrets.token_hex(32)
        env = dict(os.environ, COVE_EPHEMERAL=secret)
        checked(
            "/usr/bin/openssl",
            "req",
            "-x509",
            "-newkey",
            "rsa:3072",
            "-sha256",
            "-days",
            "1825",
            "-keyout",
            "key.pem",
            "-passout",
            "env:COVE_EPHEMERAL",
            "-out",
            "cert.pem",
            "-config",
            "request.cnf",
            cwd=tmp,
            env=env,
            stderr=subprocess.DEVNULL,
        )
        checked(
            "/usr/bin/openssl",
            "pkcs12",
            "-export",
            "-inkey",
            "key.pem",
            "-in",
            "cert.pem",
            "-out",
            "sign.p12",
            "-passin",
            "env:COVE_EPHEMERAL",
            "-passout",
            "env:COVE_EPHEMERAL",
            cwd=tmp,
            env=env,
        )
        cert = checked(
            "/usr/bin/openssl", "x509", "-in", "cert.pem", "-outform", "DER", cwd=tmp
        )
        (home / "fingerprint").write_text(hashlib.sha1(cert).hexdigest().upper())
        # Use a fully qualified path to prevent creation under Library/Keychains.
        import shlex

        original = shlex.split(
            checked("/usr/bin/security", "list-keychains", "-d", "user").decode()
        )
        try:
            security(f'create-keychain -p {passwd} "{chain}"')
            security(
                f'import "{tmp}/sign.p12" -x -k "{chain}" -P {secret} -T /usr/bin/codesign'
            )
            security(
                f'set-key-partition-list -S apple-tool:,apple: -s -k {passwd} "{chain}"'
            )
        finally:
            current = shlex.split(
                checked("/usr/bin/security", "list-keychains", "-d", "user").decode()
            )
            if str(chain) in current and str(chain) not in original:
                checked(
                    "/usr/bin/security",
                    "list-keychains",
                    "-d",
                    "user",
                    "-s",
                    *(p for p in current if p != str(chain)),
                )
        chain.chmod(0o600)
    print("Cove local identity created")


def sign(args):
    import re

    if not all(valid(p) for p in (home, chain, home / "unlock", home / "fingerprint")):
        raise SystemExit("Expected a private local signing directory")
    passwd = (home / "unlock").read_text()
    fingerprint = (home / "fingerprint").read_text()
    if not re.fullmatch("[0-9a-f]{64}", passwd) or not re.fullmatch(
        "[0-9A-F]{40}", fingerprint
    ):
        raise SystemExit("Invalid local identity configuration")
    security(f'unlock-keychain -p {passwd} "{chain}"')
    try:
        subprocess.run(
            [
                "/usr/bin/codesign",
                "--force",
                "--timestamp=none",
                "--keychain",
                str(chain),
                "--sign",
                fingerprint,
                *args,
            ],
            check=True,
        )
    finally:
        security(f'lock-keychain "{chain}"')


if __name__ == "__main__":
    if sys.argv[1:] == ["--create"]:
        create()
    elif sys.argv[1:]:
        sign(sys.argv[1:])
    else:
        raise SystemExit("Choose --create or provide the artifact to sign")
