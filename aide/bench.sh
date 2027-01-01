#!/bin/sh
# Measures four agents on a private virtual display.
# Usage: ./bench.sh [agent|tui|flood|typing] [plain|images|fisheye] [options]
cd "$(dirname "$0")" || exit
name=${1:-agent}
look=${2:-plain}
[ $# -gt 0 ] && shift
[ $# -gt 0 ] && shift
dir=$(mktemp -d)
: > "$dir/look.toml"
[ "$look" != fisheye ] || echo "fisheye = true" > "$dir/look.toml"
if [ "$look" = images ]; then
    magick -size 1920x1080 plasma:navy-orange "$dir/one.png"
    magick -size 960x540 plasma:green-yellow "$dir/two.png"
    cat > "$dir/look.toml" <<T
[background]
image = "one.png"
[agent.bravo]
image = "two.png"
opacity = 0.8
[agent.charlie]
color = "#000000"
opacity = 0.5
T
fi
Xvfb :97 -screen 0 1920x1080x24 >/dev/null 2>&1 &
server=$!
sleep 0.5
env -u WAYLAND_DISPLAY DISPLAY=:97 timeout "${LIMIT:-30}" \
    target/release/aide --bench "$name" --size 1920x1080 --settings "$dir/look.toml" "$@"
kill $server
wait $server 2>/dev/null
rm -r "$dir"
