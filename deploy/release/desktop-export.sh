#!/usr/bin/env bash
# Exercise the released binary's native file chooser on an isolated X display.
set -Eeuo pipefail

desktop=$(realpath "$1")
work=$(mktemp -d)
export E6PAINT_BOARD_DIR="$work/board"
export E6PAINT_PORT=7456
export E6PAINT_API_TOKEN
E6PAINT_API_TOKEN=$(openssl rand -hex 32)
export DBUS_SESSION_BUS_ADDRESS="unix:path=$work/isolated-bus"

cd "$work"
"$desktop" --api >"$work/desktop.log" 2>&1 &
desktop_pid=$!
cleanup() {
    kill "$desktop_pid" 2>/dev/null || true
    sleep 1
    kill -KILL "$desktop_pid" 2>/dev/null || true
    wait "$desktop_pid" 2>/dev/null || true
    cd /
    rm -rf -- "$work"
}
trap cleanup EXIT
trap 'cat "$work/desktop.log"' ERR

board() {
    curl --silent --show-error --fail --max-time "${2:-10}" \
        -H "Authorization: Bearer $E6PAINT_API_TOKEN" \
        -H 'Content-Type: application/json' --data "$1" \
        http://127.0.0.1:7456/api/v1/command
}

for _ in {1..20}; do
    if board '{"op":"read"}' 2 >/dev/null 2>&1; then
        break
    fi
    kill -0 "$desktop_pid"
    sleep 1
done
board '{"op":"reset_local","confirm":true}' >/dev/null
board '{"op":"create","kind":"Rect","bounds":{"min":{"x":10,"y":10},"max":{"x":120,"y":80}},"text":"Desktop export check"}' >/dev/null
main_window=$(timeout 10s xdotool search --sync --onlyvisible --limit 1 --name '^e6paint$')

save_artwork() {
    local shortcut=$1 output=$2 dialog
    xdotool windowfocus --sync "$main_window" key --clearmodifiers "$shortcut"
    dialog=$(timeout 10s xdotool search --sync --onlyvisible --limit 1 --class zenity)
    xdotool windowfocus --sync "$dialog" key --clearmodifiers ctrl+l ctrl+a
    xdotool type --clearmodifiers "$work/$output"
    xdotool key --clearmodifiers Return
    for _ in {1..30}; do
        if [[ -s "$work/$output" ]]; then
            return
        fi
        sleep 0.2
    done
    return 1
}

save_artwork ctrl+e exported.svg
save_artwork ctrl+shift+e exported.png
python3 - <<'PY'
from pathlib import Path
from xml.etree import ElementTree

ns = "{http://www.w3.org/2000/svg}"
svg = ElementTree.parse("exported.svg").getroot()
assert svg.tag == f"{ns}svg" and svg.find(f"{ns}rect") is not None
label = " ".join("".join(line.itertext()) for line in svg.iter(f"{ns}text"))
assert label == "Desktop export check"
assert Path("exported.png").read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
assert not Path("board/board.svg").exists()
assert not Path("board/board.png").exists()
PY
