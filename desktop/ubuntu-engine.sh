#!/bin/sh
# Optional administrator setup on Ubuntu hosts that restrict unprivileged
# namespaces. Run from a verified checkout as the desktop user.
set -eu
test "$(id -u)" != 0 || { echo 'Run as a regular user with sudo access.' >&2; exit 1; }
tag=159.0.8154.112-1
sha=d80a20197637712e6d93d28803e7dc24fff72e567571284d6c6c5a5f3bceff1c
name="ungoogled-chromium-$tag-x86_64_linux.tar.xz"
url="https://github.com/ungoogled-software/ungoogled-chromium-portablelinux/releases/download/$tag/$name"
dest=/opt/cove-chromium-$tag
test ! -e "$dest" || { echo "Review existing $dest before installing." >&2; exit 1; }
localfile=$(mktemp)
trap 'rm -f "$localfile"' EXIT
curl --fail --location --proto '=https' --proto-redir '=https' -o "$localfile" "$url"
echo "$sha  $localfile" | sha256sum --check -
# Only the immutable, independently verified copy enters the system package.
staging=$(sudo mktemp -d /opt/.cove.XXXXXXXX)
trap 'rm -f "$localfile"; sudo rm -rf -- "$staging"' EXIT
sudo install -m 600 "$localfile" "$staging/package"
echo "$sha  $staging/package" | sudo sha256sum --check -
sudo install -d -m 755 "$staging/browser"
sudo tar --no-same-owner --no-same-permissions --strip-components=1 -xJf "$staging/package" -C "$staging/browser"
sudo chmod -R go-w "$staging/browser"
sudo mv -T "$staging/browser" "$dest"
# No wildcard, user-owned program, global sysctl or setuid helper.
policy=/etc/apparmor.d/cove-chromium-$tag
sudo tee "$policy" >/dev/null <<EOF
abi <abi/4.0>,
include <tunables/global>
profile cove-chromium-$tag $dest/chrome flags=(unconfined) {
  userns,
}
EOF
sudo apparmor_parser -r "$policy"
echo "Installed $dest for Cove"
