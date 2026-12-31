#!/bin/sh
# Builds one AUR package from this checkout instead of from GitHub. As root, for throwaway Arch containers.
# Usage: packaging/aur/build.sh aide-bin|aide-git FOLDER. aide-bin needs dist/ from packaging/build.sh.
set -eu
cd "$(dirname "$0")/../.."
name=$1 out=$2 here=$PWD
version=$(sed -n 's/^version = "\(.*\)"/\1/p' aide/Cargo.toml | head -1)
id builder >/dev/null 2>&1 || useradd -m builder
work=$(mktemp -d)
cp "packaging/aur/$name/PKGBUILD" "$work/"
if [ "$name" = aide-bin ]; then
  cp dist/*.tar.gz "$work/"
  sed -i "s/^pkgver=.*/pkgver=$version/; s/^sha256sums=.*/sha256sums=('SKIP')/" "$work/PKGBUILD"
else
  # The checkout belongs to another user than root.
  git config --global --add safe.directory '*'
  git clone -q --bare "$here" "$work/source.git"
  sed -i "s|git+\$url.git|git+file://$work/source.git|" "$work/PKGBUILD"
fi
mkdir -p "$out"
chown -R builder "$work" "$out"
# Its dependencies, but for shpool, which is itself in the AUR and only needed to run.
bash -c '. "$1"; printf "%s\n" "${depends[@]}" "${makedepends[@]}"' - "$work/PKGBUILD" | grep -vx shpool |
  xargs pacman -S --noconfirm --needed >/dev/null
su builder -c "cd '$work' && PKGDEST='$out' makepkg --nodeps --noconfirm"
