# Contributing

jadx-rs is a file-by-file port of skylot/jadx at commit `6b3116f0c42c2d34feee7babd26af93e6ed128bf`
(v1.5.6-15). The goal is output identical to Java jadx; intentional differences go in
[`DIVERGENCES.md`](DIVERGENCES.md).

The porting notes and tables (`PORTING.md`, `TYPES.tsv`, `OWNERSHIP.tsv`, `OVERLOADS.tsv`,
`port-map.tsv`) were removed once the port was finished; `PORTING.md §N` references in code
comments and `DIVERGENCES.md` point to them as of commit `05ec064`.

`tools/pgo-build.sh` makes a profile-guided build that is about 6 to 10% faster with the same
output (needs `rustup component add llvm-tools`). The release workflow ships this build.

## Testing

```
cargo test                                   # workspace unit and module tests
```

**Test bridge** (`tools/test-bridge/`, see its README): runs Java jadx's own `:jadx-core:test`
suite at the pinned commit with jadx-rs output swapped in for the Java decompiler's code. Needs a
built `jadx-rs` (debug by default, override with `JADX_RS_BIN`), a skylot/jadx clone (`JADX`,
default `~/Code/jadx`) and offline Gradle caches.

```
cargo build -p jadx-rs
tools/test-bridge/run.sh                                      # full suite
tools/test-bridge/run.sh --tests 'jadx.tests.integration.loops.*'   # subset (gradle args)
BRIDGE_TMP=target/tmp/b2 RESULTS=target/tmp/b2/results.tsv tools/test-bridge/run.sh   # separate work dir
```

`score.py` turns the JUnit results into `tests/rust-results.tsv` and compares them per test against
`tests/java-baseline.tsv` (Java jadx 6b3116f on JDK 25). Java unit tests of Java internals take the
result of their Rust port, listed in `tests/java-unit-map.tsv` (`RUST_UNIT=0` skips those). Reports
go to `target/tmp/jadx-bridge-report/`.

**APK diff** (`tools/apk-diff/`): Java reference trees come from the pinned Java CLI with `-j 1`
(`CORPUS.md`). `normalize.py` compares a Java tree with a jadx-rs tree after removing JVM-only
exception text on both sides (stack-frame lines, helpful-NPE messages, and WARN comments that only
differed in those):

```
tools/apk-diff/normalize.py REF_DIR RS_DIR        # list files that still differ
tools/apk-diff/normalize.py REF_DIR RS_DIR -u     # with unified diffs
tools/apk-diff/normalize.py FILE                  # print one file normalized
```

Java's own output depends on two enum identity hashes (`TryEdgeType` and `PrimitiveType`,
[`DIVERGENCES.md`](DIVERGENCES.md)), which mostly shows up as a `catch (Throwable th) { throw th; }`
wrapper that is present on one side only. To tell that apart from a port bug, build the Java
reference with `tools/apk-diff/pin-enum-hash.patch` applied: it gives both hashes the values
jadx-rs uses, and the trees should then be equal.

## Releasing

All crates share one version. Set it in the root `Cargo.toml` (`[workspace.package]` and every
`=` pin under `[workspace.dependencies]`), run `cargo check` so `Cargo.lock` follows, and commit.

```
tools/publish.sh --dry-run                  # packages and builds every crate as crates.io would get it
git tag vX.Y.Z && git push origin vX.Y.Z    # GitHub release with binaries (.github/workflows/release.yml)
tools/publish.sh                            # crates.io, dependencies first; safe to rerun
```

A version published to crates.io cannot be replaced, only yanked.
