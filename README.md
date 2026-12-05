# wc3-launcher

Warcraft III 1.26a's launcher: the game's folder chosen and checked, the
game started by [wc3-run](https://github.com/WarRaft/wc3-run). One window
in each system's own interface: AppKit on macOS, Win32 on Windows, GTK 4
on Linux. And the lobby: the games hosted on the WarRaft site listed,
joined and hosted.

## What it does

The window (macOS) is in three columns, as the system's Settings: on the
left a sidebar with the user (Sign in…, Sign out) and the menu — **Games**
(the site's maps: the one list where one looks for what to play, the
site's Games page as a list, from the same `/api/maps`: searched, filtered
by players and type, the hosted only by a switch, sets of tags hidden
(Filters' second row: Hide tags → New set…, a token field offering the
site's tags; each set shown in a line beside it and Show again in the
pull-down; a map whose post has all of a set's tags isn't listed: the
site's `hide=`; the sets are the launcher's own, in its settings, not
the site's profile; an empty list says what's asked left the maps out,
not "no maps"); each map's games now
counted, the chosen map's games under it: Join, or Host it), **Lobby**
(the joined game's), **Warcraft III** (the folder, Play), each with its
icon; in the middle the menu's page; on the right **the chat**: its room
chosen (everyone's; the map's: the joined game's map, else the one chosen
in Games; the joined game's, its
players', shown when it's joined), its lines, a line to say (a room's
new lines counted in the room's name while another's shown). The chat is
the site's live connection (`/api/ws`, a WebSocket kept: connected again
2 s after it's lost, its rooms joined again; connected again as who it is
when one signs in or out), no asking the site on a timer: the games' list
and the joined game's lobby come on it too (`watch`), sent as they change. When the game
starts, the window is the game and the chat's column beside it: a player
goes on chatting in the game (the chat's field clicked takes the keys,
the game clicked takes them back; Enter says the line and gives the keys
back to the game). Windows and Linux: the same window, the same columns
and pages (what they show worked out once, `src/ui/common.rs`: the
tables' cells, the buttons, a slot's choices, the chat's rooms, the sets
of tags hidden; each system's file only draws it): Win32's list views
and combo boxes, GTK's column views and drop-downs. There the game is a
window of its own (wc3-run started), the chat in the launcher's.

- **The game's folder** (Choose…): the system's own folder dialog. What's
  there is said at once: Warcraft III 1.26a (Game.dll's file version,
  1.26.0.6401), another version (wc3-run runs 1.26a only), or not the
  game (no Game.dll).
- **Play**: the game on the folder's War3.exe. Enter plays. On macOS
  it's played **in the launcher's window** (`game.rs`): wc3-run is a
  library of the launcher, run in its process on the main thread (from a
  timer of the window's), drawing in a view of the window and taking its
  events from there (wc3-run's `host/embed.rs`); the window takes the
  game's size (4:3, three quarters of the screen's height) and the
  chat's beside it, the menu's pages make way. One process from the lobby to the game's end: the
  site's connection never handed over, and the launcher's own views can
  lie over the game (a layer above the game's view: the global chat
  later). The game's memory (the low 4 GB) is reserved first of all, before
  AppKit (`game::prepare`), the binary linked as wc3-run's (`build.rs`).
  A lobby's game starts **at its map's loading**, as `-loadfile` starts a
  map: wc3-run, joining, answers the main menu's `-loadfile` check as
  handled (the menu never shows) and draws black, silent, till Game.dll's
  loading screen is on the screen (`game::join::hiding`). Play (no lobby) shows the game at once.
  Closing the window or Quit while it runs asks the game to close (in a
  game it asks first). A game run leaves its state in the process: when
  it ends the launcher starts itself again (`exec`, the same pid). On
  Windows and Linux, and for `join` from a terminal, wc3-run is started
  in a process of its own (the launcher stays) — the window there next.
- **wc3-run** is looked for: `WC3_RUN`, beside the launcher (they ship
  together), on `PATH`, in the settings folder for wc3 (a developer links
  their build there).
- **The lobby** (`lobby.rs`): the games of the WarRaft site
  ([website-rs](https://github.com/WarRaft/website-rs), its host bot
  [wc3-host](https://github.com/WarRaft/wc3-host)) in a table (name,
  map, host, players, state),
  sent by the site as they change on its live connection (the window
  draws it on a timer, never waits for the site). A game's lobby is the site's
  and the launcher's, not the game's: **Join** (signed in) puts the
  player in it (a player is the user and this window: a seat made at random as the
launcher starts, so one may play in several windows, or on two machines
under one account) and downloads its map into the game's `Maps\Download`
  (the name the bot gives it there); the window shows its slots as the
  game's own lobby does, a row a slot: its colour, its player (the owner
  ★) or what it is (open, closed, a computer of a level), team, colour,
  race and handicap, as pop-ups enabled for what this player may change
  (their own slot; the owner's: open, closed or a computer for a slot
  without a player, and a computer's choices; anyone's: **Take** an open
  slot), by the map's layout as the site allows it. Then its chat
  (**Say**) and, once the owner's **Start** began it, its countdown, the
  lobby asked twice a second. When the countdown ends
  the launcher starts the game (wc3-run with `WC3RUN_JOIN`, the player's
  name in the game: from the main menu, with no menu shown, straight to
  the loading; its UDP 6112 a free port of its own, `WC3RUN_UDP_PORT`: two
  games on one machine apart), tells it there's a game on the local
  network (the site's announcement, GAMEINFO, to that port from 127.0.0.1, every 2 s, with the
  port of a TCP listener of its own on 127.0.0.1), and carries its TCP
  bytes to the site's bot over a WebSocket (`/api/play`, rustls with ring
  and webpki's roots) and back; the bot starts the game once everyone's
  in. **Leave** leaves the lobby (or the game: the game taken out of the
  list, DECREATEGAME). **Host** (signed in): a map of the site hosted by
  the bot and joined: the maps in a table of their own (the site's
  `/api/maps`: the posts tagged #map, each its newest file, with its
  w3i's name, type: melee, custom forces or fixed settings, players and
  author), the chosen one's description under it. The
  site: `WARRAFT_URL`, else https://warraft.org. `wc3-launcher join
  <game> [--start]` joins without the window (`WARRAFT_TOKEN`; the game's
  folder the settings' or `WC3_GAME`), the lobby printed as it changes;
  `--start`, the owner's, starts it once two are in with the map: to try it.
- **Signing in** (`signin.rs`): **Sign in…** registers the launcher
  with the site as a program (OAuth, PKCE; an address on 127.0.0.1 to
  come back to), opens the site in the browser (the page's address shown in the window
too, to open by hand, with the browser's error if it couldn't be
opened), the user allows it there;
  the token is kept in the settings till it's revoked on the site (its
  connections, `/files`).
- **Settings**: `launcher.bni` in the settings folder for wc3
  (`~/Library/Application Support/wc3`, `%APPDATA%\wc3`,
  `$XDG_CONFIG_HOME/wc3`, else `~/.config/wc3`):

  ```
  [game]
  folder="C:\Games\Warcraft III"

  [site]
  token="…"

  [maps]
  hide="UjAPI,changelog"
  hide="Map"
  ```

  The value a BNI string as bni-rs writes it (`string::quote`); `hide`
  a set of tags hidden from Games a line, its tags' names by commas.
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

- The game's lobby in the window (macOS, against the site run here):
  the maps' table (four maps, their w3i read), Lost Temple hosted from
  it, a second user by `wc3-launcher join`; the host's race chosen from
  its pop-up (Orc), an open slot made Computer (Normal) (given a colour
  nobody had), both seen by the second player.

- The lobby in the launcher (macOS, against the site run here): two
  `wc3-launcher join` (two users, one game folder, the second's UDP on
  6113), the map downloaded, the chat, the owner's countdown 5…1, both
  games started with no menu and playing. And one user in two windows
  (hosttest, hosttest2) in one game, both playing.
- The lobby (macOS, against the site run here): two games of wc3-run
  on one Mac (the second's UDP on 6113: `WC3RUN_UDP_PORT`, which the
  launcher follows), each joined by a launcher, the map downloaded from
  the site's bot, started by the owner's `!start`, both playing it. The
  window on macOS, Windows 11 and Ubuntu 22.04 (the site's maps listed
  from warraft.org; TLS by ring on each).
- On warraft.org (through Cloudflare and nginx): two games of wc3-run
  on one Mac joined a game hosted there (Последние Стражи, 3.9 MB: the
  map downloaded from the bot by both), started, loaded, both at the
  map's opening in step.

- macOS: the window, the folder checked, Play's command starting the game;
  the .app opened by Finder's `open`, its icon.
- Windows 11 (the VM): the window in the system's look, scaled to the
  screen's DPI (smaller where the screen's too small for it): the site's
  maps, a map chosen (its words), Filters' row, the menu's pages; Choose… opens the shell's folder dialog; Enter starts the
  game. The installer: its pages, the launcher run from where it put it,
  installing and uninstalling silently (files, shortcut, Settings' entry).
- Linux (Ubuntu 22.04, GTK 4.6, in Parallels): the window in the desktop's
  look, its three columns (the site's maps, the chat);
  the .deb installed by apt (its dependencies, the menu, the icon, the
  user's entries taken away) and removed.
