// Ported from jadx-core/src/main/java/jadx/core/export/gen/IExportGradleGenerator.java

use crate::api::jadx_decompiler::JadxDecompiler;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::export::out_dirs::OutDirs;

/// Java `public interface IExportGradleGenerator`: open implementors (`AndroidGradleGenerator`,
/// `SimpleJavaGradleGenerator`) -> Rust trait. Value scope, identity equality. PORTING.md rule 9
/// makes the holder `Shared<dyn IExportGradleGenerator>` (TYPES.tsv has an empty Rust column for
/// this interface). NOTE: OWNERSHIP.tsv:1165 records `ExportGradle.generator` as owned
/// (`Option<IExportGradleGenerator>`). That row conflicts with rule 9; the `export_gradle.rs`
/// port must pick one and the choice must be recorded there. The generator is never aliased in
/// Java (only ExportGradle touches it), so either representation is observationally equal.
pub trait IExportGradleGenerator {
	/// Java `void init()`. Implementors only set their `outDirs` (plus `appDir`/`baseDir` and
	/// similar fields). They never create directories. The directories are created by
	/// `ExportGradle::init`, which calls `OutDirs::make_dirs` after `get_out_dirs`. Takes
	/// `&mut self` because it assigns fields. `root` is passed explicitly: Java implementors hold
	/// the RootNode as a field, but OWNERSHIP.tsv makes it a `/*&RootNode param*/`.
	/// The root arrives as the decompiler that owns it (`decompiler.get_root()`), borrowed from the
	/// caller's guard (rule 13e): `AndroidGradleGenerator` loads resource content here
	/// (`ResourceFile.loadContent()`), which needs the decompiler and must not lock it again.
	fn init(&mut self, decompiler: &mut JadxDecompiler);

	/// Java `OutDirs getOutDirs()`. Returns the implementor's internal `outDirs` object, so the
	/// caller gets a live borrow. Java can return null before `init()`. Implementors store
	/// `outDirs` as `Option<OutDirs>` and panic here (`expect` with the Java NullPointerException
	/// message) if it is still unset. `ExportGradle` always calls `init()` first, so this never
	/// panics on that path.
	fn get_out_dirs(&self) -> &OutDirs;

	/// Java `void generateFiles()`. Writes the export files to the output directories.
	fn generate_files(&mut self, root: &RootNode);
}
