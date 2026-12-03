#!/bin/sh
# Windows: target/wc3-launcher-setup.exe — the installer (NSIS, from
# windows/installer.nsi) with the launcher and wc3-run.exe. Made on any
# system with makensis and the target x86_64-pc-windows-gnu (MinGW).
# wc3-run.exe: $WC3_RUN_EXE, else ../wc3-run's build for that target.
set -eu
cd "$(dirname "$0")"

target=x86_64-pc-windows-gnu
run=${WC3_RUN_EXE:-../wc3-run/target/$target/release/wc3-run.exe}
[ -f "$run" ] || { echo "installer.sh: no wc3-run.exe at $run (cargo build --release --target $target in ../wc3-run, or set WC3_RUN_EXE)" >&2; exit 1; }

cargo build --release --target $target
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
out="$PWD/target/wc3-launcher-setup.exe"
makensis -V2 -INPUTCHARSET UTF8 \
    -DVERSION="$version" \
    -DLAUNCHER="$PWD/target/$target/release/wc3-launcher.exe" \
    -DRUN="$(cd "$(dirname "$run")" && pwd)/$(basename "$run")" \
    -DOUT="$out" \
    windows/installer.nsi
echo "$out"
