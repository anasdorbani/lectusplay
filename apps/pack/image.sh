#!/bin/bash
# The Docker image of LectusPlay Home, for amd64 and arm64, around the programs that home.sh and ffmpeg_home.sh already built: apps/pack/image.sh [push]
# It uses apps/home/Dockerfile, but instead of its first part (which compiles) the ready program: the files in out/.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../.." && pwd); out=${OUT:-$repo/out}; name=ghcr.io/anasdorbani/lectusplay-home; v=$("$here/version.sh" 2>/dev/null)
w=$(mktemp -d); trap 'command rm -rf "$w"' EXIT
for p in amd64:x64 arm64:arm64; do
  a=${p%:*}; mkdir -p "$w/$a/empty/data" "$w/$a/licences"; install -m 755 "$out/lectusplay-home-linux-${p#*:}" "$w/$a/lectusplay-home"
  install -m 755 "$out/ffmpeg-linux-${p#*:}" "$w/$a/ffmpeg"; install -m 644 "$out/ffmpeg-licence.txt" "$w/$a/licences/ffmpeg.txt"; install -m 644 "$here/musl.sh" "$here/ffmpeg_home.sh" "$w/$a/licences/"
  docker buildx build --load --provenance=false --platform "linux/$a" --build-context "build=$w/$a" -f "$repo/apps/home/Dockerfile" -t "$name:$v-$a" \
    --label org.opencontainers.image.source=https://github.com/anasdorbani/lectusplay --label "org.opencontainers.image.version=$v" --label "org.opencontainers.image.licenses=MIT AND LGPL-2.1-or-later" "$repo"
  docker image inspect -f '{{.Os}}/{{.Architecture}} {{.Size}} bytes' "$name:$v-$a"
done
c=$(docker run -d --rm --read-only "$name:$v-amd64"); ok=; for _ in $(seq 40); do docker exec "$c" /lectusplay-home check && { ok=1; break; }; sleep .25; done; docker logs "$c"; docker exec "$c" /ffmpeg -hide_banner -L | head -3 || ok=; docker kill "$c" >/dev/null
[ -n "$ok" ] || { echo "::error::The image does not run"; exit 1; }
[ "${1:-}" = push ] || { echo "Not pushed."; exit 0; }
for a in amd64 arm64; do docker push "$name:$v-$a"; done
# One name for both, under the exact version, the main one, and what "docker pull" takes by itself.
docker buildx imagetools create -t "$name:$v" -t "$name:${v%%.*}" -t "$name:latest" "$name:$v-amd64" "$name:$v-arm64"
