// Ported from jadx-core/src/main/java/jadx/core/deobf/SaveDeobfMapping.java

use std::path::PathBuf;

use crate::api::args::generated_renames_mapping_file_mode::GeneratedRenamesMappingFileMode;
use crate::core::codegen::json::json_mapping_gen;
use crate::core::deobf::deobf_presets;
use crate::core::deobf::deobf_presets::DeobfPresets;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, MethodId};
use crate::java::exceptions::{java_try, throw, JResult, EXCEPTION};
use crate::java::JStr;

// JAVA: `private static final Logger LOG = LoggerFactory.getLogger(SaveDeobfMapping.class);` -> `tracing`
// macros.

/// Java:
/// ```java
/// public class SaveDeobfMapping extends AbstractVisitor
/// ```
///
/// Value class (TYPES.tsv scope `value`, identity equality): no fields, no `PartialEq`. The
/// `AbstractVisitor` defaults (`visit(ClassNode)`, `visit(MethodNode)` no-ops) are spelled out in
/// the `IDexTreeVisitor` impl below with AbstractVisitor's exact bodies. Java has no
/// `@JadxVisitor` annotation on this class.
pub struct SaveDeobfMapping;

impl SaveDeobfMapping {
	/// Implicit default constructor.
	pub fn new() -> SaveDeobfMapping {
		SaveDeobfMapping
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}

	/// Java `private void saveMappings(RootNode root)`.
	fn save_mappings(&self, root: &RootNode) {
		let mode: GeneratedRenamesMappingFileMode = root.get_args().get_generated_renames_mapping_file_mode();
		if !mode.should_write() {
			return;
		}
		let mut mapping: DeobfPresets = deobf_presets::build(root);
		// Java `Path` is immutable; clone it out of `mapping` so the later `clear()`/`fill()` borrow
		// does not overlap it (it is still read in the catch block).
		let deobf_map_file: PathBuf = mapping.get_deobf_map_file().to_path_buf();
		// JAVA: Files.exists(deobfMapFile) -> std Path::exists (same answer: follows links, false on error)
		if mode == GeneratedRenamesMappingFileMode::READ_OR_SAVE && deobf_map_file.exists() {
			return;
		}
		// JAVA: try { ... } catch (Exception e) { LOG.error(...) }
		match java_try(|| {
			mapping.clear();
			mapping.fill(root);
			mapping.save()?;
			Ok(())
		}) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				// JAVA: deobfMapFile.toAbsolutePath() -> std::path::absolute
				let abs_path: PathBuf =
					std::path::absolute(&deobf_map_file).expect("IOError: toAbsolutePath of deobfuscation map file");
				tracing::error!(error = %e, "Failed to save deobfuscation map file '{}'", abs_path.display());
			}
			// not an Exception (an Error): unchecked, propagate
			Err(e) => throw(e),
		}
	}
}

impl Default for SaveDeobfMapping {
	fn default() -> Self {
		Self::new()
	}
}

impl crate::java::JavaObject for SaveDeobfMapping {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.deobf.SaveDeobfMapping"
	}
}

impl IDexTreeVisitor for SaveDeobfMapping {
	/// Java `@Override public String getName() { return "SaveDeobfMapping"; }`.
	fn get_name(&self) -> JStr {
		JStr::from("SaveDeobfMapping")
	}

	/// Java `@Override public void init(RootNode root) throws JadxException`.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		// JAVA: JadxArgs args = root.getArgs(); -- read through short guards (shared object)
		if root.get_args().is_deobfuscation_on() || !root.get_args().is_json_output() {
			self.save_mappings(root);
		}
		if root.get_args().is_json_output() {
			json_mapping_gen::dump(root);
		}
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation, `return true`.
	fn visit_class_node(&mut self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		// no op implementation
		Ok(true)
	}

	/// Inherited `AbstractVisitor.visit(MethodNode)`: no op implementation.
	fn visit_method_node(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId) -> JResult<()> {
		// no op implementation
		Ok(())
	}
}
