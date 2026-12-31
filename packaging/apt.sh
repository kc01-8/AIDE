#!/bin/sh
# Makes a signed apt source of dist/*.deb in a folder. Usage: APT_GPG_KEY=... packaging/apt.sh FOLDER
set -eu
cd "$(dirname "$0")/.."
site=$1
GNUPGHOME=$(mktemp -d)
export GNUPGHOME
trap 'rm -rf "$GNUPGHOME"' EXIT
printf '%s\n' "$APT_GPG_KEY" | gpg --batch --quiet --import
rm -rf "$site"
mkdir -p "$site/pool" "$site/dists/stable/main/binary-amd64"
cp dist/*.deb "$site/pool/"
gpg --export > "$site/aide.gpg"
cd "$site"
apt-ftparchive packages pool > dists/stable/main/binary-amd64/Packages
gzip -k9 dists/stable/main/binary-amd64/Packages
apt-ftparchive -o APT::FTPArchive::Release::Origin=AIDE -o APT::FTPArchive::Release::Suite=stable \
  -o APT::FTPArchive::Release::Codename=stable -o APT::FTPArchive::Release::Architectures=amd64 \
  -o APT::FTPArchive::Release::Components=main release dists/stable > Release
mv Release dists/stable/Release
gpg --batch --yes --clearsign -o dists/stable/InRelease dists/stable/Release
gpg --batch --yes --detach-sign --armor -o dists/stable/Release.gpg dists/stable/Release
cat > index.html <<'EOF'
<!DOCTYPE html><meta charset="utf-8"><title>AIDE for Debian and Ubuntu</title>
<pre>sudo curl -fsSLo /usr/share/keyrings/aide.gpg https://kc01-8.github.io/AIDE/aide.gpg
echo "deb [signed-by=/usr/share/keyrings/aide.gpg arch=amd64] https://kc01-8.github.io/AIDE stable main" | sudo tee /etc/apt/sources.list.d/aide.list
sudo apt update && sudo apt install aide-bin</pre>
EOF
