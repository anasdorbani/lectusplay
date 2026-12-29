#!/bin/bash
# Installs ffmpeg on GitHub's Ubuntu, for the tests. The packages stay in .toolchain/debs, which is kept between runs: the servers of Ubuntu sometimes take minutes, or hang.
set -uo pipefail
d=$(cd "$(dirname "$0")/../.." && pwd)/.toolchain/debs; mkdir -p "$d/partial"
if ls "$d"/*.deb > /dev/null 2>&1; then
  sudo dpkg --force-unsafe-io -i "$d"/*.deb > /dev/null && ffmpeg -version | head -1 && exit 0
  echo "::notice::The kept packages do not fit this Ubuntu any more"; sudo rm -f "$d"/*.deb
fi
apt=(apt-get -yq -o Acquire::Retries=2 -o Acquire::http::Timeout=10 -o Acquire::https::Timeout=10 -o "Dir::Cache::archives=$d" -o APT::Sandbox::User=root)
# A server that crawls is left after a while and asked again; what came already stays, so each try gets further.
known=
for _ in 1 2 3 4 5 6 7 8; do
  [ -n "$known" ] || { sudo timeout 60 "${apt[@]}" update > /dev/null && known=1; }
  [ -z "$known" ] || { sudo timeout 90 "${apt[@]}" --no-install-recommends --download-only install ffmpeg && break; }
  echo "::warning::Ubuntu's servers are slow or do not answer. Once more."; sleep 3
done
sudo "${apt[@]}" --no-install-recommends install ffmpeg
sudo rm -rf "$d/partial" "$d/lock"; sudo chown -R "$(id -u):$(id -g)" "$d"
ffmpeg -version | head -1
