#!/bin/sh
# tests/drive.sh for the Windows VM, from the Mac: the launcher in the
# signed-in user's desktop session (ssh has none of its own), driven over ssh.
#   tests/drive-win.sh install             builds and copies it (C:\Games\drive)
#   tests/drive-win.sh start <game folder> tests/drive-win.sh stop
#   TAKEN=6F000000 tests/drive-win.sh start ...   that address taken in it
#                                          before it runs (tests/taken.ps1)
#   tests/drive-win.sh fetch <file there> <file here>
#   tests/drive-win.sh <command> ...       as `wc3-launcher drive`
# WC3VM: the ssh name (wc3vm).
set -e
cd "$(dirname "$0")/.."
. ./target-dir.sh
vm=${WC3VM:-wc3vm}
at='C:\Games\drive'
win() { ssh -q -o BatchMode=yes "$vm" "$1"; }
case $1 in
install)
    cargo build --release --features native --target x86_64-pc-windows-gnu
    win "if not exist $at mkdir $at"
    scp -q "$built/x86_64-pc-windows-gnu/release/wc3-launcher.exe" "$vm:C:/Games/drive/"
    ;;
start)
    game=${2:?the game\'s folder there}
    d=$(mktemp -d)
    printf '[game]\r\nfolder="%s"\r\n' "$game" > "$d/launcher.bni"
    exe="$at\\wc3-launcher.exe"
    [ -n "$TAKEN" ] && exe="powershell -NoProfile -ExecutionPolicy Bypass -File $at\\taken.ps1 $exe $TAKEN"
    printf 'set WC3_LAUNCHER_DRIVE=47126\r\nset WC3_LAUNCHER_SETTINGS=%s\r\nset WC3_LAUNCHER_NO_UPDATE=1\r\nset WC3RUN_ACTIVE=1\r\n%s > %s\\out.txt 2>&1\r\n' "$at" "$exe" "$at" > "$d/start.cmd"
    scp -q "$d/launcher.bni" "$d/start.cmd" tests/taken.ps1 "$vm:C:/Games/drive/"
    rm -r "$d"
    win "schtasks /create /tn wc3drive /tr $at\\start.cmd /sc once /st 00:00 /it /f >nul 2>&1 & schtasks /run /tn wc3drive >nul"
    "$0" list > /dev/null && echo started
    ;;
stop) win "powershell -NoProfile -Command \"Get-Process wc3-launcher -ErrorAction SilentlyContinue | Where-Object Path -like '$at\\*' | Stop-Process\" & schtasks /delete /tn wc3drive /f >nul 2>&1" || true ;;
fetch) scp -q "$vm:$2" "$3" ;;
*)
    line=
    for a in "$@"; do line="$line \"$a\""; done
    # (chcp 65001: the answer in UTF-8, the command's words too.)
    win "chcp 65001 >nul & set WC3_LAUNCHER_DRIVE=47126& $at\\wc3-launcher.exe drive$line"
    ;;
esac
