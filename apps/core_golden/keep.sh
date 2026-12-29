#!/bin/bash
# Packs fresh questions and answers from <folder> into data/, which is what cargo test compares with. The 55,000 titles are left out: 17 MB.
set -e
here=$(cd "$(dirname "$0")" && pwd); cd "$1"
for f in names.out order.out $(find sets -type f ! -path 'sets/big/*'); do mkdir -p "$here/data/$(dirname "$f")"; gzip -9nc "$f" > "$here/data/$f.gz"; done
du -sh "$here/data"
