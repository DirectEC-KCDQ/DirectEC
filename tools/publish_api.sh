#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
# Publishes the API and the components, described in docs/API.md, in their own repository.
# Run by hand: a workflow would need a token that can write to another repository.
# usage: publish_api.sh <work folder>          Needs an authenticated `gh`.
set -euo pipefail
mkdir -p "$1"
work=$(cd "$1" && pwd)
cd "$(dirname "$0")/.."
python=$(command -v python3 || command -v python)
repository=DirectEC-KCDQ/DirectEC-API

# What is published can be found in the history.
if [ -n "$(git status --porcelain -- api third_party/manifests tools)" ]; then
    echo "error: commit the sources of the API first" >&2
    exit 1
fi

"$python" -B tools/host_components.py "$work/components"
gh api "repos/$repository/releases?per_page=30" > "$work/releases.json"
rm -rf "$work/api"
"$python" -B tools/build_api.py --releases "$work/releases.json" "$work/api"
cp api/README.md "$work/api/README.md"

index=$(mktemp -u)
trap 'rm -f "$index"' EXIT
export GIT_INDEX_FILE="$index"
GIT_WORK_TREE="$work/api" git -c core.autocrlf=false add -A -f .
tree=$(git write-tree)

remote() {
    git -c credential.helper= -c credential.helper='!gh auth git-credential' "$@"
}
remote fetch -q --no-tags "https://github.com/$repository.git" main
parent=$(git rev-parse FETCH_HEAD)
if [ "$(git rev-parse "$parent^{tree}")" = "$tree" ]; then
    echo "the API is up to date"
    exit 0
fi
commit=$(git commit-tree "$tree" -p "$parent" -m "Publish the API")
remote push -q "https://github.com/$repository.git" "$commit:refs/heads/main"
echo "published $commit"
