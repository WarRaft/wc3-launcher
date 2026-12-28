#!/bin/sh
# From the Mac: the Linux packages (.deb, AppImage; x86-64 and ARM64) of
# HEAD, made in the Ubuntu virtual machine (`ssh $LINUX_VM`, wc3linux by
# default) and put in ./target. The commits of the launcher and of the
# crates by path are pushed to it (~/release/<crate>, not GitHub). All is
# built in folders of Ubuntu 22.04, whatever the machine's own version is
# (its glibc, 2.35, is the oldest the packages run on): /srv/launcher-x64
# (x86-64's packages, and ARM64's program by the cross compiler) and
# /srv/launcher-arm64 (what it's linked against; packed in it, by qemu).
# Both are made once by ./linux.sh setup.
set -eu
cd "$(dirname "$0")"
vm=${LINUX_VM:-wc3linux}

if [ "${1:-}" = setup ]; then
    ssh "$vm" 'sh -s' <<'END'
set -eu
sudo apt-get install -y -qq git curl debootstrap qemu-user-static binfmt-support
[ -x ~/.cargo/bin/cargo ] || curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal
~/.cargo/bin/rustup target add aarch64-unknown-linux-gnu
libs="libgtk-4-dev libasound2-dev librsvg2-common gsettings-desktop-schemas pkg-config patchelf desktop-file-utils"
# $1 folder, $2 architecture, $3 where its packages are, $4 what's in it.
# With its updates, as a system in use: the AppImage carries its libraries.
make() {
    [ -d $1/usr ] || sudo debootstrap --arch=$2 --variant=minbase --components=main,universe --include=ca-certificates,curl,file,python3-minimal jammy $1 $3
    for s in jammy jammy-updates jammy-security; do echo "deb $3 $s main universe"; done | sudo tee $1/etc/apt/sources.list >/dev/null
    sudo mount -t proc proc $1/proc
    sudo chroot $1 sh -c "export DEBIAN_FRONTEND=noninteractive; apt-get update -qq && apt-get upgrade -y -qq && apt-get install -y -qq --no-install-recommends $4" || { sudo umount $1/proc; exit 1; }
    sudo umount $1/proc
}
make /srv/launcher-x64 amd64 http://archive.ubuntu.com/ubuntu "$libs git build-essential gcc-aarch64-linux-gnu g++-aarch64-linux-gnu"
make /srv/launcher-arm64 arm64 http://ports.ubuntu.com/ubuntu-ports "$libs binutils"
END
    exit
fi

ssh -o ConnectTimeout=10 "$vm" 'test -d /srv/launcher-arm64/usr/include/gtk-4.0 -a -d /srv/launcher-x64/usr/include/gtk-4.0' || { echo "linux.sh: $vm doesn't answer, or isn't set up (./linux.sh setup)" >&2; exit 1; }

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
cd wc3-launcher
mkdir -p target
rm -f target/*.deb target/*.AppImage

# What's in a folder while it works: ~/release at /release, and in the
# x86-64 one Rust's (~/.cargo, ~/.rustup) and the ARM folder at their own.
x=/srv/launcher-x64 arm=/srv/launcher-arm64
leave() { for m in $arm/release $arm/proc $arm/dev $x$arm $x$HOME/.cargo $x$HOME/.rustup $x/release $x/proc $x/dev; do sudo umount $m 2>/dev/null || true; done; }
trap leave EXIT
enter() {
    sudo mkdir -p $1/release
    sudo mount --bind "$HOME/release" $1/release
    sudo mount -t proc proc $1/proc
    sudo mount --bind /dev $1/dev
}
enter $x
for d in "$HOME/.cargo" "$HOME/.rustup" $arm; do sudo mkdir -p $x$d; sudo mount --bind "$d" $x$d; done
t=aarch64-unknown-linux-gnu
sudo chroot --userspec="$(id -u):$(id -g)" $x env HOME="$HOME" PATH="$HOME/.cargo/bin:/usr/sbin:/usr/bin:/sbin:/bin" CARGO_TARGET_DIR=/release/target-22.04 CARGO_BUILD_JOBS=2 sh -c "
set -eu
cd /release/wc3-launcher
./deb.sh
./appimage.sh
PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_SYSROOT_DIR=$arm \
PKG_CONFIG_LIBDIR=$arm/usr/lib/aarch64-linux-gnu/pkgconfig:$arm/usr/share/pkgconfig \
CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc CXX_aarch64_unknown_linux_gnu=aarch64-linux-gnu-g++ \
CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS=-Clink-arg=--sysroot=$arm \
    cargo build --release --features native --target $t"
for b in target-22.04/release target-22.04/$t/release; do
    needs=$(grep -ao 'GLIBC_2\.[0-9]*' "$HOME/release/$b/wc3-launcher" | sort -uV | tail -1)
    echo "$b: $needs"
    [ "$(printf '%s\n' "$needs" GLIBC_2.35 | sort -V | tail -1)" = GLIBC_2.35 ] || { echo "linux.sh: asks for more than Ubuntu 22.04's glibc" >&2; exit 1; }
done
enter $arm
sudo chroot $arm sh -c "cd /release/wc3-launcher && export BUILT=/release/target-22.04/$t && ./deb.sh && ./appimage.sh"
sudo chown "$(id -u):$(id -g)" target/*
END
mkdir -p target
scp -q "$vm:release/wc3-launcher/target/wc3-launcher[_-]$version[_-]*" target/
ls -l target/wc3-launcher[_-]"$version"[_-]*
