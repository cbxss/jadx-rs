# jadx-rs

**jadx-rs is a Rust port of [jadx](https://github.com/skylot/jadx)**, the Android DEX-to-Java
decompiler. It is not a new decompiler: it is jadx's own code, ported file by file to Rust, and for
the same input and options it produces the same Java output as jadx. It is faster than Java jadx on
a single thread and uses far less memory (see [Speed and memory](#speed-and-memory)).

jadx-rs is an unofficial port and is not affiliated with the jadx project; report jadx-rs problems
here, not upstream. All credit for the decompiler itself goes to Skylot and the jadx contributors.
It is a command-line tool only. There is no port of jadx-gui.

It tracks skylot/jadx at commit `6b3116f0c42c2d34feee7babd26af93e6ed128bf`. The port was done file
by file, with review workflows checking each ported file against its Java source. The porting notes
and tables (`PORTING.md`, `TYPES.tsv`, `OWNERSHIP.tsv`, `OVERLOADS.tsv`, `port-map.tsv`) were
removed once the port was finished; the `PORTING.md §N` references in code comments and
`DIVERGENCES.md` point to them as of commit `05ec064`.

## Status

- **Java JUnit suite** (`:jadx-core:test`, run through the test bridge): 1011 pass / 7 fail, the same
  as Java jadx itself. That count includes 211 Rust ports of Java unit tests and 51 tests on
  Java-class input.
- **Workspace `cargo test`**: 640 pass.
- **Real-APK corpus**: 10 F-Droid APKs (~46k output files, see `tools/apk-diff/CORPUS.md`). About 20
  files still differ after normalization, all documented in [`DIVERGENCES.md`](DIVERGENCES.md). Error
  counts match Java.
- **`-j`**: decompilation always runs serially, so output is byte-identical for every `-j`. With
  `-j` > 1 the only extra thread is an async output-file writer (see `DIVERGENCES.md`).

### Speed and memory

Release build, `-j 1`, one run each on a 12-thread desktop with 15 GB of RAM (November 2026). Max
RSS is the peak resident memory of the whole process.

| APK | `.java` files | wall | user | max RSS |
|---|---:|---:|---:|---:|
| vlc 3.7.2 (F-Droid) | 15,298 | 31 s | 30 s | 0.8 GB |
| Duolingo | 78,870 | 1:45 | 99 s | 2.1 GB |
| Reddit | 91,351 | 2:09 | 123 s | 2.6 GB |
| Spotify | 101,680 | 2:02 | 116 s | 2.8 GB |
| WhatsApp | 105,010 | 3:44 | 216 s | 3.1 GB |
| Airbnb | 107,302 | 3:07 | 180 s | 3.4 GB |
| DoorDash | 109,998 | 3:06 | 177 s | 4.4 GB |
| Uber Eats | 130,098 | 2:58 | 169 s | 4.0 GB |

The Play-store APKs are not part of this repository.

### Compared with Java jadx

Java jadx at the pinned commit, `-j 1 -Xmx6g`, same machine, single runs:

| APK | Java jadx | jadx-rs |
|---|---|---|
| vlc 3.7.2 | 60 s | 31 s |
| connectbot 1.11.1 | 14:50 | 19 s |
| Duolingo | 2:22, 7.1 GB | 1:45, 2.1 GB |
| Reddit | runs out of heap at ~80% | 2:09, 2.6 GB |
| Spotify | runs out of heap at ~80% | 2:02, 2.8 GB |

Java jadx's default mode decompiles in parallel, so it is faster in wall time when it has the memory
(Duolingo 1:04). jadx-rs stays serial to keep output deterministic, and uses about a third of
Java's CPU time and memory.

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

## Install

Prebuilt binaries for Linux (x86_64, arm64) and macOS (Apple Silicon, Intel) are attached to each
[GitHub release](https://github.com/cbxss/jadx-rs/releases). Or build from source with a recent
stable Rust (edition 2024):

```
cargo install --locked --git https://github.com/cbxss/jadx-rs jadx-cli   # installs `jadx-rs`
```

or from a clone:

```
cargo build --release -p jadx-cli
./target/release/jadx-rs -d out app.apk
```

`tools/pgo-build.sh` makes a profile-guided build that is about 10% faster with the same output
(see the script for the toolchain it needs).

Linux and macOS only for now: file and mmap code uses Unix APIs, so Windows does not build.

## Usage

The CLI mirrors Java `jadx-cli`'s options (`jadx-rs --help`). `jadx-rs --version` prints `dev`,
like a Java jadx development build: the version string changes jadx behavior (plugin version checks,
debug events), so release builds keep the value the output was verified with.

Exit codes are the same as Java jadx's:

| code | meaning |
|---|---|
| 0 | done, no errors |
| 1 | bad arguments, or the run failed |
| 2 | errors while loading the input; nothing was decompiled |
| 3 | finished with errors: all output was written, but some methods or classes failed to decompile (they are marked in the output with `JADX WARN`/`JADX ERROR` comments). Normal for big APKs, and Java jadx reports the same errors. |

## Testing

```
cargo test                                   # workspace unit and module tests
```

**Test bridge** (`tools/test-bridge/`, see its README): runs Java jadx's own `:jadx-core:test`
suite at the pinned commit with jadx-rs output swapped in for the Java decompiler's code. Needs a
built `jadx-rs` (debug by default, override with `JADX_RS_BIN`), a skylot/jadx clone (`JADX`,
default `~/Code/jadx`) and offline Gradle caches.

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
  command is parsed but every action exits with "not supported", and installed plugins are never loaded.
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

## License

Apache License 2.0, the same as jadx. jadx-rs is a port of jadx by Skylot and the jadx
contributors; see [`NOTICE`](NOTICE) and [`LICENSE`](LICENSE).
