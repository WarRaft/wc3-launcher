#!/bin/sh
# Linux: target/wc3-launcher-<version>-<arch>.AppImage (x86_64, aarch64:
# the system's own) — one file that runs on any distribution, no install:
# the launcher and wc3-run beside it, GTK 4 and what they link carried
# inside by linuxdeploy (its GTK plugin: the schemas, the icon theme,
# GDK's loaders). Vulkan, Wayland or X11 and xkbcommon are wc3-run's to
# load itself (dlopen): the system's, never carried (a driver must match
# its system). Made on the oldest system it's for (Ubuntu 22.04: glibc
# 2.35): glibc isn't carried, the newer ones run it.
# wc3-run: $WC3_RUN, else ../wc3-run built for release.
# linuxdeploy and its plugins: $LINUXDEPLOY_DIR, else fetched into
# target/linuxdeploy (their continuous releases).
set -eu
umask 022
cd "$(dirname "$0")"

run=${WC3_RUN:-../wc3-run/target/release/wc3-run}
[ -x "$run" ] || { echo "appimage.sh: no wc3-run at $run (cargo build --release in ../wc3-run, or set WC3_RUN)" >&2; exit 1; }

arch=$(uname -m)
case $arch in x86_64|aarch64) ;; *) echo "appimage.sh: no AppImage for $arch" >&2; exit 1 ;; esac

cargo build --release
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)

tools=${LINUXDEPLOY_DIR:-$PWD/target/linuxdeploy}
mkdir -p "$tools"
fetch() { # $1 file, $2 url
    [ -s "$tools/$1" ] || curl -fsSL -o "$tools/$1" "$2"
    chmod +x "$tools/$1"
}
fetch "linuxdeploy-$arch.AppImage" "https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-$arch.AppImage"
fetch "linuxdeploy-plugin-appimage-$arch.AppImage" "https://github.com/linuxdeploy/linuxdeploy-plugin-appimage/releases/download/continuous/linuxdeploy-plugin-appimage-$arch.AppImage"
fetch linuxdeploy-plugin-gtk.sh "https://raw.githubusercontent.com/linuxdeploy/linuxdeploy-plugin-gtk/master/linuxdeploy-plugin-gtk.sh"
# The plugins are found by their names on the PATH.
ln -sf "linuxdeploy-plugin-appimage-$arch.AppImage" "$tools/linuxdeploy-plugin-appimage"
ln -sf linuxdeploy-plugin-gtk.sh "$tools/linuxdeploy-plugin-gtk"

work=$(mktemp -d)
app=$work/AppDir
mkdir -p "$app/usr/bin" "$app/usr/share/applications" "$app/usr/share/icons/hicolor/scalable/apps"
install -m 755 -s target/release/wc3-launcher "$app/usr/bin/"
install -m 755 -s "$run" "$app/usr/bin/wc3-run"
install -m 644 icon/launcher.svg "$app/usr/share/icons/hicolor/scalable/apps/org.warraft.Launcher.svg"
# The AppImage's own entry; the launcher writes the user's at start
# (src/desktop.rs, naming the AppImage's file by $APPIMAGE).
cat > "$app/usr/share/applications/org.warraft.Launcher.desktop" <<END
[Desktop Entry]
Type=Application
Name=Warcraft III
Comment=Warcraft III 1.26a by wc3-run
Comment[ru]=Warcraft III 1.26a через wc3-run
Exec=wc3-launcher
Icon=org.warraft.Launcher
Categories=Game;StrategyGame;
StartupWMClass=org.warraft.Launcher
END

out="$PWD/target/wc3-launcher-$version-$arch.AppImage"
rm -f "$out"
# No FUSE needed to run the tools (CI's containers have none).
export APPIMAGE_EXTRACT_AND_RUN=1 ARCH="$arch"
(
    cd "$work"
    PATH="$tools:$PATH" DEPLOY_GTK_VERSION=4 \
        "$tools/linuxdeploy-$arch.AppImage" --appdir "$app" \
        --executable "$app/usr/bin/wc3-launcher" --executable "$app/usr/bin/wc3-run" \
        --desktop-file "$app/usr/share/applications/org.warraft.Launcher.desktop" \
        --icon-file "$app/usr/share/icons/hicolor/scalable/apps/org.warraft.Launcher.svg" \
        --plugin gtk >/dev/null
    # GTK's printers: the launcher prints nothing, and their modules load the
    # system's libcolord, made for a newer GLib than the one carried.
    find "$app" -type d -name printbackends -prune -exec rm -r {} +
    PATH="$tools:$PATH" LDAI_OUTPUT="$out" "$tools/linuxdeploy-plugin-appimage" --appdir "$app" >/dev/null
)
rm -r "$work"
echo "$out"
