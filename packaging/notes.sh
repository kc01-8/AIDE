#!/bin/sh
# Prints the release notes of a version: the part of DOCS/CHANGELOG.md under its "Released" mark.
# Fails if the version is not the one in aide/Cargo.toml, or has no mark.
# Usage: packaging/notes.sh VERSION
set -eu
cd "$(dirname "$0")/.."
have=$(sed -n 's/^version = "\(.*\)"/\1/p' aide/Cargo.toml | head -1)
[ "$have" = "$1" ] || { echo "aide/Cargo.toml has version $have, not $1" >&2; exit 1; }
notes=$(awk -v mark="<!-- released $1 -->" '
  $0 == mark { on = 1; next }
  /^<!-- released / || /^<!-- Entry format/ { on = 0 }
  on' DOCS/CHANGELOG.md)
[ -n "$notes" ] || { echo "DOCS/CHANGELOG.md has no line <!-- released $1 --> above its entries" >&2; exit 1; }
echo "$notes"
