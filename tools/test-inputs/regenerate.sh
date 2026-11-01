#!/usr/bin/env bash
# Regenerate tests/inputs and tests/java-baseline.tsv from Java jadx's own test suite.
# Needs: ~/Code/jadx (skylot/jadx clone), JDK 25, network for Gradle on first run.
set -euo pipefail
JADX=${JADX:-$HOME/Code/jadx}
HARNESS=${HARNESS:-$HOME/Code/jadx-harness}
REPO=$(cd "$(dirname "$0")/../.." && pwd)
PIN=6b3116f0c42c2d34feee7babd26af93e6ed128bf
[ -d "$HARNESS" ] || git -C "$JADX" worktree add --detach "$HARNESS" "$PIN"
cd "$HARNESS"
git checkout -q --detach "$PIN" && git checkout -q -- . && git clean -qfd -- jadx-core/src/test
git apply "$REPO/tools/test-inputs/dump-inputs.patch"
rm -rf "$REPO/tests/inputs" && mkdir -p "$REPO/tests/inputs"
JADX_TEST_INPUT_DUMP="$REPO/tests/inputs" ./gradlew --no-daemon --max-workers=4 :jadx-core:test --continue || true
python3 "$REPO/tools/test-inputs/baseline.py" "$HARNESS/jadx-core/build/test-results/test" > "$REPO/tests/java-baseline.tsv"
