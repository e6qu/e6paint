#!/bin/sh
set -eu

if [ "$#" -ne 2 ]; then
    printf 'Usage: %s WEB_IMAGE RELAY_IMAGE\n' "$0" >&2
    exit 2
fi

web_image="$1"
relay_image="$2"
engine="${E6PAINT_CONTAINER_ENGINE:-docker}"
prefix="e6paint-smoke-$$"
monitor_token="local-container-smoke-monitoring-token"

cleanup() {
    "$engine" rm -f "$prefix-web" "$prefix-external" "$prefix-relay" "$prefix-invalid" \
        "$prefix-restored-web" "$prefix-restored-relay" >/dev/null 2>&1 || true
    "$engine" network rm "$prefix" >/dev/null 2>&1 || true
    "$engine" volume rm "$prefix" "$prefix-restored" >/dev/null 2>&1 || true
}
trap cleanup EXIT

"$engine" network create "$prefix" >/dev/null
"$engine" volume create "$prefix" >/dev/null
expect_relay_failure() {
    message="$1"
    shift
    "$engine" run -d --name "$prefix-invalid" "$@" "$relay_image" >/dev/null
    attempt=0
    while [ "$("$engine" inspect --format '{{.State.Running}}' "$prefix-invalid")" = true ]; do
        attempt=$((attempt + 1))
        if [ "$attempt" -ge 10 ]; then
            printf 'The relay started without its required storage: %s\n' "$message" >&2
            exit 1
        fi
        sleep 1
    done
    if [ "$("$engine" inspect --format '{{.State.ExitCode}}' "$prefix-invalid")" -eq 0 ]; then
        printf 'The relay should have rejected the storage configuration\n' >&2
        exit 1
    fi
    "$engine" logs "$prefix-invalid" 2>&1 | grep -Fq "$message"
    "$engine" rm "$prefix-invalid" >/dev/null
}

expect_relay_failure 'Mount persistent relay storage'
expect_relay_failure 'Relay storage is missing its .e6paint-volume marker' \
    -e E6PAINT_REQUIRE_VOLUME_MARKER=1 --mount "type=volume,source=$prefix,target=/var/lib/e6paint"

"$engine" run -d --name "$prefix-relay" --network "$prefix" --network-alias relay \
    -p 127.0.0.1::8481 -e E6PAINT_MONITORING_ADDR=0.0.0.0:8481 \
    -e "E6PAINT_MONITORING_TOKEN=$monitor_token" \
    --mount "type=volume,source=$prefix,target=/var/lib/e6paint" "$relay_image" >/dev/null
"$engine" run -d --name "$prefix-web" --network "$prefix" -p 127.0.0.1::8080 \
    -e E6PAINT_PUBLIC_RELAY_URL=self -e E6PAINT_RELAY_UPSTREAM=http://relay:8480 "$web_image" >/dev/null
"$engine" run -d --name "$prefix-external" -p 127.0.0.1::9090 \
    -e PORT=9090 -e E6PAINT_PUBLIC_RELAY_URL=https://relay.example.com "$web_image" >/dev/null

port=$("$engine" port "$prefix-web" 8080/tcp | cut -d: -f2)
external_port=$("$engine" port "$prefix-external" 9090/tcp | cut -d: -f2)
base="http://127.0.0.1:$port"
external_base="http://127.0.0.1:$external_port"

wait_http() {
    attempt=0
    until curl -fsS --max-time 2 "$1/healthz" >/dev/null 2>&1; do
        attempt=$((attempt + 1))
        if [ "$attempt" -ge 20 ]; then
            curl -fsS --max-time 2 "$1/healthz"
            return 1
        fi
        sleep 1
    done
}

wait_http "$base"
wait_http "$external_base"
curl -fsS "$base/me" | grep -q 'id="profile"'
curl -fsS "$base/" | grep -q 'deployment.js'
curl -fsS "$base/deployment.js" | grep -q 'relay: "self"'
curl -fsSI "$base/deployment.js" | tr -d '\r' | grep -Eiq '^cache-control: no-store$'
curl -fsS "$external_base/deployment.js" | grep -q 'relay: "https://relay.example.com"'

room=$(curl -fsS -X POST "$base/rooms")
room_id=$(printf '%s' "$room" | python3 -c 'import json,sys; print(json.load(sys.stdin)["room_id"])')
token=$(printf '%s' "$room" | python3 -c 'import json,sys; print(json.load(sys.stdin)["read_token"])')
monitor_port=$("$engine" port "$prefix-relay" 8481/tcp | cut -d: -f2)
observation="http://127.0.0.1:$monitor_port/monitoring/observation"
test "$(curl -sS --max-time 5 -o /dev/null -w '%{http_code}' "$observation")" = 401
curl -fsS --max-time 5 -H "Authorization: Bearer $monitor_token" "$observation" |
    python3 -c '
import json
import sys

body = json.load(sys.stdin)
schema_ok = body["schema_version"] == "e6qu.monitoring/v2"
room_count = body["resources"][0]["metrics"][0]["value"]
sys.exit(not (schema_ok and room_count == 1))
'

websocket() {
    python3 - "$1" "$room_id" "$token" <<'PY'
import base64
import os
import socket
import sys
from urllib.parse import quote

port, room, token = sys.argv[1:]
key = base64.b64encode(os.urandom(16)).decode("ascii")
with socket.create_connection(("127.0.0.1", int(port)), timeout=3) as sock:
    request = (
        f"GET /ws/{quote(room)}?token={quote(token)} HTTP/1.1\r\n"
        f"Host: 127.0.0.1:{port}\r\n"
        "Connection: Upgrade\r\nUpgrade: websocket\r\n"
        f"Sec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
    )
    sock.sendall(request.encode("ascii"))
    with sock.makefile("rb") as stream:
        status = stream.readline()
        if not status.startswith(b"HTTP/1.1 101 "):
            raise SystemExit(f"WebSocket upgrade failed: {status!r}")
        while (line := stream.readline()) != b"\r\n":
            if not line:
                raise SystemExit("Incomplete WebSocket upgrade")
        header = stream.read(2)
        if len(header) != 2 or header[0] != 0x82:
            raise SystemExit("Expected a binary room snapshot")
        length = header[1] & 0x7f
        if length == 126:
            length = int.from_bytes(stream.read(2))
        elif length == 127:
            length = int.from_bytes(stream.read(8))
        if length == 0 or stream.read(length)[:1] != b"\x03":
            raise SystemExit("Expected the relay's room snapshot tag")
PY
}

wait_websocket() {
    attempt=0
    until websocket "$1"; do
        attempt=$((attempt + 1))
        [ "$attempt" -lt 10 ] || return 1
        sleep 1
    done
}

websocket "$port"
"$engine" exec "$prefix-relay" e6-relay backup /var/lib/e6paint/rooms.backup
"$engine" stop --time 12 "$prefix-relay" >/dev/null
test "$("$engine" inspect --format '{{.State.ExitCode}}' "$prefix-relay")" -eq 0
"$engine" start "$prefix-relay" >/dev/null
wait_websocket "$port"

"$engine" volume create "$prefix-restored" >/dev/null
"$engine" run --rm \
    --mount "type=volume,source=$prefix-restored,target=/var/lib/e6paint" \
    --mount "type=volume,source=$prefix,target=/backup,readonly" \
    "$relay_image" restore /backup/rooms.backup
"$engine" run -d --name "$prefix-restored-relay" --network "$prefix" --network-alias restored-relay \
    --mount "type=volume,source=$prefix-restored,target=/var/lib/e6paint" "$relay_image" >/dev/null
"$engine" run -d --name "$prefix-restored-web" --network "$prefix" -p 127.0.0.1::8080 \
    -e E6PAINT_PUBLIC_RELAY_URL=self -e E6PAINT_RELAY_UPSTREAM=http://restored-relay:8480 "$web_image" >/dev/null
restored_port=$("$engine" port "$prefix-restored-web" 8080/tcp | cut -d: -f2)
wait_http "http://127.0.0.1:$restored_port"
wait_websocket "$restored_port"
printf 'Web configuration, relay monitoring, WebSocket upgrade, restart and backup recovery passed.\n'
