#!/bin/sh
# Build the Rust code into ./pkg. Needs Rust and wasm-bindgen 0.2.132.
set -e
cd "$(dirname "$0")"
cargo build --release --target wasm32-unknown-unknown --manifest-path party-src/Cargo.toml
wasm-bindgen --target web --no-typescript --out-dir pkg --out-name party \
  "${CARGO_TARGET_DIR:-party-src/target}/wasm32-unknown-unknown/release/party.wasm"
