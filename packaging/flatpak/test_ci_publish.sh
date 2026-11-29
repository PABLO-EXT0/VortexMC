#!/usr/bin/env bash
# Self-check for ci_publish.sh with a throwaway key and a local publishing repository. Needs a built repository
# (SOURCE_REPO, default dist/flatpak/repo). No network.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
export SOURCE_REPO="${SOURCE_REPO:-$HERE/../../dist/flatpak/repo}"
T="$(mktemp -d)"
trap 'for h in "$T"/k*; do GNUPGHOME="$h" gpgconf --kill gpg-agent >/dev/null 2>&1 || true; done; rm -rf "$T"' EXIT
newkey() { # folder -> prints the armored private key
  mkdir -m 700 "$1"
  GNUPGHOME="$1" gpg --batch --quiet --pinentry-mode loopback --passphrase throwaway --quick-gen-key test rsa2048 sign never
  GNUPGHOME="$1" gpg --batch --pinentry-mode loopback --passphrase throwaway --armor --export-secret-keys test
}
A="$(newkey "$T/k1")" B="$(newkey "$T/k2")"
git init -q --bare -b main "$T/target.git"
git clone -q "$T/target.git" "$T/seed" 2>/dev/null
git -C "$T/seed" -c user.name=t -c user.email=t@example.invalid commit -q --allow-empty -m start
git -C "$T/seed" push -q origin HEAD:main
export TARGET="file://$T/target.git"
run() { FLATPAK_GPG_KEY="$1" FLATPAK_GPG_PASSPHRASE="$2" "$HERE/ci_publish.sh" 2>&1; }
refused() { # expected text, key, passphrase
  if out=$(run "$2" "$3"); then echo "FAIL: accepted"; exit 1; fi
  grep -qF -- "$1" <<<"$out" || { echo "FAIL: said: $out"; exit 1; }
}
refused "missing secrets in the release environment: FLATPAK_GPG_KEY FLATPAK_GPG_PASSPHRASE" "" ""
refused "does not open the signing key" "$A" wrong
run "$A" throwaway >/dev/null     # first publish
run "$A" throwaway >/dev/null     # an update on top of it
refused "not the key the published repository is signed with" "$B" throwaway
[ "$(git --git-dir="$T/target.git" rev-list --count main)" = 3 ] || { echo "FAIL: expected two release commits"; exit 1; }
git clone -q "$T/target.git" "$T/check"
mkdir -p "$T/check/repo/"{refs/heads,refs/mirrors,refs/remotes,tmp/cache}
ostree --repo="$T/check/repo" rev-parse app/space.vortexmc.VortexMC/x86_64/stable >/dev/null
test -s "$T/check/repo/summary.sig"
echo "ci_publish.sh: ok"
