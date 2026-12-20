#!/bin/sh
set -eu

if [ "$#" -ne 2 ] && [ "$#" -ne 4 ]; then
    printf 'Usage: %s WEB_IMAGE RELAY_IMAGE [WEB_DIST LINUX_RELAY_BINARY]\n' "$0" >&2
    exit 2
fi

context=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
repo=$(CDPATH='' cd -- "$context/../.." && pwd)
web_image="$1"
relay_image="$2"
dist="${3:-$repo/crates/app/dist}"
binary="${4:-$repo/target/release/e6-relay}"
engine="${E6PAINT_CONTAINER_ENGINE:-docker}"

if [ ! -f "$dist/index.html" ] || [ ! -f "$dist/deployment.js" ]; then
    printf 'Build the e6paint web distribution into %s first\n' "$dist" >&2
    exit 1
fi
if [ ! -f "$binary" ] || [ "$(od -An -N4 -tx1 "$binary" | tr -d ' \n')" != 7f454c46 ]; then
    printf 'Expected a Linux ELF relay binary at %s\n' "$binary" >&2
    exit 1
fi

case "$engine" in
    docker) set -- docker buildx build --load ;;
    podman) set -- podman build ;;
    *) printf 'Use docker or podman for E6PAINT_CONTAINER_ENGINE\n' >&2; exit 2 ;;
esac

relay_context=$(mktemp -d)
trap 'rm -rf -- "$relay_context"' EXIT
cp "$binary" "$relay_context/e6-relay"

"$@" --target web --build-context "web-dist=$dist" --tag "$web_image" "$context"
"$@" --target relay --build-context "relay-bin=$relay_context" --tag "$relay_image" "$context"
