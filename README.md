# jadx-rs

A faithful Rust port of [jadx](https://github.com/skylot/jadx), the DEX-to-Java decompiler, pinned
at skylot/jadx `6b3116f0c42c2d34feee7babd26af93e6ed128bf` (local Java source: `~/Code/jadx`).
The goal is the same jadx in Rust: for the same input and options, jadx-rs output should match Java
jadx's output. The port was done file by file following [`PORTING.md`](PORTING.md) (shared core,
ownership/type/overload tables), with adversarial review workflows checking each ported file against
its Java source.

## Status

- **Java JUnit suite** (`:jadx-core:test`, run through the test bridge): 1011 pass / 7 fail, the same
  as Java jadx itself. That count includes 211 Rust ports of Java unit tests and 51 tests on
  Java-class input.
- **Workspace `cargo test`**: 528 pass.
- **Real-APK corpus**: 10 F-Droid APKs (~46k output files, see `tools/apk-diff/CORPUS.md`). About 20
  files still differ after normalization, all documented in [`DIVERGENCES.md`](DIVERGENCES.md). Error
  counts match Java.
- **Speed**: single-threaded jadx-rs is now at or below Java jadx `-j 1` on most APKs (e.g.
  antennapod 14.8 s vs 16.7 s, vlc 55 s vs 60 s, newpipe 24 s vs 22 s). Further layout work is in
  progress.
- **`-j`**: decompilation always runs serially, so output is byte-identical for every `-j`. With
  `-j` > 1 the only extra thread is an async output-file writer (PORTING.md resolved question 20).

## Crates

| Crate | Ports |
|---|---|
| `jadx-java` | JDK stand-ins shared by every crate (`java::lang`, `java::util`, `java::io`, zip, XML DOM, Gson, ...) |
| `jadx-core` | jadx-core: decompiler passes, IR, codegen, resources/xmlgen, `JadxDecompiler` API |
| `jadx-input-api` | jadx-input-api: plugin and input data interfaces |
| `jadx-zip` | jadx-commons/jadx-zip: zip reader with jadx's security checks |
| `jadx-app-commons` | jadx-commons/jadx-app-commons: config/cache directories |
| `jadx-cli` | jadx-cli: the `jadx-rs` binary |
| `jadx-dex-input` | DEX/APK input plugin |
| `jadx-java-input` | `.class`/`.jar` input plugin |
| `jadx-xapk-input`, `jadx-apkm-input`, `jadx-apks-input` | XAPK, APKM and APKS split-bundle input plugins |
| `jadx-aab-input` | Android App Bundle input (aapt2/bundletool protobuf subset) |
| `jadx-kotlin-metadata` | Kotlin metadata plugin (renames from `@kotlin.Metadata`, with a metadata decoder) |
| `jadx-kotlin-source-debug-extension` | Kotlin SMAP (`SourceDebugExtension`) plugin |
| `jadx-rename-mappings` | rename-mappings plugin (mapping-io 0.8.0 subset: 14 formats, read and write) |

## Build and run

```
cargo build --release -p jadx-cli
./target/release/jadx-rs -d out app.apk
```

The CLI mirrors Java `jadx-cli`'s options (`./target/release/jadx-rs --help`). Big APKs need a lot
of memory: several GB, e.g. vlc takes about 6.6 GB.

## Testing

```
cargo test                                   # workspace unit and module tests
```

**Test bridge** (`tools/test-bridge/`, see its README): runs Java jadx's own `:jadx-core:test`
suite at the pinned commit with jadx-rs output swapped in for the Java decompiler's code. Needs a
built `jadx-rs` (debug by default, override with `JADX_RS_BIN`), the Java clone and offline Gradle
caches.

```
cargo build -p jadx-cli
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

## Not ported

- `jadx plugins` CLI command (installing and managing external plugins; jadx-plugins-tools). The
  command is parsed but its actions are `todo!`, and installed plugins are never loaded.
- jadx-smali-input (`.smali` input) and jadx-raung-input plugins.
- jadx-java-convert plugin (d8/dx `.class` to DEX conversion): `.class`/`.jar` always load through
  jadx-java-input.
- baksmali: smali disassembly (`ClassNode.getDisassembledCode`) uses a local baksmali-style printer,
  so its text differs from baksmali.
- jadx-gui.

## Divergences

[`DIVERGENCES.md`](DIVERGENCES.md) lists every known intentional difference from Java jadx, with the
Java site and the Rust behavior. Most are JVM runtime artifacts that are not emulated: stack traces,
identity hashes (and the hash-order effects they cause), thread scheduling, and `StackOverflowError`
depth.
