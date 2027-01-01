#!/bin/sh
# Builds dist/: a .tar.gz, a .deb and SHA256SUMS. Usage: packaging/build.sh
# Run it on the oldest system to support, because the programs need at least its glibc.
set -eu
cd "$(dirname "$0")/.."
SHPOOL=0.11.8
version=$(sed -n 's/^version = "\(.*\)"/\1/p' aide/Cargo.toml | head -1)
target=${CARGO_TARGET_DIR:-$PWD/dist/target}
export CARGO_TARGET_DIR="$target"
name=aide-$version-x86_64-linux
tree=dist/$name

(cd aide && cargo build --release --locked)
[ -x "dist/shpool-$SHPOOL/bin/shpool" ] || cargo install shpool --version $SHPOOL --locked --root "dist/shpool-$SHPOOL"

rm -rf "$tree" dist/deb dist/*.tar.gz dist/*.deb
install -Dm755 "$target/release/aide" "$tree/bin/aide"
install -Dm755 "dist/shpool-$SHPOOL/bin/shpool" "$tree/lib/aide/shpool"
strip "$tree/bin/aide" "$tree/lib/aide/shpool"
install -Dm644 packaging/aide.desktop "$tree/share/applications/aide.desktop"
install -Dm644 aide/icon.svg "$tree/share/icons/hicolor/scalable/apps/aide.svg"
install -Dm644 aide/icon.png "$tree/share/icons/hicolor/256x256/apps/aide.png"
for f in LICENSE NOTICE README.md DOCS/USER_MANUAL.md aide/fonts/OFL.txt; do install -Dm644 $f "$tree/share/doc/aide-bin/$(basename $f)"; done
shpool_source=$(ls -d "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/shpool-$SHPOOL | head -1)
python3 packaging/licenses.py aide "$shpool_source" > "$tree/share/doc/aide-bin/THIRD-PARTY-LICENSES"
tar -C dist --owner=0 --group=0 -czf "dist/$name.tar.gz" "$name"

mkdir -p dist/deb/DEBIAN dist/deb/usr
cp -r "$tree/." dist/deb/usr/
cat > dist/deb/DEBIAN/control <<EOF
Package: aide-bin
Version: $version
Architecture: amd64
Maintainer: kc01-8 <kc01-8@users.noreply.github.com>
Installed-Size: $(du -sk dist/deb/usr | cut -f1)
Depends: libc6 (>= 2.35), libgcc-s1, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libx11-6, libx11-xcb1, libxcursor1, libxi6, git
Recommends: fonts-dejavu-core, xdg-utils
Conflicts: aide
Section: devel
Priority: optional
Homepage: https://github.com/kc01-8/AIDE
Description: Run Claude Code agents side by side
 Runs up to four Claude Code agents on one Git project, each in its own
 worktree, with a live timeline. Needs Claude Code.
EOF
dpkg-deb --build --root-owner-group dist/deb "dist/aide-bin_${version}_amd64.deb"
(cd dist && sha256sum ./*.tar.gz ./*.deb | sed 's| \./| |' > SHA256SUMS && cat SHA256SUMS)
