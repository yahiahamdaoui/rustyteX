#!/bin/bash
# Merges the main branch of the original project into the current one. Pushes nothing.
# Review them first, see .github/FORK.md. Usage: bash .github/upstream.sh [COMMIT [REPOSITORY]]
# With COMMIT, only what was reviewed is merged, even if there is more by now.
set -euo pipefail
upstream=${2:-https://github.com/mouradbenabdallah/rustyteX}
fail() { echo "STOPPED: $1"; exit 1; }

[ -z "$(git status --porcelain)" ] || fail 'There are changes that are not committed.'
. .github/identity.sh
git fetch --no-tags "$upstream" main
new=$(git rev-parse --verify "${1:-FETCH_HEAD}^{commit}")
git merge-base --is-ancestor "$new" FETCH_HEAD || fail "$new is not in the main branch of upstream."
if git merge-base --is-ancestor "$new" HEAD; then
  echo 'Nothing new.'
  exit 0
fi

if ! git merge --no-ff --no-edit -m "Merge upstream main (${new:0:7})" "$new"; then
  # Both projects change their version and its download links. This one keeps its own, and the
  # changelog keeps the notes of both. Only the lines in conflict are affected.
  work=$(mktemp -d)
  mapfile -t files < <(git diff --name-only --diff-filter=U)
  [ ${#files[@]} -gt 0 ] || fail 'The merge failed.'
  for file in "${files[@]}"; do
    # This fork is only for Windows, so what it removed stays away when upstream changes it.
    case $file in
      .github/loud.sh | .github/new-user.sh | .github/zypper.sh | packaging/PKGBUILD | packaging/linux.sh | packaging/macos/* | packaging/rustytex.desktop | packaging/rustytex.svg)
        git rm -q --cached -- "$file"
        rm -f -- "$file"
        continue
        ;;
    esac
    case $file in
      Cargo.toml | Cargo.lock | README.md) keep=--ours ;;
      CHANGELOG.md) keep=--union ;;
      *) fail "Merge by hand, because both projects changed: ${files[*]}" ;;
    esac
    git show ":1:$file" > "$work/base"
    git show ":2:$file" > "$work/ours"
    git show ":3:$file" > "$work/theirs"
    git merge-file $keep "$work/ours" "$work/base" "$work/theirs"
    cat "$work/ours" > "$file"
    git add -- "$file"
  done
  git commit --no-edit
fi

# Fails if Cargo.lock does not fit any more. Compiles nothing.
cargo update --workspace --locked || fail 'Cargo.lock does not match Cargo.toml after the merge.'

bash .github/patches.sh || fail 'The merge lost a patch. Nothing was pushed.'
