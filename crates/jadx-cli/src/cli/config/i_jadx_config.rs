// Ported from jadx-cli/src/main/java/jadx/cli/config/IJadxConfig.java

/// Java `interface IJadxConfig`: "Marker interface for jadx config objects".
///
/// Declares no members. Implementors are open: `JadxCLIArgs`, its subclasses `JadxGUIArgs` and
/// `JadxSettingsData` (jadx-gui; they inherit the interface through `extends`), and
/// `GuiConfigLocale.LocaleConfig` (jadx-gui). Rust has no inherited impls, so each concrete struct
/// needs its own `impl IJadxConfig for X {}`.
///
/// Resolved as a trait, not `Shared<dyn IJadxConfig>`, even though TYPES.tsv gives it `identity`
/// equality with an empty rust column (the PORTING.md Resolved question 9 pattern). Java never
/// compares or stores IJadxConfig values; its only uses are `implements` and the generic bound
/// `JadxConfigAdapter<T extends IJadxConfig>`, which becomes a `T: IJadxConfig` bound here.
pub trait IJadxConfig {}
