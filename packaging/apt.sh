#!/bin/sh
# Makes a signed apt source of dist/*.deb in a folder, together with the website. Usage: APT_GPG_KEY=... packaging/apt.sh FOLDER
set -eu
cd "$(dirname "$0")/.."
site=$1
# The folder is emptied first, and the website's own files are in site/.
[ "$(realpath -m "$site")" != "$PWD/site" ] || { echo "$site has the website's source: choose another folder" >&2; exit 1; }
GNUPGHOME=$(mktemp -d)
export GNUPGHOME
trap 'rm -rf "$GNUPGHOME"' EXIT
printf '%s\n' "$APT_GPG_KEY" | gpg --batch --quiet --import
rm -rf "$site"
packaging/site.sh "$site"
mkdir -p "$site/pool" "$site/dists/stable/main/binary-amd64"
cp dist/*.deb "$site/pool/"
# Not exported here: older versions of GnuPG can write a key in a way that Debian 13 refuses.
cp packaging/aide.gpg "$site/"
cd "$site"
apt-ftparchive packages pool > dists/stable/main/binary-amd64/Packages
gzip -k9 dists/stable/main/binary-amd64/Packages
apt-ftparchive -o APT::FTPArchive::Release::Origin=AIDE -o APT::FTPArchive::Release::Suite=stable \
  -o APT::FTPArchive::Release::Codename=stable -o APT::FTPArchive::Release::Architectures=amd64 \
  -o APT::FTPArchive::Release::Components=main release dists/stable > Release
mv Release dists/stable/Release
gpg --batch --yes --clearsign -o dists/stable/InRelease dists/stable/Release
gpg --batch --yes --detach-sign --armor -o dists/stable/Release.gpg dists/stable/Release
