#!/bin/sh
# Linux: target/wc3-launcher-<version>-<arch>.AppImage (x86_64, aarch64:
# the system's own) — one file that runs on any distribution, no install:
# the launcher (the game, wc3-run, in it), GTK 4 and what it links carried
# inside by linuxdeploy (its GTK plugin: the schemas, the icon theme,
# GDK's loaders). Vulkan, Wayland or X11 and xkbcommon are the game's to
# load itself (dlopen): the system's, never carried (a driver must match
# its system). Made on the oldest system it's for (Ubuntu 22.04: glibc
# 2.35): glibc isn't carried, the newer ones run it.
# linuxdeploy and its plugins: $LINUXDEPLOY_DIR, else fetched into
# target/linuxdeploy/<arch> (their continuous releases).
set -eu
umask 022
cd "$(dirname "$0")"
. ./target-dir.sh

arch=$(uname -m)
case $arch in x86_64|aarch64) ;; *) echo "appimage.sh: no AppImage for $arch" >&2; exit 1 ;; esac

build
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)

tools=${LINUXDEPLOY_DIR:-$PWD/target/linuxdeploy/$arch}
mkdir -p "$tools"
fetch() { # $1 file, $2 url
    [ -s "$tools/$1" ] || curl -fsSL -o "$tools/$1" "$2"
    chmod +x "$tools/$1"
    # Under qemu (linux.sh) the kernel knows an ARM program by its header's
    # padding too, where an AppImage has its mark: taken out.
    case ${BUILT:+$1} in *.AppImage) dd if=/dev/zero of="$tools/$1" bs=1 seek=8 count=3 conv=notrunc 2>/dev/null ;; esac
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
install -m 755 -s "$built/release/wc3-launcher" "$app/usr/bin/"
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
        --executable "$app/usr/bin/wc3-launcher" \
        --desktop-file "$app/usr/share/applications/org.warraft.Launcher.desktop" \
        --icon-file "$app/usr/share/icons/hicolor/scalable/apps/org.warraft.Launcher.svg" \
        --plugin gtk >/dev/null
    # GTK's printers: the launcher prints nothing, and their modules load the
    # system's libcolord, made for a newer GLib than the one carried.
    find "$app" -type d -name printbackends -prune -exec rm -r {} +
    # The plugin's hook forces Adwaita and X11 (for GTK 3's sake): the
    # desktop's own theme and Wayland instead. GTK_THEME still works.
    hook=$app/apprun-hooks/linuxdeploy-plugin-gtk.sh
    sed -i '/GTK_THEME/d; /COLOR_SCHEME/,/^esac/d; /GDK_BACKEND/d' "$hook"
    if grep -q 'GTK_THEME\|GDK_BACKEND\|COLOR_SCHEME' "$hook" || ! bash -n "$hook"; then
        echo "appimage.sh: the GTK plugin's hook changed: see what it forces" >&2
        exit 1
    fi
    PATH="$tools:$PATH" LDAI_OUTPUT="$out" "$tools/linuxdeploy-plugin-appimage" --appdir "$app" >/dev/null
)
rm -r "$work"
echo "$out"
