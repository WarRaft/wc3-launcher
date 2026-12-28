#!/bin/sh
# Windows: target/wc3-launcher-setup.exe — the installer (NSIS, from
# windows/installer.nsi) with the launcher. Made on any
# system with makensis and the target x86_64-pc-windows-gnu (MinGW).
set -eu
cd "$(dirname "$0")"
. ./target-dir.sh

target=x86_64-pc-windows-gnu

cargo build --release --features native --target $target
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
out="$PWD/target/wc3-launcher-setup.exe"
makensis -V2 -INPUTCHARSET UTF8 \
    -DVERSION="$version" \
    -DLAUNCHER="$built/$target/release/wc3-launcher.exe" \
    -DOUT="$out" \
    windows/installer.nsi
echo "$out"
