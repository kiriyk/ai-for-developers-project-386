#!/usr/bin/env bash
set -euo pipefail

tag=${1:?Pass the release tag}
expected_sha=${2:-}
tag_pattern='^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$'
sha_pattern='^[0-9a-f]{40}$'

if [[ ! $tag =~ $tag_pattern ]]; then
  echo "Expected a stable release tag in vMAJOR.MINOR.PATCH form" >&2
  exit 1
fi

gh release view "$tag" --json tagName,isDraft,isPrerelease,publishedAt |
  jq -e --arg tag "$tag" '.tagName == $tag and ((.isDraft or .isPrerelease) | not) and .publishedAt != null' >/dev/null

ref="refs/tags/$tag"
refs=$(git ls-remote --exit-code "https://github.com/${GH_REPO:?Set GH_REPO}.git" "$ref" "$ref^{}")
sha=$(awk -v ref="$ref" '
  $2 == ref { tag_sha = $1 }
  $2 == ref "^{}" { commit_sha = $1 }
  END { print (commit_sha ? commit_sha : tag_sha) }
' <<< "$refs")

if [[ ! $sha =~ $sha_pattern || ( -n $expected_sha && $sha != "$expected_sha" ) ]]; then
  echo "Release tag $tag does not resolve to the expected commit" >&2
  exit 1
fi

echo "Waiting for Checks on $tag ($sha)"
deadline=$((SECONDS + 600))
while (( SECONDS < deadline )); do
  result=$(gh api --method GET "repos/$GH_REPO/actions/workflows/check.yml/runs" \
    -f branch=main -f event=push -f head_sha="$sha" -F per_page=1 \
    --jq '.workflow_runs[0] | .conclusion // .status // "pending"')
  case "$result" in
    success)
      printf 'sha=%s\n' "$sha" >> "${GITHUB_OUTPUT:?Set GITHUB_OUTPUT}"
      exit 0
      ;;
    pending|requested|queued|in_progress|waiting)
      sleep 10
      ;;
    *)
      echo "Checks for $sha ended with $result" >&2
      exit 1
      ;;
  esac
done

echo "Timed out waiting for Checks on $sha" >&2
exit 1
