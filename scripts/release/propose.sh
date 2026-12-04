#!/usr/bin/env bash
# Adapted from Everyinit v0.3.5 reconcile-proposal.esh.
# Copyright (C) 2026 Eduardo Marques Santos; GPL-3.0-or-later.
# https://github.com/dukasn/everyinit/blob/v0.3.5/scripts/release/github/reconcile-proposal.esh
set -euo pipefail

export GIT_CONFIG_COUNT=1
export GIT_CONFIG_KEY_0=http.https://github.com/.extraheader
export GIT_CONFIG_VALUE_0="AUTHORIZATION: basic $(printf 'x-access-token:%s' "$GH_TOKEN" | base64 -w0)"

git fetch origin +refs/heads/main:refs/remotes/origin/main --tags
if [ "$(git rev-parse origin/main)" != "$RELEASE_COMMIT" ]; then
  echo 'Main advanced; its own CI run will maintain the proposal.'
  exit 0
fi

git config user.name 'github-actions[bot]'
git config user.email '41898282+github-actions[bot]@users.noreply.github.com'
git config commit.gpgsign false
git switch --force-create "$RELEASE_BRANCH" "$RELEASE_COMMIT"
mise exec -- evin run release:propose --verbose

git fetch origin +refs/heads/main:refs/remotes/origin/main
if [ "$(git rev-parse origin/main)" != "$RELEASE_COMMIT" ]; then
  pr="$(gh pr list --head "$RELEASE_BRANCH" --base main --state open --json number --jq '.[0].number // empty')"
  if [ -n "$pr" ]; then
    gh pr close "$pr" --comment 'Main advanced during reconciliation; the latest main run will recreate this proposal.'
  fi
  echo 'Main advanced during proposal reconciliation; retry after its CI completes.' >&2
  exit 1
fi
