#!/bin/bash
# Runs a command, and once more after a while when a server of libraries refused a download: GitHub's computers share their addresses, and Maven Central then answers "429 Too Many Requests".
# What came already is kept, so each try gets further. Any other failure counts at once. Usage: apps/pack/again.sh COMMAND...
set -uo pipefail
log=$(mktemp); trap 'command rm -f "$log"' EXIT
for wait in 20 45 90 180 0; do
  "$@" 2>&1 | tee "$log"; s=${PIPESTATUS[0]}
  [ "$s" != 0 ] && [ $wait != 0 ] && grep -qE "status code (429|5[0-9][0-9])|Too Many Requests|Could not (GET|HEAD|download)|Failed to fetch maven artifact|Unable to resolve artifact" "$log" || exit "$s"
  echo "::warning::A download was refused. Again in $wait s."; sleep $wait
done
