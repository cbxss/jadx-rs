# jadx-rs library crates

This crate is one of the libraries behind [jadx-rs](https://github.com/cbxss/jadx-rs), an
unofficial Rust port of [jadx](https://github.com/skylot/jadx), the Android DEX-to-Java
decompiler. To decompile something, install the command-line tool:

```
cargo install --locked jadx-rs
```

The libraries are on crates.io so that the tool can be installed from there. They are
file-by-file ports of jadx's Java modules, so their APIs follow jadx's internals and can change
in any release. All of them share one version and depend on exactly that version of each other.
A crate is named `jadx-rs-<module>` and its library `jadx_<module>` (`jadx-rs-core` is used as
`jadx_core`).

If you build on them anyway, turn integer overflow checks off in debug builds, as the jadx-rs
workspace does (`overflow-checks = false` under `[profile.dev]`): Java arithmetic wraps, and
the port expects the same.

Apache License 2.0, the same as jadx; code ported from the libraries jadx uses keeps those
libraries' licenses. See `NOTICE` and `LICENSE` in this crate.
