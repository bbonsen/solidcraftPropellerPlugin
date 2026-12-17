#!/usr/bin/env bash
# tag-commit.sh <tag>: prints the commit that tag <tag> on origin points at, or nothing if there is
# no such tag. An annotated tag is followed to its commit (the "^{}" line git ls-remote prints).
set -euo pipefail
refs=$(git ls-remote --tags origin "refs/tags/$1" "refs/tags/$1^{}")
peeled=$(awk -v r="refs/tags/$1^{}" '$2 == r { print $1 }' <<< "$refs")
if [ -n "$peeled" ]; then
  echo "$peeled"
else
  awk -v r="refs/tags/$1" '$2 == r { print $1 }' <<< "$refs"
fi
