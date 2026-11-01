Read PORTING.md (v2) first. Java reference source: /home/cbass/Code/jadx (pinned commit in README).
Port the file you were given, faithfully, using only the shared core (crate::java, crate::ir) and
the tables (OWNERSHIP.tsv, TYPES.tsv, OVERLOADS.tsv). Write only your file. Don't review your own work.
Cargo only in phases 4-5: CARGO_BUILD_JOBS=2 TMPDIR=$PWD/target/tmp.
