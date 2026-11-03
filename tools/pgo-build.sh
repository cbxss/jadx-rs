#!/bin/bash
# Profile-guided release build of jadx-rs (~10-12% faster than plain release; output identical).
# usage: tools/pgo-build.sh APK [APK...]   (training inputs; use APKs you don't benchmark on)
# needs: rustup component add llvm-tools. Result: target/pgo-use/release/jadx-rs
set -euo pipefail
cd "$(dirname "$0")/.."
[ $# -gt 0 ] || { echo "usage: $0 APK [APK...]" >&2; exit 2; }
P=$PWD/target/pgo-data; rm -rf "$P"; mkdir -p "$P"
PD=$(ls "$(rustc --print sysroot)"/lib/rustlib/*/bin/llvm-profdata)
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2}
RUSTFLAGS="-Cprofile-generate=$P/raw" cargo build --release -p jadx-cli --target-dir target/pgo-gen
for apk in "$@"; do target/pgo-gen/release/jadx-rs -d "$P/out" "$apk" >/dev/null 2>&1 || true; rm -rf "$P/out"; done
"$PD" merge -o "$P/merged.profdata" "$P/raw"
RUSTFLAGS="-Cprofile-use=$P/merged.profdata" cargo build --release -p jadx-cli --target-dir target/pgo-use
echo "built target/pgo-use/release/jadx-rs"
