#!/usr/bin/env bash
# Run from the workspace root. Times are descriptive, never emulation data.
set -euo pipefail
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for provider in 0.14.8 0.14.9 candidate; do
  dir="$tmp/$provider"
  mkdir -p "$dir/src"
  cp scripts/binary16.rs "$dir/src/main.rs"
  spec="version = \"=$provider\""
  if [[ "$provider" == candidate ]]; then
    spec="path = \"$PWD/crates/eunomia\""
  fi
  cat > "$dir/Cargo.toml" <<TOML
[workspace]
[package]
name = "binary16-check"
version = "0.0.0"
edition = "2021"
publish = false
[dependencies]
eunomia = { $spec, default-features = false, features = ["std"] }
[lints.rust]
unexpected_cfgs = { level = "warn", check-cfg = ['cfg(emulated)'] }
TOML
  cargo build --release --manifest-path "$dir/Cargo.toml" --target-dir "$dir/target"
done
echo 'trial,provider,operation,lanes,allocations,ns_per_slice'
order=(0.14.8 0.14.9 candidate)
for trial in {1..21}; do
  for provider in "${order[@]}"; do
    "$tmp/$provider/target/release/binary16-check" | sed "s/^/$trial,$provider,/"
  done
  order=("${order[1]}" "${order[2]}" "${order[0]}")
done
