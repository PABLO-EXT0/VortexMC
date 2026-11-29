#!/usr/bin/env bash
# Turn the repository build.sh made into the folder to host. Creates no key and uploads nothing.
#   GPG_KEY=<key id> packaging/flatpak/publish.sh
#   packaging/flatpak/publish.sh --local-test http://127.0.0.1:8765      (unsigned, this computer only)
# Settings: BASE_URL (https://flatpak.vortexmc.space), OUT (dist/flatpak/publish), SOURCE_REPO (dist/flatpak/repo),
# SOURCE_BRANCH (stable). Keep OUT between releases: it holds the history that makes updates small.
set -euo pipefail
ID=space.vortexmc.VortexMC
BRANCH=stable
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
OUT="${OUT:-$ROOT/dist/flatpak/publish}"
SOURCE_REPO="${SOURCE_REPO:-$ROOT/dist/flatpak/repo}"
SOURCE_REF="app/$ID/x86_64/${SOURCE_BRANCH:-$BRANCH}"
BASE_URL="${BASE_URL:-https://flatpak.vortexmc.space}"
die() { echo "publish.sh: $*" >&2; exit 1; }

SIGN=()
KEYLINE=""
if [ "${1:-}" = --local-test ]; then
  BASE_URL="${2:-}"
  [[ "$BASE_URL" =~ ^http://(127\.0\.0\.1|localhost):[0-9]+$ ]] \
    || die "an unsigned repository is only made for http://127.0.0.1:<port> or http://localhost:<port>"
else
  [ $# = 0 ] || die "unknown argument: $1"
  [ -n "${GPG_KEY:-}" ] || die "set GPG_KEY to the signing key's id (README.md, Publishing), or use --local-test"
  gpg --list-secret-keys "$GPG_KEY" >/dev/null 2>&1 || die "no secret key '$GPG_KEY' in this keyring"
  [[ "$BASE_URL" =~ ^https:// ]] || die "BASE_URL must be https://"
  SIGN=(--gpg-sign="$GPG_KEY")
  KEYLINE="GPGKey=$(gpg --export "$GPG_KEY" | base64 -w0)"
fi
BASE_URL="${BASE_URL%/}"
ostree --repo="$SOURCE_REPO" rev-parse "$SOURCE_REF" >/dev/null 2>&1 \
  || die "$SOURCE_REPO has no $SOURCE_REF: run packaging/flatpak/build.sh first"
VERSION="$(sed -n '/^\[workspace.package\]/,/^version/s/^version *= *"\(.*\)"/\1/p' "$ROOT/Cargo.toml")"

mkdir -p "$OUT"
[ -d "$OUT/repo/objects" ] || ostree --repo="$OUT/repo" init --mode=archive
# Only the app: no debug symbols or sources.
flatpak build-commit-from --src-repo="$SOURCE_REPO" --src-ref="$SOURCE_REF" --subject="VortexMC $VERSION" \
  "${SIGN[@]}" --no-update-summary "$OUT/repo" "app/$ID/x86_64/$BRANCH"
# --prune-depth=2: this release and the two before it stay downloadable.
flatpak build-update-repo --title=VortexMC --comment="VortexMC, a Minecraft launcher" \
  --homepage=https://vortexmc.space --default-branch="$BRANCH" --generate-static-deltas --prune --prune-depth=2 \
  "${SIGN[@]}" "$OUT/repo"

write() { # file, then the lines; the key line is left out of an unsigned test
  local file="$1"; shift
  { printf '%s\n' "$@"; if [ -n "$KEYLINE" ]; then echo "$KEYLINE"; fi; } > "$file"
}
write "$OUT/vortexmc.flatpakrepo" "[Flatpak Repo]" "Title=VortexMC" "Url=$BASE_URL/repo/" \
  "Homepage=https://vortexmc.space" "Comment=VortexMC, a Minecraft launcher" \
  "Icon=https://vortexmc.space/img/icon.svg" "DefaultBranch=$BRANCH"
write "$OUT/$ID.flatpakref" "[Flatpak Ref]" "Name=$ID" "Branch=$BRANCH" "Title=VortexMC" "IsRuntime=false" \
  "Url=$BASE_URL/repo/" "SuggestRemoteName=vortexmc" "Homepage=https://vortexmc.space" \
  "RuntimeRepo=https://dl.flathub.org/repo/flathub.flatpakrepo"
touch "$OUT/.nojekyll"   # GitHub Pages: serve the files as they are
HOST="${BASE_URL#*://}"; HOST="${HOST%%/*}"
if [[ "$BASE_URL" =~ ^https:// && "$HOST" != *.github.io ]]; then echo "$HOST" > "$OUT/CNAME"; fi

# GitHub Pages and git limits: 1 GB per site, 100 MiB per file (warning above 50 MiB).
"$HERE/check_size.sh" "$OUT"

echo
echo "Ready in $OUT (nothing was uploaded):"
ls -A "$OUT"
