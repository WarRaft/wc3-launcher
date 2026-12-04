# wc3-launcher

Warcraft III 1.26a's launcher: the game's folder chosen and checked, the
game started by [wc3-run](https://github.com/WarRaft/wc3-run). One window
in each system's own interface: AppKit on macOS, Win32 on Windows, GTK 4
on Linux. Later the lobby: the games hosted on the WarRaft site listed,
joined and hosted (wc3-run's README, "Plan").

## What it does

- **The game's folder** (Choose…): the system's own folder dialog. What's
  there is said at once: Warcraft III 1.26a (Game.dll's file version,
  1.26.0.6401), another version (wc3-run runs 1.26a only), or not the
  game (no Game.dll).
- **Play**: wc3-run started on the folder's War3.exe, in a process of its
  own (the launcher stays). Enter plays.
- **wc3-run** is looked for: `WC3_RUN`, beside the launcher (they ship
  together), on `PATH`, in the settings folder for wc3 (a developer links
  their build there).
- **Settings**: `launcher.bni` in the settings folder for wc3
  (`~/Library/Application Support/wc3`, `%APPDATA%\wc3`,
  `$XDG_CONFIG_HOME/wc3`, else `~/.config/wc3`):

  ```
  [game]
  folder="C:\Games\Warcraft III"
  ```

  The value a BNI string as bni-rs writes it (`string::quote`).
- **Linux desktop entries**, written by the launcher at start when no
  package put them (the .deb below), where they differ, in `~/.local/share/applications`:
  `org.warraft.Launcher.desktop` (Warcraft III in the applications, the
  launcher where it is), the icon (`icons/hicolor/scalable/apps`) and `org.warraft.Game.desktop` (hidden: names
  wc3-run's window, whose app id is `org.warraft.Game`).
- **The icon**: the site's raft (`icon/launcher.svg`, WarRaft's
  `website-rs/public/icon.svg`): in the program's resources on Windows
  (`icon/launcher.ico`, 16–256), the .app's on macOS (an .icns made by
  `bundle.sh`), in the user's icon theme on Linux (the entries name its
  file).
- **Words** in the system's language: Russian (also for Ukrainian and
  Belarusian), else English.

## Building

`cargo build --release`, beside [bni-rs](https://github.com/WarRaft/bni-rs)
and [parser-rs](https://github.com/WarRaft/parser-rs) (used by path).
Linux needs GTK 4.6 or later (Ubuntu 22.04's) and its headers (`libgtk-4-dev`). Windows: the manifest
(today's common controls, the DPI per monitor) is put in the program by
`embed-resource` (rc.exe with MSVC, windres with MinGW).

### macOS: the .app

`./bundle.sh` makes `target/release/Warcraft III.app`: the launcher and
wc3-run beside it (`$WC3_RUN`, else `../wc3-run/target/release/wc3-run`),
the icon (`rsvg-convert`, `iconutil`), `Info.plist`
(`org.warraft.Launcher`, the version of `Cargo.toml`); signed ad hoc.

### Windows: the installer

`./installer.sh` makes `target/wc3-launcher-setup.exe` (NSIS:
`makensis` and the target `x86_64-pc-windows-gnu`, on any system) with the
launcher and wc3-run.exe (`$WC3_RUN_EXE`, else ../wc3-run's build for that
target). It installs for the user alone, no administrator:
`%LOCALAPPDATA%\Programs\Warcraft III Launcher`, a Start menu shortcut (a
desktop one if asked), the uninstaller in Settings → Apps (WarRaft's, the
raft); in the system's language (English, Russian, Ukrainian, Belarusian).
Uninstalling leaves the settings (`%APPDATA%\wc3`: other wc3 tools read
them). `/S` installs and uninstalls silently.

### Linux: the .deb

`./deb.sh` (on Debian or Ubuntu: `dpkg-deb`) makes
`target/wc3-launcher_<version>_amd64.deb`: the launcher and wc3-run
(`$WC3_RUN`, else `../wc3-run/target/release/wc3-run`) in
`/usr/lib/wc3-launcher`, `/usr/games/wc3-launcher`, the desktop entries and
the icon in `/usr/share`. It depends on GTK 4.6 and glibc 2.35 (Ubuntu
22.04 and later) and on what wc3-run loads itself: ALSA, Vulkan, Wayland
or X11, xkbcommon. Run from the package, the launcher writes no entries of
its own (they would hide the package's) and takes away those an earlier
run without it wrote.

### Publishing

`./publish.sh` (or `./publish.sh 0.1.0`): the version raised (the last
number, or the one given), committed, tagged `v<version>`, pushed. GitHub
then builds wc3-run and the three installers with the scripts above
(`.github/workflows/release.yml`: the .app zipped on an Intel Mac, the
Windows installer by MinGW, the .deb on Ubuntu 22.04) and makes the
release with them; its notes are GitHub's list of the commits. The script
waits and says where the release is, or what failed.

## Tested

- macOS: the window, the folder checked, Play's command starting the game;
  the .app opened by Finder's `open`, its icon.
- Windows 11 (the VM): the window in the system's look, scaled to the
  screen's DPI; Choose… opens the shell's folder dialog; Enter starts the
  game. The installer: its pages, the launcher run from where it put it,
  installing and uninstalling silently (files, shortcut, Settings' entry).
- Linux (Ubuntu 22.04, GTK 4.6, in Parallels): the window in the desktop's look;
  the .deb installed by apt (its dependencies, the menu, the icon, the
  user's entries taken away) and removed.
