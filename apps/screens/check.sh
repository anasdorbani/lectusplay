#!/bin/bash
# Looks whether the oldest TV that counts (Chromium 53, docs/screens.md) knows everything apps/screens is written with: syntax, functions and styles.
# The tools come from npm once, into .toolchain/screens. Usage: apps/screens/check.sh
set -e
here=$(cd "$(dirname "$0")" && pwd); T=$here/../../.toolchain/screens
[ -d "$T/check/node_modules/doiuse" ] || { mkdir -p "$T/check"; npm install --prefix "$T/check" --no-audit --no-fund --ignore-scripts --silent eslint@10.17.0 eslint-plugin-es-x@10.1.0 eslint-plugin-compat@7.0.2 globals@17.15.1 doiuse@6.0.6 postcss@8.5.35; }
exec node "$here/check.mjs" "$(cd "$T/check" && pwd)"
