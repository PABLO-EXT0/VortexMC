#!/usr/bin/env bash
# check_size.sh <folder>: fails when the folder would not fit on GitHub Pages (1 GB per published site, 100 MiB per
# file in git; figures from GitHub's documentation, 2026-11-29). SITE_LIMIT, FILE_LIMIT, FILE_WARN: bytes.
set -euo pipefail
DIR="$1"
SITE_LIMIT="${SITE_LIMIT:-1000000000}"
FILE_LIMIT="${FILE_LIMIT:-104857600}"
FILE_WARN="${FILE_WARN:-52428800}"
total=0 largest=0 largest_name="" bad=0
while IFS= read -r -d '' f; do
  n=$(stat -c %s "$f")
  total=$((total + n))
  if [ "$n" -gt "$largest" ]; then largest=$n largest_name="${f#"$DIR"/}"; fi
  if [ "$n" -gt "$FILE_LIMIT" ]; then echo "TOO LARGE for git: ${f#"$DIR"/} ($n bytes)"; bad=1
  elif [ "$n" -gt "$FILE_WARN" ]; then echo "warning, over git's soft limit: ${f#"$DIR"/} ($n bytes)"; fi
done < <(find "$DIR" -type f -print0)
echo "Size: $((total / 1000000)) MB of $((SITE_LIMIT / 1000000)) MB; largest file $((largest / 1000000)) MB ($largest_name)"
if [ "$total" -gt "$SITE_LIMIT" ]; then echo "TOO LARGE for one site"; bad=1; fi
exit "$bad"
