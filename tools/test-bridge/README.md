# Test bridge: jadx's Java tests on jadx-rs output

Runs Java jadx's own suite (`./gradlew :jadx-core:test`, pinned 6b3116f) with jadx-rs output
swapped in for the Java decompiler's code, and scores it against `tests/java-baseline.tsv`.

```
cargo build --offline -p jadx-cli          # CARGO_BUILD_JOBS=2 TMPDIR=$PWD/target/tmp
tools/test-bridge/run.sh                    # full suite
tools/test-bridge/run.sh --tests 'jadx.tests.integration.loops.*'   # subset (any gradle args)
```

Outputs: `tests/rust-results.tsv` (same columns as the baseline; status `pass|fail|skip|n/a`),
`target/tmp/jadx-bridge-report/{details,compare}.tsv` (n/a reason, failure message, comparison
category per test), `target/tmp/jadx-bridge-gradle.log`. Per-test stdout (Java log, jadx-rs
command line + output, the code used) is in the JUnit XML under
`target/tmp/jadx-bridge/jadx-core/build/test-results/test/`.

## How it works

`run.sh` extracts the pinned tree with `git -C ~/Code/jadx archive` (read-only: the Java clone's
working tree and refs are never touched) into `target/tmp/jadx-bridge` (rsync, keeping `build/` so
Gradle stays incremental), applies `bridge.patch`, runs Gradle `--offline` with `JADX_RS_BIN` set,
then `score.py`.

`bridge.patch` (all inert unless env `JADX_RS_BIN` is set):

- `DexFileLoader` (jadx-dex-input): saves every DEX it loads into the dir named by system property
  `jadx.rs.bridge.dexdir` (same hook as `tools/test-inputs/dump-inputs.patch`). So jadx-rs gets
  exactly the DEX Java jadx decompiles, whether it came from javac+dx/d8, smali or raung.
- `IntegrationTest.loadFiles()`: opens a `JadxRsBridge.Session`, sets the property around
  `d.load()`, and installs `BridgeCodeCache` as `args.codeCache`.
- `BridgeCodeCache.add()`: the first time Java jadx caches a class's code, the session runs
  `jadx-rs --test-args <args.txt> --log-level error -d <out> <dex...>` once (timeout 60 s), and
  the cache stores the jadx-rs `.java` for that class (`getAliasFullPath() + ".java"`) instead of
  Java's code. Every consumer goes through the cache (`ClassNode.getCode()`, JadxAssertions,
  `TestCompiler.compileNodes`), so code assertions, recompilation and the `check()` auto-run all
  see jadx-rs output. A missing output file becomes a `// JADX-RS BRIDGE:` stub with the jadx-rs
  log, which fails the test.
- `args.txt` is every `JadxArgs` field as `arg.<field>=<value>` (the meta.txt format, with `\n`/`\t`
  escapes). jadx-rs applies it via the hidden `--test-args` option
  (`crates/jadx-cli/src/cli/test_args.rs`, wired in `main.rs` through the existing
  `execute(args, argsMod)` hook), covering fields with no CLI flag: `runDebugChecks`,
  `disabledPasses`, `inlineMethods`, `codeNewLineStr`, ... `java-convert.*` plugin options are
  dropped (only matter for Java's class->DEX step).
- `runChecks()` uses `JadxRsBridge.checkCode()`: Java's `checkCode` looks at Java IR attributes
  (`INCONSISTENT_CODE`, `JADX_ERROR`, WARN comments), which describe Java's decompilation; the
  bridge checks the jadx-rs text instead (`inconsistent`, `JADX ERROR`, `Code decompiled
  incorrectly`, and `JADX WARN` unless `allowWarnInCode()`). Java's WARN check only covers the
  class and its methods (not inner classes or fields), and text can't show where a comment sits, so
  a WARN line that Java's own code for the class also contains is tolerated. Only WARN lines that
  jadx-rs alone emits fail. Classes whose code wasn't substituted (n/a cases) keep Java's
  `checkCode`.
- `JadxMethodNodeAssertions.code()` / `JadxClassNodeAssertions.disasmCode()` mark the test n/a:
  method code is cut out of the class text by Java def positions, and disasm is Java smali.
- An `@AfterEach` writes one line per test to `$JADX_RS_BRIDGE_LOG/bridge-<pid>.tsv`:
  `class, display name, bridged|na, reasons`.

## n/a classification

A test is `n/a` when its result doesn't reflect jadx-rs output:

| reason | meaning |
|---|---|
| `not-integration` | never went through `IntegrationTest` (unit tests of Java internals, export tests) |
| `java-input` | Java-class input plugin (e.g. `java-8`/`java-11` profiles); jadx-rs is DEX-only |
| `no-dex` / `no-code` | nothing captured / no class code was ever produced through the cache |
| `res-map` | mock resource table (`setResMap`) — Java-side object, not passable to jadx-rs |
| `code-data` | user renames/comments (`JadxCodeData`) — no jadx-rs input for it yet |
| `keep-parent` | `keepParentClassOnInput()`: Java converts an inner class to top-level in its IR |
| `json-output` | `outputFormat=JSON` |
| `reload` | Java regenerated a class after the first run (`reloadCode`, renames) |
| `code-metadata` | the test read `ICodeInfo` metadata (annotations, line mapping) — jadx-rs gives text only |
| `code-positions` | (score.py, static) the test source uses `getDefPosition`/`getCodeMetadata`/`getUsePlacesFor`/... — positions point into Java's text, and some of these fail before the runtime hook sees them |
| `method-code` | `assertThat(mth).code()` |
| `disasm` | the test asserts on Java's smali disassembly |
| `ir-only` | compilation disabled and the test never read code text after the standard checks, i.e. it only inspects Java IR |

Notes (not n/a by themselves): `rs-exit-N`, `rs-timeout`, `rs-panic`, `rs-missing-output`.

Tests that mix code assertions with Java IR inspection (`getMethod(cls, ..)` etc.) are scored as
bridged: the code part is jadx-rs, the IR part is Java's (which passes in the baseline).

Sanity check: with `JADX_RS_BIN=/bin/true` (no output), every bridged test fails with a
`[jadx-rs bridge]` assertion. The exceptions are `@NotYetImplemented` tests, which "pass" when
they fail, as they do in Java.

Full run: about 2m45s wall time (4 Gradle workers, debug jadx-rs, warm Gradle build cache).

## Requirements

JDK 25, `~/.gradle` caches populated (one online `./gradlew :jadx-core:test` in any jadx 6b3116f
checkout does it; `tools/test-inputs/regenerate.sh` already did), `git`, `rsync`, `patch`,
`python3`. Regenerating the patch: edit the files in `target/tmp/jadx-bridge`, then diff them
against a `git archive` extract (see the file list at the top of each hunk in `bridge.patch`).
