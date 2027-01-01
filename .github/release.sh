#!/bin/bash
# Gives this fork its next version, such as 3.2.1 after 3.2.0, and commits that. Pushes nothing.
# Usage: bash .github/release.sh [VERSION]
set -euo pipefail
fail() { echo "STOPPED: $1"; exit 1; }
[ -z "$(git status --porcelain)" ] || fail 'There are changes that are not committed.'
bash .github/patches.sh || fail 'A patch is missing.'
. .github/identity.sh

old=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
new=${1:-${old%.*}.$((${old##*.} + 1))}
# The app only compares versions like this.
[[ $new =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "$new is not a version such as 3.2.1."
[ "$new" != "$old" ] && [ "$(printf '%s\n' "$old" "$new" | sort -V | tail -1)" = "$new" ] || fail "$new is not newer than $old."

dots=${old//./\\.}
sed -i "0,/^version = \"$dots\"/s//version = \"$new\"/" Cargo.toml
sed -i "/^name = \"rustytex\"/{n;s/$dots/$new/}" Cargo.lock
sed -i "/yahiahamdaoui\/rustyteX\/releases\/download\//s/$dots/$new/g" README.md
if ! grep -qx "## $new" CHANGELOG.md; then
  # Only the notes of a version with this name are shown with its release.
  base=$(git log --merges --max-count=1 --format=%s --grep='^Merge upstream main' | sed -n 's/.*(\(.*\))/\1/p')
  sed -i "0,/^## /s//## $new\n\n- Changes from upstream${base:+ up to $base}, with the patches of this fork\n\n## /" CHANGELOG.md
fi
[ "$(grep -c "yahiahamdaoui/rustyteX/releases/download/v$new/" README.md)" = 5 ] || fail 'README.md does not have its five download links.'
cargo update --workspace --locked || fail 'Cargo.lock does not match Cargo.toml.'
git commit -qam "$new: changes from upstream"
echo "Version $new is committed. To test it: git push origin main"
echo "When that build has passed, to publish it: git tag v$new && git push origin v$new"
