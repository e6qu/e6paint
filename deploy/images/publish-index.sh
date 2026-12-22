#!/usr/bin/env bash
set -euo pipefail

tag=$1
digests=$2
shift 2
for component in "$@"; do
  repository="ghcr.io/$GITHUB_REPOSITORY-$component"
  image="$repository:$tag"
  amd64=$(cat "$digests-amd64/$component")
  arm64=$(cat "$digests-arm64/$component")
  docker buildx imagetools create --tag "$image" "$repository@$amd64" "$repository@$arm64"
  docker buildx imagetools inspect "$image" --raw |
    jq -e --arg amd64 "$amd64" --arg arm64 "$arm64" '
      [.manifests[] | [.platform.os, .platform.architecture, .digest]] | sort ==
      [["linux", "amd64", $amd64], ["linux", "arm64", $arm64]]'
done
