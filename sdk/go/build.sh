#!/bin/sh
set -e
cd "$(dirname "$0")/../.."
cargo build --release -p sdk-c
mkdir -p sdk/go/lib
cp "${CARGO_TARGET_DIR:-target}/release/libsdk_c.a" sdk/go/lib/
