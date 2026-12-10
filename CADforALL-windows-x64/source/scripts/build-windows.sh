#!/usr/bin/env bash
# Cross-compile a portable Windows 11 executable (single .exe, static CRT).
# Requires: rustup target x86_64-pc-windows-gnu, mingw-w64-gcc.
set -euo pipefail
cd "$(dirname "$0")/.."
rustup target add x86_64-pc-windows-gnu >/dev/null 2>&1 || true
cargo build --release --target x86_64-pc-windows-gnu -p cad-app -p cad-automation
mkdir -p dist
cp target/x86_64-pc-windows-gnu/release/cadforall.exe dist/CADforALL.exe
cp target/x86_64-pc-windows-gnu/release/cadforall-cli.exe dist/cadforall-cli.exe
echo "Built dist/cadforall-cli.exe and dist/CADforALL.exe"
