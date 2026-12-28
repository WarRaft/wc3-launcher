# wc3-launcher

Warcraft III 1.26a's launcher and the WarRaft lobby: the game's folder
chosen and checked; the site's maps and games listed, joined, hosted; chat;
the game started by [wc3-run](../wc3-run). One window in each system's own
interface: AppKit (macOS), Win32 (Windows), GTK 4 (Linux).

## At a glance

- **Code:** `src/main.rs`; `src/ui/` (`common.rs`: what the window shows,
  worked out once — table cells, buttons, a slot's choices, chat rooms,
  hidden tag sets; each system's file only draws it); `src/game.rs` (the
  game in the window; `game::prepare`, `game::join::hiding`);
  `src/lobby.rs`; `src/signin.rs`; `src/desktop.rs` (Linux entries);
  `src/report.rs` (each run's report);
  `src/text.rs` (words); `build.rs` (linked as wc3-run's).
- **Build:** `cargo build --release`, beside bni-rs and parser-rs (path
  deps). Linux: GTK ≥ 4.6 (Ubuntu 22.04) and `libgtk-4-dev`. Windows: the
  manifest (common controls, per-monitor DPI) by `embed-resource`. **Never
  run plain `cargo fmt` here.**
  The packages are built with `--features native`: the game's functions of
  ours as Rust ones ([wc3-run](../wc3-run/docs/game-dll.md#native-functions)),
  minutes more, 3 GB of memory for each of eight crates (so two at a time in
  the virtual machine). Without it the game runs its own code.
- **Package:** `./bundle.sh` (macOS .app), `./installer.sh` (Windows NSIS),
  `./deb.sh` (Linux .deb), `./appimage.sh` (Linux AppImage). **Release:**
  `./publish.sh [version]`, all of it from the Mac (GitHub's Macs queued
  for as long as the build): bumps, commits, tags `v<version>`; builds side
  by side the .app and the Windows setup here (MinGW, `makensis`) and the
  Linux packages in the Ubuntu virtual machine (`linux.sh`, `ssh wc3linux`;
  it must be running); then pushes and makes the GitHub release, notes =
  GitHub's commit list. `LINUX_VM= ./publish.sh`: no Linux packages in this
  release (the older launchers there show the release's page). Logs: `target/publish`; a build that fails
  puts the version back, nothing pushed.
- **`./linux.sh`** alone: HEAD's Linux packages into `target/`. The commits
  go to the VM by `git push` (`~/release/<crate>`). Built in folders of
  Ubuntu 22.04 there (chroot), whatever the VM's own version (24.04 since
  2026-12-24): glibc 2.35 is all the packages ask for, checked before
  packing. `/srv/launcher-x64`: x86-64's packages, and ARM64's program
  cross-compiled against `/srv/launcher-arm64`, in which it's packed under
  qemu. `./linux.sh setup` makes a VM ready (once).
- **Try without the window:** `wc3-launcher join <game> [--start]`
  (`WARRAFT_TOKEN`; game folder from settings or `WC3_GAME`) prints the
  lobby as it changes; `--start` (owner) starts once two are in with the
  map.
- **`wc3-launcher run <folder> [arguments]`** — the game alone, as
  wc3-run plays it, with the launcher's settings (`WC3RUN_REGISTRY`, the graphics; a variable the
  caller set stays).
- **Env:** `WARRAFT_URL` (default https://warraft.org), `WC3_RUN` (another
  wc3-run instead of the launcher's own),
  `WC3_LAUNCHER_NO_UPDATE=1` (not asked at start), `WC3_LAUNCHER_LANG=en|ru|zh`, `WC3_LAUNCHER_PLAY=1` (Play
  pressed once at the start: the game in the window with no clicks, for
  tests), `WC3_LAUNCHER_THEME=dark|light`
  (Windows: instead of the system's), `WC3_LAUNCHER_SETTINGS=<folder>`
  (the settings and logs there, not the user's), `WC3_LAUNCHER_DRIVE=<port>`
  (driven by commands: Testing).
- **Related:** website-rs (site, `/api/ws`, `/api/play`, `/api/maps`),
  wc3-host (the bot in the site), wc3-run (the game).
- **A map's assets** (`assets.bni`: the asset store's models and
  textures, website-rs README "`assets.bni`"): what the map lacks in the
  user's assets folder downloaded (`lobby.rs` `download_assets`: 4 at
  once, each tried 3 times, checked against its key) after the map, in
  the lobby, said in steps; the player is ready only then. A map played
  otherwise (the menus, Test Map, `run`) gets them from the game
  (wc3-run `game::assets::fetch_by`, given `lobby::fetch_assets`): begun
  as the menus open the map, waited for as it loads.

## Rules

- **One live connection, no polling the site:** `/api/ws` WebSocket kept
  (reconnect 2 s after loss, rooms joined again; reconnect as the new user
  on sign in/out); chat, the games list and the joined lobby (`watch`)
  arrive on it as they change. The window draws on a timer, never waits
  for the site.
- **The lobby is the site's and the launcher's, not the game's.** The game
  is started at its map's loading with no menu (`WC3RUN_JOIN`).
- **A player is the user and this window:** a seat made at random when the
  launcher starts, so one account can play in several windows or machines.
- **One program:** wc3-run is a library in the launcher, never a second
  file beside it. A game not in the window is the launcher's own process
  for it (`wc3-launcher run`).
- **One process from lobby to game end.** The game runs
  in the launcher's process on the main thread (from a window timer),
  drawing in a view of the window and taking its events
  (wc3-run `host/embed.rs`); the site's connection is never handed over and
  launcher views can lie over the game (later: global chat). The game's
  memory (low 4 GB) is reserved first of all, before AppKit
  (`game::prepare`). When a game ends the launcher re-execs itself (same
  pid): a run leaves state in the process. `join`, and a window
  that can't have the game in it (no memory, no surface): a process of its
  own.
- **Words** in three languages (`text.rs`, `graphics.rs`): English,
  Russian, Chinese (Simplified). `WC3_LAUNCHER_LANG=en|ru|zh`, else
  `launcher.bni`'s `[launcher] language`, else the system's (Russian also
  for Ukrainian and Belarusian, Chinese for any Chinese, else English).
  Every step said as it goes (`View::said`, in the side and on the map's
  and the lobby's pages): looking for a lobby, opening one, joining, the
  map's download in MB and percent (or "already in the game's folder"),
  where the lobby is (players in, who starts it), the game starting; the
  game's black till its loading screen says what it waits for
  (`WC3RUN_WAITING`, wc3-run's).
- **The system's theme, as it changes.** macOS follows it
  itself. Linux: GTK takes the theme, font and icons (the AppImage too:
  linuxdeploy's hook forces Adwaita and X11, `appimage.sh` takes that
  out); light or dark by the settings portal, and the colours desktop
  tools write in `gtk-4.0/gtk.css` under libadwaita's names
  (`window_bg_color` …) are the launcher's (`ui/gtk_theme.rs`); libadwaita
  1.6's way (`--window-bg-color`, `@media (prefers-color-scheme: dark)`,
  `rgb(r g b / a)`), which GTK before 4.16 doesn't read, is read by the
  launcher (`colors.rs` `css_colors`, the `@import`s followed) and given
  to GTK under the old names, GTK's warnings of it said in one line
  (`gtk.css: N rules this GTK can't read`; checked on the Linux VM, GTK
  4.6); Windows' controls have none: `ui/windows.rs` reads
  `AppsUseLightTheme`, sets Explorer's dark themes (`DarkMode_Explorer`,
  `DarkMode_CFD`, uxtheme's `SetPreferredAppMode`/`AllowDarkModeForWindow`
  by ordinal), the title bar by DWM, the backgrounds and text by
  `WM_CTLCOLOR*`, the lists' headers by custom draw; again on
  `WM_SETTINGCHANGE` "ImmersiveColorSet".
- **Updates from the GitHub releases** (`update.rs`), at the side's
  bottom: this version, what's being done, a button (Check for
  updates, Restart, Download). The latest asked once a run, and by the
  button; a newer one's file for this install downloaded (size and SHA-256
  the release's), put in place, the launcher started again as it: the .app
  and the AppImage replaced, Windows' setup run as the launcher ends (`/S
  /R`: silent, launcher started again; the installer waits for the old exe
  to end). At once when nothing's interrupted (no lobby, no game, not
  signing in), else by the button. A version is tried by itself once
  (`<settings>/update/tried`): no loop over one that doesn't take. A .deb
  and a build that's none of these (a developer's) only say the version is
  out, the button its page; a developer's asks only by the button. Tested
  whole by `WC3_LAUNCHER_RELEASES=<url>`: a server of one's own giving
  GitHub's JSON (`tag_name`, `assets`) and a build with a higher version.
- **Settings are the launcher's own** (hidden tag sets aren't the site's
  profile). Uninstalling leaves them (other wc3 tools read them).

## Reference: the window

A strip over the first two columns (the header: WarRaft — the launcher),
then three columns as the system's Settings (the version and its update
at the side's bottom: Rules):

- **Sidebar:** the user (Sign in…, Sign out) and the menu, each with its
  icon:
  - **Games** — the site's maps, the one list to find what to play (the
    site's Games page: its cards, same `/api/maps`: posts tagged #map,
    each its newest file with its w3i's name, type, players, author; a
    card its picture, kept in `<settings>/cache/pictures`, the players and
    games now over it, the post's title, author · type). Search;
    filter by players and type; hosted-only switch; hidden tag sets
    (Filters' second row: Hide tags → New set…, a token field of the
    site's tags; each set shown beside, Show again in the pull-down; a map
    whose post has all of a set's tags isn't listed: the site's `hide=`).
    An empty list says what was asked left maps out, not "no maps". A card
    pressed: the map's page (‹ All maps back): its picture, what it is, its
    description; **Play** (a quick game: the map's quick lobby with room
    joined, one opened if none, started by the site once full: website-rs
    `POST /api/games {quick}`), **Host** (one's own lobby), each with what
    it does said beside it; what's going on; its games now: Join.
  - **Lobby** — the joined game's.
  - **Warcraft III** — the folder (Choose…: the system's folder dialog;
    says at once 1.26a by Game.dll's version 1.26.0.6401, another version
    — wc3-run runs 1.26a only — or not the game), Play (Enter).
  - **Settings** — the game's graphics (`graphics.rs`: wc3-run's
    `WC3RUN_MSAA`, `_ANISO`, `_SHARPEN`, `_SHADOWS`, `_SHADOW_STRENGTH`,
    `_CONTACT`, `_SSAO`, `_REFLECTIONS`, `_PIXEL_LIGHTS`, `_A2C`): a
    switch or a pop-up each, kept at once in `[graphics]` (a key only
    where it isn't wc3-run's default), given to the game as its
    environment when it starts (`game_env`; in-window: set before the
    game, taken out again when the launcher starts again). **The launcher's
    colours on the site** (`[launcher] colors_to_site=1`, off by
    default): the look the launcher is in (`colors.rs` `Look`: dark or
    light and its palette: the window's background, the panels', the
    text, the accent, the borders; macOS the appearance's
    `windowBackgroundColor`, `controlBackgroundColor`, `labelColor`,
    `controlAccentColor`, `separatorColor`; GTK libadwaita's
    `window_bg_color`, `sidebar_bg_color` / `view_bg_color`,
    `window_fg_color`, `accent_color` / `accent_bg_color`, `borders`, a
    desktop's own (yami, matugen ...) among them; Windows the theme's
    background, fields and text and DWM's `AccentColor`) put in the
    signed-in user's warraft.org theme (`PUT /api/me/theme`): its
    scheme's palette (`palette-dark` / `palette-light`: the site shows it
    as it is), background and accent; the other scheme and the mode as
    the account has them. Sent at start, at
    sign-in and when the look changes; said in the side's line.
  - **Reports** — a report of each run of the game (`report.rs`), to
    send when it stops: `<settings folder>/logs/game-<UTC time>.txt`, the
    newest 20. At its top the launcher, the system (Linux: os-release,
    the kernel, the session: Wayland or X), the game's folder and
    Game.dll's version, wc3-run, its settings; then all wc3-run says
    (its log, a fault's report: `wc3_run::crash`); then how it ended
    (`wc3-launcher: the game ended: signal 11 SIGSEGV`). wc3-run's own
    process: its output read through pipes (and on the launcher's
    stderr), its end waited for; a stop not by the game's leave says so
    in the status with the report's path and shows this page. The game
    in the launcher's process (macOS): the process's stdout and stderr
    into the report alone (a crash ends the launcher too), the next
    launcher finds it unfinished and shows it. The list (each: when, how
    it ended), the chosen one's text, Show in Finder / Explorer / Files
    (the file chosen there, to drag into a chat: `open -R`, `explorer
    /select,`, `org.freedesktop.FileManager1.ShowItems`, else its
    folder), Copy.
- **Middle:** the menu's page.
- **Right: chat** — **Show in the game** over it (`[launcher]
  chat_in_game`, 1 by default; 0: the game takes the whole window); rooms: everyone's; the map's (the joined game's map,
  else the one chosen in Games); the joined game's players'. New lines of
  another room counted in its name.

**The main thread's stack** is 64 MB, where the game runs: macOS and
Windows by the program's header (build.rs), Linux by the limit raised and
the launcher started again once (`wc3_run::os::process_ready`); 8 MB
wasn't enough for a replay's deep frees. On Windows the same call keeps
Game.dll's address free (wc3-run's `docs/game-dll.md`): the task list may show two
launchers, the first waiting for the second.

**In the game:** wc3-run in the launcher's process (`game.rs`), on the
main thread, the window's events taken at the game's pumps; the window
becomes the game (4:3, three quarters of the screen's height, the chat
within the screen's width) with the chat column beside it; the chat field
clicked takes the keys, the game clicked takes them back, Enter says the
line and returns keys. Closing or Quit asks the game to close (in a game
it asks first); the game's end starts the launcher again (exec; Windows: a
new process). Play without a lobby shows the game at once.

**The whole screen:** Settings → The game (`[graphics] screen`, 1; the
launcher's own key, not given to wc3-run), and Alt+Enter while playing
(macOS: Ctrl+Cmd+F, the green button), kept for the next game. The chat
column stays beside it if it's shown in the game. Started so, the game
has the screen's resolution; turned while playing, its picture is scaled
(wc3-run's `embed_resize`). Each system:

- **macOS:** an `NSView` the game draws in, AppKit's events read from
  its queue (wc3-run's `host/embed.rs`). The whole screen: the window's
  own (a Space); the game begins once the window is there
  (`windowDidEnterFullScreen`), at the loop's next turn.
- **Linux:** a `DrawingArea` the game's size, the game's surface over it
  (Wayland subsurface or X11 child window: wc3-run's
  `host/embed_linux.rs`); the area's controllers give the game the pointer,
  the wheel (notches) and keys (hardware codes, evdev's + 8, as Windows'
  virtual keys; the text by the keyval, none with Ctrl); the window's
  activity its focus. The game starts once the area is laid out at its
  size (a tick callback), from an idle callback (the window's timer free to
  fire in the game's pumps). GTK draws with cairo (`GSK_RENDERER`, unless
  set): wgpu's GL and GTK's on one thread clash on X11. The whole screen:
  the window made resizable first, a frame later `fullscreen()` (asked at
  once, Mutter keeps it at its largest size, still the old one).
- **Windows:** winit's child window (wc3-run's `embed_in`) at the left of
  the client area; the side and the pages hidden, the chat moved beside.
  A click on the game (`WM_PARENTNOTIFY`) and the window's own focus
  (`WM_SETFOCUS`) give the game's child the keys (the visible child there:
  `ChildWindowFromPointEx`); Enter in the chat's line by a subclass (no
  `IsDialogMessage` in the game's pumps). The whole screen: the window
  without a frame, its monitor's size (`lay_out_game`). Started from the timer outside
  the state's borrow (the game's pumps send the window its messages).

## Reference: the lobby

- **Join** (signed in) puts the player in the game and downloads its map
  into `Maps\Download` (the name the bot gives). Slots shown as the game's
  lobby: a row a slot — colour, player (owner ★) or what it is (open,
  closed, computer of a level), team, colour, race, handicap — pop-ups
  enabled for what this player may change (their own slot; the owner's:
  open, closed or computer for an empty slot and a computer's choices;
  anyone's: **Take** an open slot), by the map's layout as the site allows.
  Chat (**Say**); the owner's **Start** begins a countdown (lobby asked
  twice a second).
- **When the countdown ends:** wc3-run started with `WC3RUN_JOIN` (the
  player's name; from the main menu with no menu shown straight to
  loading), its UDP 6112 a free port of its own (`WC3RUN_UDP_PORT`: two
  games on one machine apart). The launcher sends it the site's GAMEINFO
  every 2 s from 127.0.0.1 with the port of its own TCP listener on
  127.0.0.1, and carries its TCP bytes to the site's bot over a WebSocket
  (`/api/play`, rustls with ring and webpki roots). The bot starts the game
  once everyone's in. wc3-run, joining, answers the main menu's
  `-loadfile` check as handled and draws black and silent until Game.dll's
  loading screen is up.
- **Leave** leaves the lobby (or the game: DECREATEGAME). **Host** (signed
  in): a site map hosted by the bot and joined.
- **A developer's wc3-run** instead of the launcher's own: `WC3_RUN`, for a
  game in a process of its own.

## Reference: `wc3-launcher run`

`wc3-launcher run <folder> [arguments]`: the game alone in a process of
its own, as the lobby and Play start it where it isn't in the window
(`main.rs` `game_process`). VS Code's Test Map doesn't need the launcher:
`wc3` has wc3-run in it (`wc3 run`). Both run it by `wc3_run::user`, with
the settings kept here (`[graphics]`, `game.bni`).

## Reference: sign-in, settings, platform

- **Sign in…** (`signin.rs`): registers the launcher with the site as a
  program (OAuth, PKCE, a 127.0.0.1 redirect), opens the browser (the
  address also shown in the window, with the browser's error if it
  couldn't open); the token is kept until revoked on the site (`/files`,
  its connections).
- **`launcher.bni`** in the wc3 settings folder
  (`~/Library/Application Support/wc3`, `%APPDATA%\wc3`,
  `$XDG_CONFIG_HOME/wc3`, else `~/.config/wc3`); values are BNI strings as
  bni-rs writes them (`string::quote`); `hide` one tag set a line, tags by
  commas:

  ```
  [game]
  folder="C:\Games\Warcraft III"

  [site]
  token="…"

  [maps]
  hide="UjAPI,changelog"

  [graphics]
  antialiasing="1"
  shadows="0"
  ```
- **Icon:** the site's raft (`icon/launcher.svg` = website-rs
  `public/icon.svg`); Windows resources `icon/launcher.ico` (16–256), the
  .app's `icon/launcher.icns` (16–1024), Linux the user's icon theme. The
  SVG changed: `icon/icns.sh` (`rsvg-convert`, `iconutil`; never in CI:
  Homebrew has no bottles for Intel Macs any more, librsvg there builds
  LLVM for hours).
- **Linux desktop entries** (written at start when no package put them,
  where they differ, in `~/.local/share/applications`):
  `org.warraft.Launcher.desktop`, the icon (`icons/hicolor/scalable/apps`),
  `org.warraft.Game.desktop` (hidden: names wc3-run's window, app id
  `org.warraft.Game`). Run from the .deb, it writes none and removes those
  an earlier run wrote. Run as an AppImage, `Exec` is the AppImage's file
  (`$APPIMAGE`), not the mount it runs from.
- **Where the binary is**: the package scripts and `tests/drive*.sh` take
  it from cargo's build folder (`target-dir.sh`: `cargo metadata`; under
  Work one folder shared by the projects, `Work/target`); the packages,
  `target/drive` and `target/linuxdeploy` stay in `./target`.
- **.app** (`bundle.sh`): `target/release/Warcraft III.app` — the launcher, icon,
  `Info.plist` (`org.warraft.Launcher`,
  `Cargo.toml`'s version), ad hoc signed.
- **Windows installer** (`installer.sh`, NSIS `makensis` +
  `x86_64-pc-windows-gnu`, any system): `target/wc3-launcher-setup.exe`.
  Per user, no
  admin: `%LOCALAPPDATA%\Programs\Warcraft III Launcher`, Start menu
  shortcut (desktop if asked), uninstaller in Settings → Apps; English,
  Russian, Ukrainian, Belarusian; `/S` silent, `/R` the launcher started
  after (an update).
- **.deb** (`deb.sh`, `dpkg-deb`): `target/wc3-launcher_<version>_<arch>.deb`
  (amd64, arm64: the system's)
  — the launcher in `/usr/lib/wc3-launcher`,
  `/usr/games/wc3-launcher`, entries and icon in `/usr/share`. Depends on
  GTK 4.6, glibc 2.35, and what the game loads: ALSA, Vulkan, Wayland or
  X11, xkbcommon.
- **AppImage** (`appimage.sh`): `target/wc3-launcher-<version>-<arch>.AppImage`
  (x86_64, aarch64: the system's), any distribution with glibc ≥ 2.35, no
  install. linuxdeploy (fetched into `target/linuxdeploy/<arch>`, or
  `$LINUXDEPLOY_DIR`) with its GTK plugin carries GTK 4 and what it
  links; Vulkan, Wayland or X11 and xkbcommon stay the system's (the game
  loads them itself: a driver must match its system). Tools run without
  FUSE (`APPIMAGE_EXTRACT_AND_RUN`).

## Testing

`src/drive.rs`: the launcher driven by commands, on all three systems. No
system's clicks (they need the window in front, the screen unlocked, the
right to post events): the window's own controls are walked and told, on
its timer, the game's running too. Started with `WC3_LAUNCHER_DRIVE=<port>`
it listens on 127.0.0.1; `wc3-launcher drive <command>` sends one.

- `tests/drive.sh start <game folder>`, then `tests/drive.sh list`,
  `press Play`, `choose "Warcraft III"`, `type Search losttemple`,
  `shot w.png`, `game click 0.83 0.23` (parts of the game's size),
  `game key 1b`, `game shot g.png`, `wait Reports 10`, `close`, `stop`:
  macOS and Linux (there with the desktop session's variables). Its own
  settings in `target/drive`, nobody's token. The commands: `drive.rs`'s top.
- `tests/drive-win.sh install`, `start 'C:\Games\WC3'`, the same commands:
  the Windows VM from the Mac, in the signed-in user's session.
- `TAKEN=6F000000 tests/drive-win.sh start ...`: Game.dll's address taken
  in the launcher before it runs (`tests/taken.ps1`): the game must start
  as ever. `tests/once.ps1`: how many processes `run` makes of itself (1; a
  few with the address taken), after any change to `process_ready`.
- `list` ends with the launcher's other windows (`Window "Choose…"`): a
  dialog opened or not. They're the system's, not driven; on macOS a modal
  one stops the timer till it's closed.

## Tested

- 2026-12-14, by `tests/drive*.sh`: the game started and left, Single Player
  pressed in it, on macOS and Windows, with another program's msvcr80.dll in
  the game's folder (the launcher 0.0.11 loaded it and stopped at
  `EncodePointer`); on Linux (GTK 4.6.9, Wayland, and the AppImage) the folder
  dialog (issue 1: it was let go as it was shown).
- The GTK window on a small or scaled screen: W by H less where the screen
  has no room (`screen_size`: GNOME without fractional scaling gives a
  scaled screen's whole pixels, its `layout-mode` asked), the pages and the
  side scroll, the columns narrow with the window, the game's size by the
  same room. Seen at 1920x1080 scaled by 2 (960x540): a GNOME in a window,
  `MUTTER_DEBUG_DUMMY_MODE_SPECS=1920x1080 MUTTER_DEBUG_DUMMY_MONITOR_SCALES=2
  dbus-run-session gnome-shell --nested --wayland --no-x11 --wayland-display
  small`, the launcher with its `WAYLAND_DISPLAY` and session bus.
- The game in the window (2026-12-07, `WC3_LAUNCHER_PLAY=1`): Linux VM
  (Ubuntu 22.04 ARM64, GNOME 42) on Wayland and on X11 (`GDK_BACKEND=x11`:
  a click opened Single Player, Escape went back, by xdotool; the window's
  close: the game left, the launcher again); Windows 11 VM (a click and
  Escape by SendInput, the window's close: the game left, a new launcher).
  The game's menu drawn beside the chat on both.
- Lobby in the window (macOS, local site): maps table (four maps), Lost
  Temple hosted, a second user by `join`; the host's race (Orc) and an open
  slot made Computer (Normal) seen by the second player.
- Two `join`s (two users, one folder, second's UDP 6113): map downloaded,
  chat, countdown 5…1, both games started with no menu and playing. One
  user in two windows in one game, both playing.
- Two wc3-run games on one Mac, each joined by a launcher, started by
  `!start`, both playing.
- warraft.org (Cloudflare, nginx): two games on one Mac joined a game
  hosted there (Последние Стражи, 3.9 MB, downloaded by both), started,
  loaded, in step.
- The window on macOS, Windows 11 (VM: native look, DPI scaling, folder
  dialog, Enter starts; installer pages, silent install/uninstall; the
  dark theme, switched live with the system's) and
  Ubuntu 22.04 (GTK 4.6, Parallels: three columns; .deb installed by apt
  and removed). The .app opened by Finder, its icon.
