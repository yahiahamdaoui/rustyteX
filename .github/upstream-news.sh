#!/bin/bash
# Tells the owner of this fork about changes in the original project. Changes no code.
# See .github/workflows/upstream.yml. Usage: bash .github/upstream-news.sh [REPOSITORY]
set -euo pipefail
upstream=${1:-https://github.com/mouradbenabdallah/rustyteX}
repo=$GITHUB_REPOSITORY
title='Upstream has changes to review'

git fetch --quiet --no-tags "$upstream" main
new=$(git rev-parse FETCH_HEAD)
count=$(git rev-list --count "HEAD..$new")
issues=$(gh api "repos/$repo" --jq .has_issues)
open=
if [ "$issues" = true ]; then
  # Only issues of this workflow, because anybody can choose the same title.
  open=$(gh api --method GET "repos/$repo/issues" -f state=open -f creator='github-actions[bot]' \
    --jq "[.[] | select(.title == \"$title\") | .number] | first // empty")
fi

if [ "$count" = 0 ]; then
  echo 'Nothing new.'
  [ -z "$open" ] || gh issue close "$open" --repo "$repo" --comment 'Everything from upstream is in main now.'
  exit 0
fi

# In blocks of code, names after an @ notify nobody. The texts are from others, so they must not end
# the block.
quoted() { tr -d '`' | cut -c1-200; }
files=$(git diff --name-only "HEAD...$new")
careful=$(grep -E '^(\.github/|packaging/|build\.rs|Cargo\.(toml|lock)|src/(git|packages|preamble|update|share|collab|archive|store|compile)(\.rs|/))' <<< "$files" || true)
body=$(mktemp)
{
  echo "**$count new commits** upstream, up to \`${new:0:7}\`. Nothing was merged, and your version is not affected."
  echo
  echo "[All changes](https://github.com/$repo/compare/main...mouradbenabdallah:main). To get them, ask for a review first, then follow [FORK.md](https://github.com/$repo/blob/main/.github/FORK.md)."
  printf '\n### Commits\n\n```\n'
  git log --no-merges --max-count=40 --format='%h %an: %s' "HEAD..$new" | quoted
  printf '```\n'
  if [ -n "$careful" ]; then
    printf '\n### Look closely at these\n\nThey start programs, use the network, or build the packages.\n\n```\n'
    head -60 <<< "$careful" | quoted
    printf '```\n'
  fi
} > "$body"
cat "$body" >> "${GITHUB_STEP_SUMMARY:-/dev/null}"

if [ "$issues" != true ]; then
  # GitHub writes an email about a run that failed.
  echo "::error::$count new commits upstream to review. Turn on Issues in the settings of this repository to get an issue instead of a failed run."
  exit 1
fi
if [ -z "$open" ]; then
  gh issue create --repo "$repo" --title "$title" --assignee "${repo%%/*}" --body-file "$body"
elif gh api "repos/$repo/issues/$open" --jq .body | grep -qF "up to \`${new:0:7}\`"; then
  echo 'Already said.'
else
  gh issue edit "$open" --repo "$repo" --body-file "$body"
  # An edit notifies nobody, a comment does.
  gh issue comment "$open" --repo "$repo" --body "More changes: $count commits now, up to \`${new:0:7}\`. The list above is up to date."
fi
