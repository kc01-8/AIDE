#!/bin/sh
# Copies the apt source that is online into a folder, so that the website can change without a release.
# Usage: packaging/apt-copy.sh FOLDER VERSION. Fails unless it is signed with our key, whole, and has that version.
set -eu
site=$1 version=$2
from=${AIDE_SITE:-https://kc01-8.github.io/AIDE}
key=${AIDE_KEY:-6F07B2A7DAD38B8B621CB6295089AF4027915E0B}
mkdir -p "$site/dists/stable/main/binary-amd64" "$site/pool"
cd "$site"
get() { curl -fsS --retry 3 -o "$1" "$from/$1"; }
get aide.gpg
for f in InRelease Release Release.gpg main/binary-amd64/Packages main/binary-amd64/Packages.gz; do get "dists/stable/$f"; done
[ "$(gpg --batch --show-keys --with-colons aide.gpg | awk -F: '$1 == "fpr" { print $10; exit }')" = "$key" ]
gpgv --keyring "$PWD/aide.gpg" dists/stable/InRelease
gpgv --keyring "$PWD/aide.gpg" dists/stable/Release.gpg dists/stable/Release
(cd dists/stable && awk '/^SHA256:/ { on = 1; next } /^[^ ]/ { on = 0 } on && $3 ~ /Packages/ { print $1 "  " $3 }' Release | sha256sum -c)
packages=dists/stable/main/binary-amd64/Packages
# For ten minutes after a release, the older one can still be online.
grep -qx "Version: $version" $packages
awk '$1 == "Filename:" { print $2 }' $packages | while read -r f; do get "$f"; done
awk '$1 == "Filename:" { f = $2 } $1 == "SHA256:" { print $2 "  " f }' $packages | sha256sum -c
