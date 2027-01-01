#!/bin/bash
# Merges the main branch of the original project into the current one. Pushes nothing.
# See .github/workflows/upstream.yml. Usage: bash .github/upstream.sh [REPOSITORY]
set -euo pipefail
upstream=${1:-https://github.com/mouradbenabdallah/rustyteX}
fail() { echo "::error::$1"; exit 1; }

git config user.name 'github-actions[bot]'
git config user.email '41898282+github-actions[bot]@users.noreply.github.com'
before=$(git rev-parse HEAD)
git fetch --no-tags "$upstream" main
new=$(git rev-parse FETCH_HEAD)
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

if [ "${HAS_SYNC_TOKEN:-}" != true ] && [ -n "$(git log --format=%h "$before..HEAD" -- .github/workflows)" ]; then
  fail 'Upstream changed a workflow, which GitHub only lets through with a token. Add the secret SYNC_TOKEN: a fine-grained token for this repository that may write Contents and Workflows.'
fi
echo 'changed=true' >> "${GITHUB_OUTPUT:-/dev/stdout}"
