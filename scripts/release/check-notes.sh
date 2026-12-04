#!/usr/bin/env bash
set -euo pipefail

if ! git diff --cached --quiet && [ ! -s target/release-notes.md ]; then
  echo 'Release has no generated notes; add a conventional commit before proposing it.' >&2
  exit 1
fi
