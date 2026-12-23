#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
# Replaces the content of the branch `api` with a folder made by build_api.py.
# The working tree is left alone. usage: publish_api.sh <folder>
set -euo pipefail
folder=$(cd "$1" && pwd)
cd "$(dirname "$0")/.."
test -f "$folder/v1/feed.json"

git config user.name > /dev/null || git config user.name "github-actions[bot]"
git config user.email > /dev/null ||
    git config user.email "41898282+github-actions[bot]@users.noreply.github.com"

index=$(mktemp -u)
trap 'rm -f "$index"' EXIT
export GIT_INDEX_FILE="$index"
GIT_WORK_TREE="$folder" git add -A -f .
tree=$(git write-tree)

git fetch -q origin "+refs/heads/api:refs/remotes/origin/api" 2> /dev/null || true
parent=$(git rev-parse -q --verify refs/remotes/origin/api || true)
if [ -n "$parent" ] && [ "$(git rev-parse "$parent^{tree}")" = "$tree" ]; then
    echo "the API is up to date"
    exit 0
fi
commit=$(git commit-tree "$tree" ${parent:+-p "$parent"} -m "Publish the API")
git push -q origin "$commit:refs/heads/api"
echo "published $commit"
