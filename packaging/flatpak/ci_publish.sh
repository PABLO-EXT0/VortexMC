#!/usr/bin/env bash
# Sign and publish from CI (.github/workflows/flatpak.yml): publish.sh with the key from the environment, on top of the
# published repository, as one ordinary commit (never a force push).
#   FLATPAK_GPG_KEY          the armored private key
#   FLATPAK_GPG_PASSPHRASE   its passphrase
#   SOURCE_REPO              the OSTree repository build.sh made
#   TARGET                   git address of the publishing repository; git must already be allowed to push to it
# shortcut: git history grows by one release (about 40 MB) each time; squash it by hand before it nears 1 GB.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
die() { echo "::error::$*"; exit 1; }

missing=""
for v in FLATPAK_GPG_KEY FLATPAK_GPG_PASSPHRASE; do [ -n "${!v:-}" ] || missing="$missing $v"; done
[ -z "$missing" ] || die "Flatpak not published, missing secrets in the release environment:$missing (packaging/flatpak/README.md)"
: "${SOURCE_REPO:?}" "${TARGET:?}"

WORK="$(mktemp -d)"
export GNUPGHOME="$WORK/gnupg"
trap 'gpgconf --kill gpg-agent >/dev/null 2>&1 || true; rm -rf "$WORK"' EXIT
mkdir -m 700 "$GNUPGHOME"
echo allow-preset-passphrase > "$GNUPGHOME/gpg-agent.conf"
printf '%s\n' "$FLATPAK_GPG_KEY" | gpg --batch --quiet --import || die "FLATPAK_GPG_KEY is not a private key gpg can import"
fingerprint() { gpg --batch --with-colons "$@" | awk -F: '$1=="fpr"{print $10; exit}'; }
KEY="$(fingerprint --list-secret-keys)"
[ -n "$KEY" ] || die "FLATPAK_GPG_KEY holds no private key"
PRESET="$(gpgconf --list-dirs libexecdir)/gpg-preset-passphrase"
for grip in $(gpg --batch --with-colons --with-keygrip --list-secret-keys | awk -F: '$1=="grp"{print $10}'); do
  printf '%s' "$FLATPAK_GPG_PASSPHRASE" | "$PRESET" --preset "$grip"
done
echo test | gpg --batch --pinentry-mode error --local-user "$KEY" --sign >/dev/null 2>&1 \
  || die "FLATPAK_GPG_PASSPHRASE does not open the signing key"

git clone --quiet --depth 1 "$TARGET" "$WORK/site"
# Every player's computer trusts the published key: signing with another one would break their updates.
if [ -f "$WORK/site/vortexmc.flatpakrepo" ]; then
  sed -n 's/^GPGKey=//p' "$WORK/site/vortexmc.flatpakrepo" | base64 -d > "$WORK/published.gpg"
  [ "$(fingerprint --show-keys "$WORK/published.gpg")" = "$KEY" ] \
    || die "FLATPAK_GPG_KEY is not the key the published repository is signed with"
fi

mkdir "$WORK/out"
(cd "$WORK/site" && tar --exclude=./.git -cf - .) | tar -xf - -C "$WORK/out"
# git does not keep the empty folders an OSTree repository needs
if [ -d "$WORK/out/repo/objects" ]; then
  mkdir -p "$WORK/out/repo/"{refs/heads,refs/mirrors,refs/remotes,tmp/cache,state,extensions}
fi
GPG_KEY="$KEY" OUT="$WORK/out" SOURCE_REPO="$SOURCE_REPO" "$HERE/publish.sh"

find "$WORK/site" -mindepth 1 -maxdepth 1 ! -name .git -exec rm -rf {} +
cp -a "$WORK/out/." "$WORK/site/"
VERSION="$(sed -n '/^\[workspace.package\]/,/^version/s/^version *= *"\(.*\)"/\1/p' "$HERE/../../Cargo.toml")"
git -C "$WORK/site" add -A
git -C "$WORK/site" -c user.name=PABLO-EXT0 -c user.email=287745127+PABLO-EXT0@users.noreply.github.com \
  commit --quiet -m "VortexMC $VERSION"
git -C "$WORK/site" push --quiet origin HEAD:main
echo "Published VortexMC $VERSION"
