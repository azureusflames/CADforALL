#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release -p cad-app -p cad-automation
mkdir -p dist
cp target/release/cadforall dist/cadforall
cp target/release/cadforall-cli dist/cadforall-cli
echo "Built dist/cadforall-cli and dist/cadforall"
