# Sourced: $built is where cargo builds the launcher (Work/.cargo/config.toml
# shares one folder among the projects there; elsewhere it's ./target).
# With a target set (CARGO_BUILD_TARGET), its folder there.
# Packages and tools stay in ./target.
# $BUILT: it's built already, there (linux.sh's ARM64: packed where there's
# no cargo).
if [ -n "${BUILT:-}" ]; then
    built=$BUILT
else
    built=$(cd "$(dirname "$0")" && cd "$(git rev-parse --show-toplevel)" && cargo metadata --no-deps --format-version 1 < /dev/null | python3 -I -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')
    built=$built${CARGO_BUILD_TARGET:+/$CARGO_BUILD_TARGET}
fi
# The launcher built, unless it is already.
build() {
    [ -n "${BUILT:-}" ] || cargo build --release --features native
}
