#!/bin/sh
# The launcher started for a test, on this machine, driven by commands
# (src/drive.rs): its own settings folder (no one's token, the game's folder
# given), not in front of the user's windows.
#   tests/drive.sh start <game folder>   starts it, waits till it answers
#   tests/drive.sh stop
#   tests/drive.sh <command> ...         as `wc3-launcher drive` (list, press ...)
# Pictures: .png is made of the game's .bmp on macOS. WC3_LAUNCHER: another
# build; DRIVE: the folder of its settings and log (target/drive).
set -e
here=$(cd "$(dirname "$0")/.." && pwd)
. "$here/target-dir.sh"
bin=${WC3_LAUNCHER:-$built/release/wc3-launcher}
at=${DRIVE:-$here/target/drive}
export WC3_LAUNCHER_DRIVE=${WC3_LAUNCHER_DRIVE:-47126}
case $1 in
start)
    game=${2:?the game\'s folder}
    mkdir -p "$at"
    printf '[game]\nfolder="%s"\n' "$game" > "$at/launcher.bni"
    WC3_LAUNCHER_SETTINGS="$at" WC3_LAUNCHER_NO_UPDATE=1 WC3RUN_ACTIVE=1 nohup "$bin" > "$at/out.txt" 2>&1 &
    echo $! > "$at/pid"
    "$bin" drive list > /dev/null && echo "started: $(cat "$at/pid"), settings and logs in $at"
    ;;
stop)
    # (The launcher starts itself again in the same process.)
    kill "$(cat "$at/pid")" 2> /dev/null || true
    # (Gone before another starts: GTK gives its window to the one running.)
    while kill -0 "$(cat "$at/pid")" 2> /dev/null; do sleep 0.2; done
    rm -f "$at/pid"
    ;;
game)
    if [ "$2" = shot ] && [ "${3%.png}" != "$3" ]; then
        "$bin" drive game shot "${3%.png}.bmp" && sips -s format png "${3%.png}.bmp" --out "$3" > /dev/null && rm "${3%.png}.bmp"
    else
        "$bin" drive "$@"
    fi
    ;;
*) "$bin" drive "$@" ;;
esac
