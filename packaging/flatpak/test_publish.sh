#!/usr/bin/env bash
# Self-check for publish.sh's refusals and check_size.sh. Needs no build, key or network.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT
refused() { # expected text, then the command
  local want="$1"; shift
  if out=$("$@" 2>&1); then echo "FAIL: accepted: $*"; exit 1; fi
  grep -qF -- "$want" <<<"$out" || { echo "FAIL: '$*' said: $out"; exit 1; }
}
refused "set GPG_KEY" env -u GPG_KEY OUT="$T/o" "$HERE/publish.sh"
refused "only made for http://127.0.0.1" env OUT="$T/o" "$HERE/publish.sh" --local-test https://flatpak.vortexmc.space
refused "only made for http://127.0.0.1" env OUT="$T/o" "$HERE/publish.sh" --local-test http://127.0.0.1.example.com:80
refused "no secret key" env GPG_KEY=no-such-key-0000 GNUPGHOME="$T" OUT="$T/o" "$HERE/publish.sh"
refused "has no app/" env OUT="$T/o" SOURCE_REPO="$T/none" "$HERE/publish.sh" --local-test http://127.0.0.1:1
[ ! -e "$T/o" ] || { echo "FAIL: a refused run wrote files"; exit 1; }
mkdir "$T/site"; head -c 3000 /dev/zero > "$T/site/a"; head -c 2000 /dev/zero > "$T/site/b"
"$HERE/check_size.sh" "$T/site" >/dev/null
refused "TOO LARGE for git: a" env FILE_LIMIT=2500 "$HERE/check_size.sh" "$T/site"
refused "TOO LARGE for one site" env SITE_LIMIT=4000 "$HERE/check_size.sh" "$T/site"
echo "publish.sh and check_size.sh: ok"
