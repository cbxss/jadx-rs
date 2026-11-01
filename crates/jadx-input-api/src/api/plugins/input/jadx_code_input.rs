// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/JadxCodeInput.java

use std::path::PathBuf;

use jadx_java::java::JList;
use jadx_java::shared::Shared;

use crate::api::plugins::input::i_code_loader::ICodeLoader;

/// Java `public interface JadxCodeInput`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
///
/// Handles (PORTING.md rule 9): `JadxCodeInput` is an identity-equality interface with an empty
/// Rust column in TYPES.tsv, so every handle to an implementor is `Shared<dyn JadxCodeInput>`
/// (e.g. `PluginContext.codeInputs`, `JadxPluginManager.getCodeInputs()`). The trait itself is
/// the open interface; it is never stored bare.
///
/// The return type `ICodeLoader` is also an identity-equality interface with an empty Rust
/// column, so it is `Shared<dyn ICodeLoader>` (rule 9). Java's caller null-checks the result
/// (`JadxDecompiler`); no in-repo implementor returns null, so the return type is not `Option`
/// (rule 3). The caller keeps the null branch with a `// JAVA:` marker.
///
/// Callers pass a fresh clone of the list on every call: Java passes one shared `List<Path>` to
/// every code input in a loop (`JadxDecompiler`, `PluginContext.loadCodeFiles`), and the Rust
/// by-value parameter gives each implementor its own owned copy. No implementor mutates or
/// retains the list in-repo.
///
/// Overloads: an implementor whose Java class overloads `loadFiles` (e.g. `DexInputPlugin`)
/// keeps the trait method name `load_files` in its trait impl and maps the other overloads to
/// inherent methods named from OVERLOADS.tsv.
///
/// No fields and no constants. `java.nio.file.Path` maps to `std::path::PathBuf`.
pub trait JadxCodeInput {
	/// Java `ICodeLoader loadFiles(List<Path> input)`. Not overloaded in OVERLOADS.tsv for this
	/// interface. Callers pass a fresh clone per call (see the trait doc).
	fn load_files(&self, input: JList<PathBuf>) -> Shared<dyn ICodeLoader>;
}
