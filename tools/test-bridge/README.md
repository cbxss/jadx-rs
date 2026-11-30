# Test bridge: jadx's Java tests on jadx-rs output

Runs Java jadx's own suite (`./gradlew :jadx-core:test`, pinned 6b3116f) with jadx-rs output
swapped in for the Java decompiler's code, and scores it against `tests/java-baseline.tsv`.

```
cargo build --offline -p jadx-cli          # CARGO_BUILD_JOBS=2 TMPDIR=$PWD/target/tmp
tools/test-bridge/run.sh                    # full suite
tools/test-bridge/run.sh --tests 'jadx.tests.integration.loops.*'   # subset (any gradle args)
BRIDGE_TMP=target/tmp/b2 RESULTS=target/tmp/b2/results.tsv tools/test-bridge/run.sh ...  # concurrent run
```

Outputs: `tests/rust-results.tsv` (same columns as the baseline; status `pass|fail|skip|ignored|n/a`),
`target/tmp/jadx-bridge-report/{details,compare}.tsv` (n/a reason, failure message, comparison
category per test), `target/tmp/jadx-bridge-report/rust-unit.log` (cargo output of the Rust unit
test ports, below), `target/tmp/jadx-bridge-gradle.log`. Per-test stdout (Java log, jadx-rs
command line + output, the code used) is in the JUnit XML under
`target/tmp/jadx-bridge/jadx-core/build/test-results/test/`.

## How it works

`run.sh` extracts the pinned tree with `git -C "$JADX" archive` (`JADX` is a skylot/jadx clone, default `~/Code/jadx`; read-only: the clone's
working tree and refs are never touched) into `target/tmp/jadx-bridge` (rsync, keeping `build/` so
Gradle stays incremental), applies `bridge.patch`, runs Gradle `--offline` with `JADX_RS_BIN` set,
then `score.py`.

`bridge.patch` (all inert unless env `JADX_RS_BIN` is set):

- `DexFileLoader` (jadx-dex-input): saves every DEX it loads into the dir named by system property
  `jadx.rs.bridge.dexdir` (same hook as `tools/test-inputs/dump-inputs.patch`). So jadx-rs gets
  exactly the DEX Java jadx decompiles, whether it came from javac+dx/d8, smali or raung.
- `JavaClassReader` (jadx-java-input): the same for Java-class input (`useJavaInput()`, the
  `java*`/`ecj-j8` profiles, raung tests): every class file Java jadx loads (plain `.class`, jar
  entry, raung output) is saved as `<dexdir>/java/NNNNN/<Name>.class`, and jadx-rs gets those files
  (after the DEX files, in load order) and loads them with its own java-input plugin.
- `IntegrationTest.loadFiles()`: opens a `JadxRsBridge.Session`, sets the property around
  `d.load()`, and installs `BridgeCodeCache` as `args.codeCache`.
- `BridgeCodeCache.add()`: the first time Java jadx caches a class's code, the session runs
  `jadx-rs --test-args <args.txt> --log-level error -d <out> <dex/class files...>` once (timeout 60 s), and
  the cache stores the jadx-rs `.java` for that class (`getAliasFullPath() + ".java"`, `.json` for
  `outputFormat=JSON`, minus the line separator `SaveCode` appends) instead of Java's code. Every
  consumer goes through the cache (`ClassNode.getCode()`, JadxAssertions,
  `TestCompiler.compileNodes`), so code assertions, recompilation and the `check()` auto-run all
  see jadx-rs output. A missing output file becomes a `// JADX-RS BRIDGE:` stub with the jadx-rs
  log, which fails the test.
- `args.txt` is every `JadxArgs` field as `arg.<field>=<value>` (the meta.txt format, with `\n`/`\t`
  escapes), plus `bridge.*` / `step=` lines (below). jadx-rs reads it via the hidden `--test-args`
  option (`crates/jadx-cli/src/cli/test_args.rs`, called from `main.rs`), which replaces
  `JadxCLI.execute` for the run: same CLI arg processing and save, but set up like Java's
  `IntegrationTest` (the `JadxArgs` default `AnnotatedCodeWriter`, an in-memory code cache), with
  all `JadxArgs` fields applied, including those without a CLI flag (`runDebugChecks`,
  `disabledPasses`, `inlineMethods`, `codeNewLineStr`, ...). `java-convert.*` plugin options are
  dropped (only matter for Java's class->DEX step).
- Code data (`args.codeData`: user renames and comments) goes as `bridge.cd.comment=` /
  `bridge.cd.rename=` lines and becomes a `JadxCodeData` in jadx-rs's `JadxArgs`.
- Mock resource table (`setResMap`): `bridge.res=<id>\t<type.name>` lines; jadx-rs repeats
  `IntegrationTest.insertResources` (mock `test-res-table` input file, custom resources loader, res
  table parser provider returning the storage).
- Code metadata: jadx-rs dumps each generated class's `ICodeInfo` metadata (`bridge.meta=<dir>`:
  annotations with positions, line mapping, nodes as raw class name + short id) and the bridge
  rebuilds it on Java IR nodes (`JadxRsBridge.readMeta`): `NodeDeclareRef`s set the def positions
  of the declared Java nodes, as Java's `processDefinitionAnnotations` does for its own code. So
  `getCodeMetadata()`, `getDefPosition()`, `getUsePlacesFor()`, `checkCodeAnnotationFor()`,
  line mapping, and `assertThat(mth).code()` (cut out by def position + `NodeEnd`) all check
  jadx-rs.
- Regeneration: when Java generates a class again (`reloadCode`), the bridge replays what changed
  since the last generation as `step=` actions in a new jadx-rs run (all steps so far, after the
  save): `codeData` (new code data + `reloadCodeData()`), or alias changes made directly on Java IR
  (`aliasCls/aliasMth/aliasFld`), then `reload <cls> <n>` (`ClassNode.reloadCode()`), whose code
  and metadata go to `<out>/steps/<n>.{java,meta}`. `reloadCode(this)` assertions use the cache
  (Java's `reloadCode()` returns Java's code). If other `JadxArgs` changed in between, the test
  is n/a (`reload-args`).
- `keepParentClassOnInput()`: Java decompiles just the top parent, then makes the test class
  top-level (`notInner()`) and decompiles it; jadx-rs runs the same as steps (`bridge.nosave`,
  `decompile`, `notInner`, `decompile`, with `DONT_UNLOAD_CLASS` as in `decompileAndCheck`).
- `disasmCode()`: jadx-rs smali (`bridge.smali=<dir>`, `ClassNode.getDisassembledCode`, one extra
  run).
- `runChecks()` uses `JadxRsBridge.checkCode()`: Java's `checkCode` looks at Java IR attributes
  (`INCONSISTENT_CODE`, `JADX_ERROR`, WARN comments), which describe Java's decompilation; the
  bridge checks the jadx-rs text instead (`inconsistent`, `JADX ERROR`, `Code decompiled
  incorrectly`, and `JADX WARN` unless `allowWarnInCode()`). Java's WARN check only covers the
  class and its methods (not inner classes or fields), and text can't show where a comment sits, so
  a WARN line that Java's own code for the class also contains is tolerated. Only WARN lines that
  jadx-rs alone emits fail. Classes whose code wasn't substituted (n/a cases) keep Java's
  `checkCode`.
- An `@AfterEach` writes one line per test to `$JADX_RS_BRIDGE_LOG/bridge-<pid>.tsv`:
  `class, display name, bridged|na, reasons`.

## n/a classification

A test is `n/a` when its result doesn't reflect jadx-rs output:

| reason | meaning |
|---|---|
| `not-integration` | never went through `IntegrationTest` (unit tests of Java internals, export tests) |
| `no-input` / `no-code` | nothing captured (no DEX, no class file) / no class code was ever produced through the cache |
| `reload-args` | `JadxArgs` (other than code data) changed between two generations of a class: not replayed |
| `code-metadata` | the test read `ICodeInfo` metadata of jadx-rs code that has no metadata file |
| `ir-only` | compilation disabled, the test never read code text, and no standard check ran on jadx-rs code, i.e. it only inspects Java IR; also (score.py `JAVA_IR_ONLY`) bridged tests whose only assertions are on Java IR state (`TestUsageApacheHttpClient`) |

## Rust ports of Java unit tests

Unit tests of Java internals (`not-integration`, `ir-only`) can't be bridged, so they are ported
as Rust tests: `crates/jadx-core/tests/java_unit/` (test target `java_unit`, one module per JUnit
class). `tests/java-unit-map.tsv` maps each Java test (class + display name as in
`rust-results.tsv` column 2; parameterized / repeated tests have one row per invocation, all
pointing at the same Rust test) to `rust_crate`, `rust_test_target`, `rust_test_name` (libtest
name, `module::fn`).

After the Gradle run, `score.py` runs `cargo test --offline --no-fail-fast -p <crate> --test
<target>` for every target with a mapped test in the run (cargo env such as `CARGO_BUILD_JOBS` /
`TMPDIR` is inherited), parses the libtest `test <name> ... ok|FAILED|ignored[, reason]` lines,
and a Java test that would be `n/a` and has a mapping gets the Rust result instead: `pass`,
`fail` (also when the Rust test didn't run: `rust-unit-missing`) or `ignored` (details.tsv:
`rust-unit-ignored: <reason>` from `#[ignore = "..."]`). details.tsv shows them with bridge kind
`rust-unit` and `rust-unit:<crate>/<target>/<name>`; the summary prints their counts and every
non-passing one. A Java test without a mapping stays `n/a`. `RUST_UNIT=0` skips this step (mapped
tests stay `n/a`), `JAVA_UNIT_MAP=<path>` uses another map.

Notes (not n/a by themselves): `java-in` (Java-class input, scored like DEX tests; score.py prints
their counts), `rs-exit-N`, `rs-timeout`, `rs-panic`, `rs-missing-output`,
`rs-meta-unresolved` (a metadata node not found in Java IR), `rs-meta-unknown` (annotation type the
dump doesn't know).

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
