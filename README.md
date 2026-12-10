# jadx-rs

**A Rust port of [jadx](https://github.com/skylot/jadx)**, the Android DEX-to-Java decompiler.

It is jadx's own code, ported file by file, so it gives the same Java output as jadx for the same
input and options, while running faster and using far less memory. It is a command-line tool
only; there is no jadx-gui.

jadx-rs is unofficial and not affiliated with the jadx project. Please report jadx-rs problems
here, not upstream. All credit for the decompiler goes to Skylot and the jadx contributors.

## Install

Download a prebuilt binary for Linux (x86_64, arm64) or macOS (Apple Silicon, Intel) from the
[releases page](https://github.com/cbxss/jadx-rs/releases), or build from source with a recent
stable Rust:

```
cargo install --locked jadx-rs
```

The prebuilt binaries are built with link-time optimization and are a little faster. For the
same build from source, add
`--config 'profile.release.lto="fat"' --config profile.release.codegen-units=1`.

Windows is not supported yet (WSL works).

## Usage

```
jadx-rs -d out app.apk
```

Options are the same as Java `jadx-cli`'s; see `jadx-rs --help`. Inputs: APK, DEX, AAB, XAPK,
APKM, APKS, `.class`/`.jar`.

Exit codes match jadx: `0` done, `1` bad arguments or failure, `2` the input could not be
loaded, `3` done but some methods failed to decompile (marked `JADX WARN`/`JADX ERROR` in the
output; normal for big apps, and Java jadx reports the same ones).

## Speed

Single-threaded (`-j 1`) runs on a 12-thread desktop with 15 GB of RAM; Java jadx with `-Xmx6g`.

| APK | Java jadx | jadx-rs |
|---|---|---|
| vlc 3.7.2 | 60 s | 31 s, 0.8 GB |
| connectbot 1.11.1 | 14:50 | 19 s |
| Duolingo | 2:22, 7.1 GB | 1:45, 2.1 GB |
| Reddit | out of memory | 2:09, 2.6 GB |
| Spotify | out of memory | 2:02, 2.8 GB |

Apps with 100k+ classes (WhatsApp, Airbnb, Uber Eats) finish in 3 to 4 minutes under 4.5 GB.
Java jadx's default parallel mode is faster in wall time when it has the memory; jadx-rs always
decompiles serially so its output is deterministic.

## How close is it to jadx?

- jadx's own test suite, run against jadx-rs output: the same results as Java jadx.
- 10 real F-Droid APKs (~46k output files): about 20 files differ, each one explained in
  [`DIVERGENCES.md`](https://github.com/cbxss/jadx-rs/blob/main/DIVERGENCES.md). Most are JVM
  runtime details that aren't emulated, such as stack traces and identity-hash ordering.

The port tracks jadx 1.5.6 plus later commits up to `6b3116f`.

Not ported: the `plugins` command (installing external plugins), `.smali` input, and the
d8-based `.class` converter. Smali disassembly uses its own printer, so its text differs from
baksmali's.

## License

Apache License 2.0, the same as jadx; code ported from the libraries jadx uses keeps those
libraries' licenses. See
[`NOTICE`](https://github.com/cbxss/jadx-rs/blob/main/NOTICE) and
[`LICENSE`](https://github.com/cbxss/jadx-rs/blob/main/LICENSE).
