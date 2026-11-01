# Test inputs from jadx's own test suite

jadx's integration tests compile Java/smali sources with Java tooling (javac/ecj, d8/dx, smali)
and then decompile. We run that suite once on Java jadx with `dump-inputs.patch` applied, which
saves, per test case, every DEX jadx loaded plus `meta.txt` (test class/method/annotations, input
files, every `JadxArgs` field, test profile fields). **Inputs only — never decompiled output.**

- `tests/inputs/<test class>/<method>[-N]/` — `classesNNN.dex` + `meta.txt`. `-N` = profile runs.
  `java_input=true` cases use the Java-class input plugin (out of scope v1; no DEX).
- `tests/java-baseline.tsv` — pass/fail of each test on Java jadx in the same run.

The assertions stay in jadx's Java tests. Phase 5 runs those tests unchanged with the Rust
decompiler's output swapped in (as Bun used its existing TS suite as the spec).

Regenerate: `tools/test-inputs/regenerate.sh`.
