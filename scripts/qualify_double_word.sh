#!/usr/bin/env bash
# Keep allocator instrumentation in a standalone process outside the library.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
for variant in baseline candidate; do
    dir="$tmp/$variant"
    mkdir -p "$dir/src"
    cp scripts/double_word_probe.rs "$dir/src/main.rs"
    source_spec='version = "=0.14.7"'
    if [[ $variant == candidate ]]; then
        source_spec="path = \"$PWD/crates/eunomia\""
    fi
    cat > "$dir/Cargo.toml" <<MANIFEST
[package]
name = "probe-$variant"
version = "0.0.0"
edition = "2021"
[dependencies]
eunomia = { $source_spec, default-features = false, features = ["std"] }
MANIFEST
    CARGO_TARGET_DIR="$tmp/target" cargo build --release --manifest-path "$dir/Cargo.toml"
done
for variant in baseline candidate candidate baseline baseline candidate; do
    echo "$variant"
    "$tmp/target/release/probe-$variant"
done
