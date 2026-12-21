#!/bin/sh
# Linux: target/wc3-launcher_<version>_<arch>.deb (amd64, arm64: the
# system's own) — the launcher (the game, wc3-run, in it)
# in /usr/lib/wc3-launcher, /usr/games/wc3-launcher (Debian's
# place for games), the desktop entries and the icon. Made on Debian or
# Ubuntu (dpkg-deb).
set -eu
umask 022
cd "$(dirname "$0")"
. ./target-dir.sh

command -v dpkg-deb >/dev/null || { echo "deb.sh: no dpkg-deb (Debian or Ubuntu)" >&2; exit 1; }

cargo build --release
arch=$(dpkg --print-architecture)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
root=$(mktemp -d)/wc3-launcher
lib=$root/usr/lib/wc3-launcher
mkdir -p "$lib" "$root/usr/games" "$root/usr/share/applications" "$root/usr/share/icons/hicolor/scalable/apps" "$root/usr/share/doc/wc3-launcher" "$root/DEBIAN"
install -m 755 -s "$built/release/wc3-launcher" "$lib/"
ln -s ../lib/wc3-launcher/wc3-launcher "$root/usr/games/wc3-launcher"
install -m 644 icon/launcher.svg "$root/usr/share/icons/hicolor/scalable/apps/org.warraft.Launcher.svg"
install -m 644 LICENSE "$root/usr/share/doc/wc3-launcher/copyright"

# The entries the launcher writes for itself without a package
# (src/desktop.rs), with the package's paths.
cat > "$root/usr/share/applications/org.warraft.Launcher.desktop" <<END
[Desktop Entry]
Type=Application
Name=Warcraft III
Comment=Warcraft III 1.26a by wc3-run
Comment[ru]=Warcraft III 1.26a через wc3-run
Exec=/usr/games/wc3-launcher
Icon=org.warraft.Launcher
Categories=Game;StrategyGame;
StartupWMClass=org.warraft.Launcher
END
cat > "$root/usr/share/applications/org.warraft.Game.desktop" <<END
[Desktop Entry]
Type=Application
Name=Warcraft III
Icon=org.warraft.Launcher
NoDisplay=true
StartupWMClass=org.warraft.Game
END

# libc6: the newest glibc symbols it uses (2.35, Ubuntu 22.04's). The game
# loads Vulkan, Wayland or X11 and xkbcommon itself (dlopen).
cat > "$root/DEBIAN/control" <<END
Package: wc3-launcher
Version: $version
Architecture: $arch
Maintainer: WarRaft <https://warraft.org>
Homepage: https://github.com/WarRaft/wc3-launcher
Section: games
Priority: optional
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Depends: libc6 (>= 2.35), libgtk-4-1 (>= 4.6), libasound2 | libasound2t64, libvulkan1, libxkbcommon0, libwayland-client0 | libx11-6
Recommends: mesa-vulkan-drivers
Description: Warcraft III 1.26a's launcher, the game run by wc3-run
 The game's folder chosen and checked (1.26a), the game started by
 wc3-run: Game.dll 1.26a on an x86 emulator, Direct3D 8 drawn by Vulkan.
END

out="$PWD/target/wc3-launcher_${version}_${arch}.deb"
dpkg-deb --root-owner-group --build "$root" "$out" >/dev/null
rm -r "$(dirname "$root")"
echo "$out"
