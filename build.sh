#!/bin/sh
# Builds Atlas: first the small helper that other machines are looked at with, for two kinds of computer, then the program with both inside.
# Needs Rust, and once: rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
set -e; cd "$(dirname "$0")"; mkdir -p atlas/helpers
# A built program remembers the folders it was built in, which can hold your login name. This takes them out.
me=$(pwd); cargo_=${CARGO_HOME:-$HOME/.cargo}; export RUSTFLAGS="$RUSTFLAGS --remap-path-prefix=$HOME=/home --remap-path-prefix=$cargo_=/cargo --remap-path-prefix=$me=/atlas"; export CFLAGS="$CFLAGS -ffile-prefix-map=$HOME=/home -ffile-prefix-map=$cargo_=/cargo -ffile-prefix-map=$me=/atlas"
for a in x86_64 aarch64; do cargo build --profile look -p atlas-look --target $a-unknown-linux-musl; gzip -9nc target/$a-unknown-linux-musl/look/atlas-look > atlas/helpers/$a.gz; done
cargo build --release; echo "Done: target/release/atlas"
