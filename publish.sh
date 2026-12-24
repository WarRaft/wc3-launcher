#!/bin/sh
# A release, all of it from this Mac: the version raised (the last number,
# or the one given: ./publish.sh 0.1.0), committed and tagged v<version>;
# the packages built side by side: macOS (bundle.sh) and Windows
# (installer.sh) here, Linux in the virtual machine (linux.sh); then the
# commit and the tag pushed and a GitHub release made with them (its notes:
# the commits since the last, GitHub's). A build that fails puts the
# version back as it was: nothing's pushed. With LINUX_VM set to nothing
# (LINUX_VM= ./publish.sh: no machine fit to build in) Linux has no packages
# in this release.
set -eu
cd "$(dirname "$0")"
die() { echo "publish.sh: $*" >&2; exit 1; }

for c in gh jq cargo makensis x86_64-w64-mingw32-gcc; do command -v "$c" >/dev/null || die "no $c"; done
gh auth status >/dev/null 2>&1 || die "gh isn't logged in: gh auth login"
[ "$(git branch --show-current)" = main ] || die "not on main"
[ -z "$(git status --porcelain)" ] || { git status --short >&2; die "uncommitted changes"; }
git fetch -q origin main
[ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ] || die "main differs from GitHub's (pull or push first)"
# What it's built from is on GitHub: the crates by path too.
for repo in $(cargo metadata --format-version 1 < /dev/null | jq -r '.packages[] | select(.source == null) | .manifest_path'); do
    repo=$(dirname "$repo")
    [ -z "$(git -C "$repo" status --porcelain --untracked-files=no | grep -v 'Cargo\.lock$')" ] || die "$repo has uncommitted changes"
    [ -z "$(git -C "$repo" log --oneline '@{upstream}..HEAD')" ] || die "$repo isn't pushed"
done

old=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
new=${1:-$(echo "$old" | awk -F. '{ print $1 "." $2 "." $3 + 1 }')}
echo "$new" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' || die "$new is no version (x.y.z)"
git rev-parse -q --verify "refs/tags/v$new" >/dev/null && die "v$new exists"

sed -i.old "s/^version = \"$old\"/version = \"$new\"/" Cargo.toml && rm Cargo.toml.old
cargo update -q --workspace --offline
git commit -qam "Version $new"
git tag "v$new"
logs=$PWD/target/publish
mkdir -p "$logs"
undo() {
    git tag -d "v$new" >/dev/null
    git reset -q --mixed HEAD~1
    git checkout -q -- Cargo.toml Cargo.lock
    die "v$new not published, the version is as it was: $*"
}

mac="target/wc3-launcher-$new-macos.zip" win="target/wc3-launcher-$new-setup.exe"
(./bundle.sh && ditto -c -k --keepParent "target/release/Warcraft III.app" "$mac") > "$logs/macos.log" 2>&1 & macos=$!
(./installer.sh && mv target/wc3-launcher-setup.exe "$win") > "$logs/windows.log" 2>&1 & windows=$!
linux=
[ -z "${LINUX_VM-wc3linux}" ] || { ./linux.sh > "$logs/linux.log" 2>&1 & linux=$!; }
failed=
wait $macos || failed="$failed macos"
wait $windows || failed="$failed windows"
[ -z "$linux" ] || wait $linux || failed="$failed linux"
for f in $failed; do echo "== $f" >&2; tail -20 "$logs/$f.log" >&2; done
[ -z "$failed" ] || undo "failed:$failed (target/publish)"
set -- "$mac" "$win"
[ -z "$linux" ] || set -- "$@" "target/wc3-launcher_${new}_amd64.deb" "target/wc3-launcher-$new-x86_64.AppImage" "target/wc3-launcher_${new}_arm64.deb" "target/wc3-launcher-$new-aarch64.AppImage"
for f in "$@"; do [ -s "$f" ] || undo "no $f"; done

git push -q origin main "v$new"
gh release create "v$new" "$@" --verify-tag --title "v$new" --generate-notes
