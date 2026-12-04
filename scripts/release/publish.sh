#!/usr/bin/env bash
# Adapted from Everyinit v0.3.5 publish-merged.esh.
# Copyright (C) 2026 Eduardo Marques Santos; GPL-3.0-or-later.
# https://github.com/dukasn/everyinit/blob/v0.3.5/scripts/release/github/publish-merged.esh
set -euo pipefail

export GIT_CONFIG_COUNT=1
export GIT_CONFIG_KEY_0=http.https://github.com/.extraheader
export GIT_CONFIG_VALUE_0="AUTHORIZATION: basic $(printf 'x-access-token:%s' "$GH_TOKEN" | base64 -w0)"

git config user.name 'github-actions[bot]'
git config user.email '41898282+github-actions[bot]@users.noreply.github.com'
shopt -s nullglob
deb=(dist/packages/*.deb)
rpm=(dist/packages/*.rpm)
arch=(dist/packages/*.pkg.tar.zst)
apk=(dist/packages/*.apk)
if [ "${#deb[@]}" -ne 1 ] || [ "${#rpm[@]}" -ne 1 ] ||
   [ "${#arch[@]}" -ne 1 ] || [ "${#apk[@]}" -ne 1 ]; then
  echo 'Expected exactly one package for each of DEB, RPM, Arch, and Alpine.' >&2
  exit 1
fi
assets=("${deb[@]}" "${rpm[@]}" "${arch[@]}" "${apk[@]}")
test -s target/release-notes.md || { echo 'Release notes are empty.' >&2; exit 1; }

git fetch origin --tags
if git show-ref --verify --quiet "refs/tags/$RELEASE_TAG"; then
  if [ "$(git cat-file -t "refs/tags/$RELEASE_TAG")" != tag ] ||
     [ "$(git rev-parse "refs/tags/$RELEASE_TAG^{}")" != "$RELEASE_COMMIT" ]; then
    echo 'Existing release tag is not annotated or points to another commit.' >&2
    exit 1
  fi
else
  git tag -a "$RELEASE_TAG" "$RELEASE_COMMIT" -m "Release $RELEASE_TAG"
  git push origin "refs/tags/$RELEASE_TAG"
fi

releases="$(gh api --paginate "repos/$GITHUB_REPOSITORY/releases?per_page=100" --jq '.[]' |
  jq -s '[.[] | select(.tag_name == env.RELEASE_TAG)]')"
if [ "$(printf '%s\n' "$releases" | jq 'length')" -ne 0 ]; then
  expected="$(printf '%s\n' "${assets[@]##*/}" | jq -R . | jq -s .)"
  if printf '%s\n' "$releases" | jq -e --argjson expected "$expected" \
    'length == 1 and .[0].draft == false and (([.[0].assets[].name] | sort) == ($expected | sort))' >/dev/null; then
    echo 'Release already published with all expected assets.'
    exit 0
  fi
  echo 'Existing draft or incomplete release; inspect and repair it before retrying.' >&2
  exit 1
fi
gh release create "$RELEASE_TAG" --verify-tag --draft --title "$RELEASE_TAG" \
  --notes-file target/release-notes.md "${assets[@]}"
gh release edit "$RELEASE_TAG" --draft=false
