#!/bin/sh
# A release: the version raised (the last number, or the one given:
# ./publish.sh 0.1.0), committed, tagged v<version> and pushed; GitHub
# builds the three installers (.github/workflows/release.yml) and makes the
# release. Waits for it and says where it is, or what failed.
set -eu
cd "$(dirname "$0")"

[ "$(git branch --show-current)" = main ] || { echo "publish.sh: not on main" >&2; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "publish.sh: uncommitted changes" >&2; git status --short >&2; exit 1; }
git fetch -q origin main
[ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ] || { echo "publish.sh: main differs from GitHub's (pull or push first)" >&2; exit 1; }

old=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
new=${1:-$(echo "$old" | awk -F. '{ print $1 "." $2 "." $3 + 1 }')}
echo "$new" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' || { echo "publish.sh: $new is no version (x.y.z)" >&2; exit 1; }
git rev-parse -q --verify "refs/tags/v$new" >/dev/null && { echo "publish.sh: v$new exists" >&2; exit 1; }

sed -i.old "s/^version = \"$old\"/version = \"$new\"/" Cargo.toml && rm Cargo.toml.old
cargo update -q --workspace --offline
git commit -qam "Version $new"
git tag "v$new"
git push -q origin main "v$new"
echo "v$new pushed; GitHub builds it"

# The release's run (it appears a little after the push).
i=0
while ! id=$(gh run list --workflow release.yml --branch "v$new" --json databaseId -q '.[0].databaseId' 2>/dev/null) || [ -z "$id" ]; do
    i=$((i + 1)); [ $i -le 30 ] || { echo "publish.sh: no release run for v$new" >&2; exit 1; }
    sleep 2
done
if gh run watch "$id" --exit-status --interval 30 >/dev/null; then
    gh release view "v$new" --json url,assets -q '.url, (.assets[] | "  " + .name)'
else
    echo "publish.sh: the build failed: $(gh run view "$id" --json url -q .url)" >&2
    gh run view "$id" --log-failed 2>/dev/null | tail -30 >&2
    exit 1
fi
