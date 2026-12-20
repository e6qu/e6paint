#!/bin/sh
set -eu

data=/var/lib/e6paint
if ! awk -v path="$data" '$5 == path { found = 1 } END { exit !found }' /proc/self/mountinfo; then
    printf 'Mount persistent relay storage at %s\n' "$data" >&2
    exit 1
fi

case "$(stat -f -c %T "$data")" in
    nfs*|cifs|smb*|fuse*|9p|virtiofs|tmpfs|ramfs|overlayfs)
        printf 'Relay storage must be a local filesystem on persistent storage\n' >&2
        exit 1
        ;;
esac

if [ "${E6PAINT_REQUIRE_VOLUME_MARKER:-0}" = 1 ] && [ ! -f "$data/.e6paint-volume" ]; then
    printf 'Relay storage is missing its .e6paint-volume marker\n' >&2
    exit 1
fi

export E6PAINT_RELAY_DB="$data/relay.db"
export SQLITE_TMPDIR="$data"
exec e6-relay "$@"
