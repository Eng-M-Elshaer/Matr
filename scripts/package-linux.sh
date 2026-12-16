#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --locked
dir="dist/Matr-linux-$(uname -m)"
mkdir -p "$dir/assets"
cp target/release/matr "$dir/matr"
cp assets/{matr.png,rain-mask.matr,realistic-mask.matr,rain.wav,storm-natural.wav} "$dir/assets/"
cp README.md NOTICE.txt "$dir/"
tar -C dist -czf "dist/Matr-linux-$(uname -m).tar.gz" "$(basename "$dir")"

