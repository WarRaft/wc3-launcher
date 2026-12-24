#!/bin/sh
# From the Mac: the Linux packages (.deb, AppImage; x86-64 and ARM64) of
# HEAD, made in the Ubuntu 22.04 virtual machine (`ssh $LINUX_VM`, wc3linux
# by default) and put in ./target. The commits of the launcher and of the
# crates by path are pushed to it (~/release/<crate>, not GitHub), built in
# ~/release/target. ARM64: compiled there by the cross compiler against
# /srv/launcher-arm64, an ARM Ubuntu's folder, and packed in it (qemu).
# Both are made once by ./linux.sh setup.
set -eu
cd "$(dirname "$0")"
vm=${LINUX_VM:-wc3linux}

if [ "${1:-}" = setup ]; then
    ssh "$vm" 'sh -s' <<'END'
set -eu
sudo apt-get install -y -qq git curl pkg-config libgtk-4-dev libasound2-dev librsvg2-common file debootstrap qemu-user-static binfmt-support gcc-aarch64-linux-gnu g++-aarch64-linux-gnu
[ -x ~/.cargo/bin/cargo ] || curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal
~/.cargo/bin/rustup target add aarch64-unknown-linux-gnu
arm=/srv/launcher-arm64
[ -d $arm/usr ] || sudo debootstrap --arch=arm64 --variant=minbase --components=main,universe --include=ca-certificates,curl,file,python3-minimal jammy $arm http://ports.ubuntu.com/ubuntu-ports
# With its updates, as a system in use: the AppImage carries its libraries.
for s in jammy jammy-updates jammy-security; do echo "deb http://ports.ubuntu.com/ubuntu-ports $s main universe"; done | sudo tee $arm/etc/apt/sources.list >/dev/null
trap 'sudo umount $arm/proc' EXIT
sudo mount -t proc proc $arm/proc
sudo chroot $arm sh -c 'export DEBIAN_FRONTEND=noninteractive; apt-get update -qq && apt-get upgrade -y -qq && apt-get install -y -qq --no-install-recommends libgtk-4-dev libasound2-dev librsvg2-common gsettings-desktop-schemas pkg-config binutils patchelf desktop-file-utils'
END
    exit
fi

ssh -o ConnectTimeout=10 "$vm" 'test -d /srv/launcher-arm64/usr/include/gtk-4.0' || { echo "linux.sh: $vm doesn't answer, or isn't set up (./linux.sh setup)" >&2; exit 1; }

# The crates by path (wc3-run's CI's list), beside the launcher.
crates="wc3-launcher wc3-run parser-rs bni-rs blp-rs mdx-rs w3g-rs jass-rs jass-vm jass-state zinc-rs wc3-build as-rs doo-rs lua-rs slk-rs w3abdhqtu-rs w3c-rs w3i-rs w3r-rs w3s-rs wtg-rs w3e-rs as-cpp"
ssh "$vm" "mkdir -p ~/release && cd ~/release && for c in $crates; do [ -d \$c/.git ] || git init -q \$c; done"
for c in $crates; do
    git -C "../$c" push -q --force --no-verify "$vm:release/$c" HEAD:refs/heads/release
done
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
ssh "$vm" "crates='$crates' sh -s" <<'END'
set -eu
. ~/.cargo/env
cd ~/release
for c in $crates; do git -C $c checkout -q --detach --force release; done
export CARGO_TARGET_DIR=$HOME/release/target
cd wc3-launcher
mkdir -p target
rm -f target/*.deb target/*.AppImage
./deb.sh
./appimage.sh

arm=/srv/launcher-arm64 t=aarch64-unknown-linux-gnu
PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_SYSROOT_DIR=$arm \
PKG_CONFIG_LIBDIR=$arm/usr/lib/aarch64-linux-gnu/pkgconfig:$arm/usr/share/pkgconfig \
CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc CXX_aarch64_unknown_linux_gnu=aarch64-linux-gnu-g++ \
CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-Clink-arg=--sysroot=$arm" \
    cargo build --release --target $t
# Packed inside the ARM folder (mounted for the time of it).
sudo mkdir -p $arm/release
trap 'sudo umount $arm/release $arm/proc $arm/dev 2>/dev/null || true' EXIT
sudo mount --bind "$HOME/release" $arm/release
sudo mount -t proc proc $arm/proc
sudo mount --bind /dev $arm/dev
sudo chroot $arm sh -c "cd /release/wc3-launcher && export BUILT=/release/target/$t && ./deb.sh && ./appimage.sh"
sudo chown "$(id -u):$(id -g)" target/*
END
mkdir -p target
scp -q "$vm:release/wc3-launcher/target/wc3-launcher[_-]$version[_-]*" target/
ls -l target/wc3-launcher[_-]"$version"[_-]*
