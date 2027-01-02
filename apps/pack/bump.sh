#!/bin/bash
# Gives every app the same new version: apps/pack/bump.sh 0.6.0
# It is written in four places (TV, phone and computer, Home, and the locks that name Home). The watches, Apple TV, Roku and the pages for LG and Samsung take it from there when they are built.
set -euo pipefail
repo=$(cd "$(dirname "$0")/../.." && pwd); v=${1:-}; cd "$repo"
[[ $v =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Usage: apps/pack/bump.sh 0.6.0"; exit 1; }
up() { perl -0pi -e "$1" "$2"; }                          # the numbers that stores count with go up by one
up 's/(versionCode )(\d+)/$1.($2+1)/e; s/(versionName \x27)[^\x27]+/${1}'"$v"'/' app/build.gradle
up 's/^version: [0-9.]+\+(\d+)/"version: '"$v"'+".($1+1)/me' apps/lectusplay/pubspec.yaml
up 's/^(version = ")[^"]+/${1}'"$v"'/m' apps/home/Cargo.toml
for l in apps/home apps/lectusplay/rust; do up 's/(name = "lectusplay-home"\nversion = ")[^"]+/${1}'"$v"'/' "$l/Cargo.lock"; done
apps/pack/version.sh "v$v"; git diff --stat
