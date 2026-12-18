#!/bin/bash
# Tests the launcher, then compiles it as a static 32-bit program.
set -euo pipefail
W=$(mktemp -d); cp -r /src-ro/. "$W/"; cd "$W"
cp "$(find /usr/share/fonts -name DejaVuSans.ttf | head -1)" font.ttf
export CARGO_TARGET_DIR=/work/target
cargo test -q
CARGO_TARGET_I586_UNKNOWN_LINUX_MUSL_LINKER=rust-lld \
CARGO_TARGET_I586_UNKNOWN_LINUX_MUSL_RUSTFLAGS="-C link-self-contained=yes" \
  cargo build -q --release --target i586-unknown-linux-musl
cp /work/target/i586-unknown-linux-musl/release/launcher /out/launcher
