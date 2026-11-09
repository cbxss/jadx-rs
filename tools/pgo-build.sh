#!/bin/bash
# Profile-guided release build of jadx-rs (PORTING.md 30 d: about -10% user time on held-out apps,
# output byte-identical, same RSS). The default cargo profile is unchanged; this is opt-in.
# usage: tools/pgo-build.sh APK [APK...]   (training inputs; use APKs you don't benchmark on;
#        30 d trained on candycrush, vlc-3.7.2, antennapod-3.12.3)
# env:   CARGO (default: cargo on PATH), PROFDATA (default: llvm-profdata of that rustc's sysroot,
#        from `rustup component add llvm-tools`). Rule: the llvm-profdata LLVM major version must
#        equal rustc's (`rustc -vV` "LLVM version"); e.g. the Fedora rustc needs llvm-profdata-<N>.
#        The 30 d numbers (and artifacts/perf/jadx-rs-main) use the Fedora toolchain:
#        CARGO=/usr/bin/cargo PROFDATA=/usr/bin/llvm-profdata-22 (rustc 1.99.0, LLVM 22).
# Result: target/pgo-use/release/jadx-rs
set -euo pipefail
cd "$(dirname "$0")/.."
[ $# -gt 0 ] || { echo "usage: $0 APK [APK...]" >&2; exit 2; }
CARGO=${CARGO:-cargo}
RUSTC=$(dirname "$(command -v "$CARGO")")/rustc; [ -x "$RUSTC" ] || RUSTC=rustc
PROFDATA=${PROFDATA:-$(ls "$("$RUSTC" --print sysroot)"/lib/rustlib/*/bin/llvm-profdata 2>/dev/null | head -1 || true)}
[ -n "$PROFDATA" ] || { echo "no llvm-profdata: rustup component add llvm-tools, or set PROFDATA" >&2; exit 2; }
want=$("$RUSTC" -vV | sed -n 's/^LLVM version: \([0-9]*\).*/\1/p')
have=$("$PROFDATA" --version | sed -n 's/.*LLVM version \([0-9]*\).*/\1/p' | head -1)
[ "$want" = "$have" ] || { echo "llvm-profdata is LLVM $have, rustc is LLVM $want: set PROFDATA" >&2; exit 2; }
# record the toolchain with the result: A/B binaries must come from the same rustc (PORTING.md 30 a)
echo "toolchain: $(command -v "$CARGO") / $("$RUSTC" -V) / LLVM $want / $PROFDATA" >&2
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2}
export TMPDIR=${TMPDIR:-$PWD/target/tmp}; mkdir -p "$TMPDIR"
P=$PWD/target/pgo-data; rm -rf "$P"; mkdir -p "$P/raw"
# 1. instrumented build
RUSTFLAGS="-Cprofile-generate=$P/raw" "$CARGO" build --release -p jadx-cli --target-dir target/pgo-gen
# 2. training at -j 1; only jadx-rs profiles are merged (instrumented build scripts write default_*.profraw)
for apk in "$@"; do
	rc=0
	LLVM_PROFILE_FILE="$P/raw/jadx-%p-%m.profraw" target/pgo-gen/release/jadx-rs -j 1 -d "$P/out" "$apk" >/dev/null 2>&1 || rc=$?
	[ $rc -eq 0 ] || echo "note: training run on $apk exited $rc (decompile errors are fine)" >&2
	rm -rf "$P/out"
done
ls "$P"/raw/jadx-*.profraw >/dev/null || { echo "no training profiles written" >&2; exit 1; }
# 3. merge
"$PROFDATA" merge -o "$P/merged.profdata" "$P"/raw/jadx-*.profraw
# 4. optimized build
RUSTFLAGS="-Cprofile-use=$P/merged.profdata" "$CARGO" build --release -p jadx-cli --target-dir target/pgo-use
echo "built target/pgo-use/release/jadx-rs"
