# Sourced: $built is where cargo builds the launcher (Work/.cargo/config.toml
# shares one folder among the projects there; elsewhere it's ./target).
# With a target set (CARGO_BUILD_TARGET), its folder there.
# Packages and tools stay in ./target.
built=$(cd "$(dirname "$0")" && cd "$(git rev-parse --show-toplevel)" && cargo metadata --no-deps --format-version 1 < /dev/null | python3 -I -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')
built=$built${CARGO_BUILD_TARGET:+/$CARGO_BUILD_TARGET}
