#!/usr/bin/env bash
set -euo pipefail
repo_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$repo_root"
: "${WASM_BINDGEN:?Set WASM_BINDGEN to the task-local wasm-bindgen executable}"
: "${WASM_CONTRACT_DIR:?Set WASM_CONTRACT_DIR to the authoritative contracts directory}"
: "${CARGO_TARGET_DIR:?Set CARGO_TARGET_DIR to a task-local target directory}"
output=${1:?Usage: bash scripts/build-wasm.sh NEW_OUTPUT_DIRECTORY}
[[ "$(rustup run 1.95.0 rustc --version)" == 'rustc 1.95.0 '* ]] || { echo 'Rust 1.95.0 required' >&2; exit 1; }
[[ "$("$WASM_BINDGEN" --version)" == 'wasm-bindgen 0.2.130' ]] || { echo 'wasm-bindgen 0.2.130 required' >&2; exit 1; }
[[ ! -e "$output" ]] || { echo 'Output directory must be new' >&2; exit 1; }
[[ $(df -Pm . | awk 'NR==2 {print $4}') -ge 600 ]] || { echo 'Insufficient disk space' >&2; exit 1; }
# The receipt reads the whole lockfile through cargo metadata --offline: more
# packages than this target compiles.
rustup run 1.95.0 cargo fetch --locked
# Compiler-generated paths name the cargo home and this checkout by fixed
# names, so the bytes do not depend on where a machine keeps them (the host
# toolchain still decides them: its standard library carries its own symbol
# hashes). A fixed linear-memory ceiling bounds growth. Traps require a fresh
# instance.
cargo_home=${CARGO_HOME:-$HOME/.cargo}
flags=(--remap-path-prefix="$cargo_home=/cargo" --remap-path-prefix="$(cd -- "$cargo_home" && pwd -P)=/cargo" --remap-path-prefix="$repo_root=/source" -C link-arg=--max-memory=268435456)
unset RUSTFLAGS
export CARGO_ENCODED_RUSTFLAGS="$(IFS=$'\037'; echo "${flags[*]}")"
rustup run 1.95.0 cargo build --release --package logifos-wasm --target wasm32-unknown-unknown --locked -j 2
mkdir -p -- "$output"
output=$(cd -- "$output" && pwd)
for target in nodejs web; do
    "$WASM_BINDGEN" "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/logifos_wasm.wasm" \
        --target "$target" --out-dir "$output/$target" --out-name logifos
 done
python3 scripts/wasm-receipt.py create "$output" "$WASM_CONTRACT_DIR"
python3 scripts/wasm-receipt.py check "$output" "$WASM_CONTRACT_DIR"
