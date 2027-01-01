#!/usr/bin/env bash
set -euo pipefail
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
bridge=apollo/crates/apollo-fft/src/application/execution/kernel/precision_bridge.rs
test "$(git hash-object "$bridge")" = 20a83e043159fadb9248f6e9222a2420ac30c928
order=(0.14.8 0.14.9 candidate)
for p in "${order[@]}"; do
  mkdir -p "$dir/$p/src"
  cp qualification/main.rs "$bridge" "$dir/$p/src/"
  cp "qualification/$p.lock" "$dir/$p/Cargo.lock"
  version=$p
  if [[ "$p" == candidate ]]; then version=0.14.10; fi
  manifest="$dir/$p/Cargo.toml"
  cat > "$manifest" <<TOML
[package]
name = "apollo-bridge-check"
version = "0.1.0"
edition = "2021"
publish = false
[dependencies]
eunomia = { version = "=$version", default-features = false, features = ["std"] }
mnemosyne = { package = "mnemosyne-memory", version = "=0.16.0", features = ["eunomia"] }
TOML
  if [[ "$p" == candidate ]]; then
    printf '\n[patch.crates-io]\neunomia = { path = "%s/crates/eunomia" }\n' "$PWD" >> "$manifest"
  fi
  cargo build --release --locked --manifest-path "$manifest" --target-dir "$dir/target"
  cargo test --release --locked --manifest-path "$manifest" --target-dir "$dir/target"
  cp "$dir/target/release/apollo-bridge-check" "$dir/$p/check"
done
echo trial,provider,complex,cold_allocations,warm_allocations,ns_per_slice
for trial in {1..21}; do
  for p in "${order[@]}"; do
    "$dir/$p/check" | sed "s/^/$trial,$p,/"
  done
  order=("${order[1]}" "${order[2]}" "${order[0]}")
done
