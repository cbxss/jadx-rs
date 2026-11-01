#!/usr/bin/env bash
# Run Java jadx's own test suite (:jadx-core:test) with jadx-rs output swapped in for the Java
# decompiler's code, and score it against tests/java-baseline.tsv. See README.md.
#
#   tools/test-bridge/run.sh                       # full suite
#   tools/test-bridge/run.sh --tests 'jadx.tests.integration.conditions.*'   # subset (gradle args)
#
# Env: JADX (Java jadx clone, default ~/Code/jadx; only read via `git archive`),
#      JADX_RS_BIN (default target/debug/jadx-rs), WORKERS (gradle --max-workers, default 4),
#      JADX_RS_TIMEOUT (per jadx-rs run, seconds, default 60),
#      BRIDGE_TMP (work/report dir, default target/tmp; use a separate one for concurrent runs),
#      RESULTS (results TSV, default tests/rust-results.tsv).
set -euo pipefail
REPO=$(cd "$(dirname "$0")/../.." && pwd)
JADX=${JADX:-$HOME/Code/jadx}
PIN=6b3116f0c42c2d34feee7babd26af93e6ed128bf
TMP=${BRIDGE_TMP:-$REPO/target/tmp}
mkdir -p "$TMP"
TMP=$(cd "$TMP" && pwd)
WORK=$TMP/jadx-bridge
SRC=$TMP/jadx-bridge-src
LOG=$TMP/jadx-bridge-log
REPORT=$TMP/jadx-bridge-report
export JADX_RS_BIN=${JADX_RS_BIN:-$REPO/target/debug/jadx-rs}
export JADX_RS_BRIDGE_LOG=$LOG
[ -x "$JADX_RS_BIN" ] || { echo "jadx-rs binary not found: $JADX_RS_BIN (cargo build -p jadx-cli)" >&2; exit 1; }

# 1. pristine pinned tree, read-only from the Java clone (its working tree is never touched);
#    build/ and .gradle/ in $WORK are kept so Gradle stays incremental between runs.
rm -rf "$SRC" && mkdir -p "$SRC" "$WORK"
git -C "$JADX" archive --format=tar "$PIN" | tar -x -C "$SRC"
rsync -a --delete --exclude build/ --exclude .gradle/ --exclude .kotlin/ "$SRC/" "$WORK/"
rm -rf "$SRC"

# 2. bridge patch
patch -s -p1 -d "$WORK" < "$REPO/tools/test-bridge/bridge.patch"

# 3. tests (offline; deps come from ~/.gradle caches)
rm -rf "$LOG" "$WORK/jadx-core/build/test-results/test"
start=$(date +%s)
(cd "$WORK" && ./gradlew --offline --no-daemon --max-workers="${WORKERS:-4}" \
	:jadx-core:cleanTest :jadx-core:test --continue "$@" > "$TMP/jadx-bridge-gradle.log" 2>&1) || true
echo "gradle: $(( $(date +%s) - start ))s, log: $TMP/jadx-bridge-gradle.log"
grep -E "tests completed|BUILD (SUCCESSFUL|FAILED)" "$TMP/jadx-bridge-gradle.log" || true

# 4-5. results TSV + comparison
python3 "$REPO/tools/test-bridge/score.py" "$WORK/jadx-core/build/test-results/test" "$LOG" \
	"$REPO/tests/java-baseline.tsv" "${RESULTS:-$REPO/tests/rust-results.tsv}" "$REPORT" \
	"$WORK/jadx-core/src/test/java" "$*"
