# Porting guide

Goal: the same jadx, in Rust. A faithful, mechanical port first; idiomatic refactors later.

## Process
1. Port file by file. Each Java file maps to one Rust module at the mirrored path
   (`jadx-core/src/main/java/jadx/core/dex/visitors/Foo.java` -> `crates/jadx-core/src/core/dex/visitors/foo.rs`).
2. Keep names, control flow and order of operations. Don't redesign, don't skip
   branches, don't stub with guessed behavior. If something can't be ported yet,
   leave `todo!("<Java file>:<line>")`.
3. Each ported file gets one implementer and two reviewers who see only the diff
   plus the Java source. A fixer applies the review findings.
4. When everything is ported, make it compile, using `cargo check` errors as the work queue.
5. Correctness is measured by jadx's own test suite and by diffing output against
   Java jadx on real APKs/DEX files. Track one number: tests passing.

## Rules
- Never copy saved Java jadx output into the code, and never special-case fixtures.
- Only commit the files you changed. No `git stash`, `reset`, `checkout` or `clean`.
- If a workaround needs a paragraph of justification, the code is wrong.
