#!/bin/sh
# Optional per-user association. Run from the extracted release directory.
set -eu
cd "$(dirname "$0")"
test -x ./cove || { echo 'Keep register-linux.sh beside the cove executable.' >&2; exit 1; }
case "$PWD" in
  *\"*|*\\*|*%*|*'$'*|*'`'*|*'
'*) echo 'Choose a directory without shell or desktop entry metacharacters.' >&2; exit 1;;
esac
dest="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
mkdir -p "$dest"
file="$dest/org.covebrowser.desktop"
cat > "$file" <<EOF
[Desktop Entry]
Version=1.0
Type=Application
Name=Cove
GenericName=Web Browser
Comment=Browse in Spaces without an account
Categories=Network;WebBrowser;
Icon=web-browser
Exec="$PWD/cove" %U
Terminal=false
MimeType=x-scheme-handler/http;x-scheme-handler/https;
EOF
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$dest"
fi
printf 'Registered %s\nChoose Cove in your desktop default applications settings.\n' "$file"
