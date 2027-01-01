#!/bin/sh
# Pushes PKGBUILDs to the AUR for the version in aide/Cargo.toml. As root in an Arch container.
# Usage: AUR_SSH_KEY=... packaging/aur/publish.sh PACKAGE... Needs dist/ from packaging/build.sh.
set -eu
cd "$(dirname "$0")/../.."
root=$PWD
version=$(sed -n 's/^version = "\(.*\)"/\1/p' aide/Cargo.toml | head -1)
sum=$(sha256sum "dist/aide-$version-x86_64-linux.tar.gz" | cut -d' ' -f1)
id builder >/dev/null 2>&1 || useradd -m builder
keys=$(mktemp -d)
trap 'rm -rf "$keys"' EXIT
(umask 077; printf '%s\n' "$AUR_SSH_KEY" > "$keys/key")
# From https://aur.archlinux.org, under "SSH fingerprints".
echo 'aur.archlinux.org ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIEuBKrPzbawxA/k2g6NcyV5jmqwJ2s+zpgZGZ7tpLIcN' > "$keys/hosts"
export GIT_SSH_COMMAND="ssh -i $keys/key -o IdentitiesOnly=yes -o UserKnownHostsFile=$keys/hosts"
for name in "$@"; do
  work=$(mktemp -d)
  git clone -q "ssh://aur@aur.archlinux.org/$name.git" "$work/repo"
  cd "$work/repo"
  # Files of a former package under the same name.
  git rm -qr --ignore-unmatch .
  cp "$root/packaging/aur/$name/PKGBUILD" .
  sed -i "s/^pkgver=.*/pkgver=$version/" PKGBUILD
  [ "$name" = aide-bin ] && sed -i "s/^sha256sums=.*/sha256sums=('$sum')/" PKGBUILD
  chown -R builder "$work"
  su builder -c "cd '$work/repo' && makepkg --printsrcinfo" > "$work/info"
  mv "$work/info" .SRCINFO
  chown -R "$(id -u)" "$work"
  git add PKGBUILD .SRCINFO
  if git diff --cached --quiet; then echo "$name: nothing new"; continue; fi
  git -c user.name=kc01-8 -c user.email=kc01-8@users.noreply.github.com commit -qm "$version"
  git push -q origin HEAD:master
  echo "$name: $version"
done
