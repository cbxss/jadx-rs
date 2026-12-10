#!/bin/bash
# Publishes every crate of the workspace to crates.io, dependencies first.
# usage: tools/publish.sh             publish (needs `cargo login`)
#        tools/publish.sh --dry-run   package and build every crate, upload nothing
# Safe to rerun: a crate whose current version is already on crates.io is skipped. crates.io
# limits how fast new crates can be created, so a first release can be refused with "status 429 Too
# Many Requests" part of the way through; the script then waits and tries that crate again.
# Run it from a clean checkout of the release commit.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ "${1:-}" = "--dry-run" ]; then
	exec cargo publish --workspace --locked --dry-run
fi
[ $# -eq 0 ] || { echo "usage: $0 [--dry-run]" >&2; exit 2; }

# Each crate comes after the crates it depends on.
CRATES=(
	jadx-rs-java
	jadx-rs-input-api
	jadx-rs-zip
	jadx-rs-app-commons
	jadx-rs-core
	jadx-rs-dex-input
	jadx-rs-java-input
	jadx-rs-analysis
	jadx-rs-rename-mappings
	jadx-rs-kotlin-metadata
	jadx-rs-kotlin-source-debug-extension
	jadx-rs-xapk-input
	jadx-rs-aab-input
	jadx-rs-apkm-input
	jadx-rs-apks-input
	jadx-rs
)
VERSION=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
[ -n "$VERSION" ] || { echo "no version in Cargo.toml" >&2; exit 1; }

for crate in "${CRATES[@]}"; do
	if curl -fsS -o /dev/null -A "jadx-rs publish script" "https://crates.io/api/v1/crates/$crate/$VERSION" 2>/dev/null; then
		echo "$crate $VERSION is already on crates.io"
		continue
	fi
	log=$(mktemp)
	until cargo publish --locked -p "$crate" 2>&1 | tee "$log"; do
		grep -q 'status 429' "$log" || { rm -f "$log"; exit 1; }
		echo "crates.io rate limit: trying $crate again in 10 minutes" >&2
		sleep 600
	done
	rm -f "$log"
done
echo "published jadx-rs $VERSION"
