#!/bin/sh
set -eu

fail() {
    printf '%s\n' "$1" >&2
    exit 1
}

matches() {
    [ "$(printf '%s' "$1" | wc -l)" -eq 0 ] && printf '%s\n' "$1" | grep -Eq "$2"
}

export E6PAINT_SITE_ADDRESS="${E6PAINT_SITE_ADDRESS:-:${PORT:-8080}}"
relay="${E6PAINT_PUBLIC_RELAY_URL:-}"
upstream="${E6PAINT_RELAY_UPSTREAM:-}"

# These are interpolated as single configuration literals.
matches "$E6PAINT_SITE_ADDRESS" '^(:[0-9]{1,5}|[a-zA-Z0-9][a-zA-Z0-9.-]*)$' ||
    fail 'E6PAINT_SITE_ADDRESS must be a hostname or :port'
if [ -n "$relay" ] && [ "$relay" != self ]; then
    matches "$relay" '^https://[a-zA-Z0-9][a-zA-Z0-9.-]*(:[0-9]{1,5})?$' ||
        fail 'E6PAINT_PUBLIC_RELAY_URL must be an HTTPS origin or self'
fi

mkdir -p /run/e6paint
printf 'window.e6paintDeployment = {relay: "%s"};\n' "$relay" > /run/e6paint/deployment.js
: > /run/e6paint/relay.caddy
if [ -n "$upstream" ]; then
    matches "$upstream" '^http://[a-zA-Z0-9][a-zA-Z0-9.-]*:[0-9]{1,5}$' ||
        fail 'E6PAINT_RELAY_UPSTREAM must be an internal HTTP origin with an explicit port'
    {
        printf '@relay path /rooms /ws/*\n'
        printf 'handle @relay {\n  reverse_proxy %s\n}\n' "$upstream"
    } > /run/e6paint/relay.caddy
fi

exec caddy run --config /etc/caddy/Caddyfile --adapter caddyfile
