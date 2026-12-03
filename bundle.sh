#!/bin/sh
# macOS: target/release/Warcraft III.app — the launcher, wc3-run beside it
# (the launcher looks there first), the icon, Info.plist; signed ad hoc.
# wc3-run: $WC3_RUN, else ../wc3-run built for release (cargo build there).
set -eu
cd "$(dirname "$0")"

[ "$(uname)" = Darwin ] || { echo "bundle.sh: macOS only" >&2; exit 1; }
run=${WC3_RUN:-../wc3-run/target/release/wc3-run}
[ -x "$run" ] || { echo "bundle.sh: no wc3-run at $run (build ../wc3-run, or set WC3_RUN)" >&2; exit 1; }

cargo build --release
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
app="target/release/Warcraft III.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/wc3-launcher "$run" "$app/Contents/MacOS/"

# The icon: the site's raft at the sizes an .icns holds.
set=$(mktemp -d)/launcher.iconset
mkdir "$set"
for s in 16 32 128 256 512; do
    rsvg-convert -w $s -h $s icon/launcher.svg -o "$set/icon_${s}x${s}.png"
    rsvg-convert -w $((s * 2)) -h $((s * 2)) icon/launcher.svg -o "$set/icon_${s}x${s}@2x.png"
done
iconutil -c icns "$set" -o "$app/Contents/Resources/launcher.icns"
rm -r "$(dirname "$set")"

cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key><string>org.warraft.Launcher</string>
    <key>CFBundleName</key><string>Warcraft III</string>
    <key>CFBundleDisplayName</key><string>Warcraft III</string>
    <key>CFBundleExecutable</key><string>wc3-launcher</string>
    <key>CFBundleIconFile</key><string>launcher</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$version</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.strategy-games</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF
plutil -lint "$app/Contents/Info.plist" >/dev/null

codesign --force --sign - "$app/Contents/MacOS/wc3-run"
codesign --force --sign - "$app"
echo "$app"
