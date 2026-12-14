#!/bin/sh
# Prints the sha256 over the input set listed in docs/screenshot.inputs (POSIX tools only; identical on macOS and Linux).
# Per file: sha256 of its content with CR removed; the "<hash>  <path>" lines are sorted with LC_ALL=C; the result is the sha256 of that list.
set -eu
cd "$(dirname "$0")/.."
export LC_ALL=C
entries=$(sed -e 's/#.*//' -e 's/[[:space:]]*$//' -e '/^$/d' docs/screenshot.inputs)
for p in $entries; do [ -e "$p" ] || { echo "screenshot.inputs: missing $p" >&2; exit 2; }; done
printf '%s\n' "$entries" | while IFS= read -r p; do
  if [ -d "$p" ]; then find "$p" -type f; else echo "$p"; fi
done | sort -u | while IFS= read -r f; do
  printf '%s  %s\n' "$(tr -d '\r' < "$f" | shasum -a 256 | cut -d' ' -f1)" "$f"
done | sort -k2 | shasum -a 256 | cut -d' ' -f1
