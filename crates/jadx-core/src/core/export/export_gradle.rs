// Ported from jadx-core/src/main/java/jadx/core/export/ExportGradle.java

// GUIDE GAP (reported): `java.io.File` has no row in TYPES.tsv and no `crate::java::io` module
// exists in the shared core yet; this file uses `crate::java::io::File` like `out_dirs.rs` and
// `template_file.rs` do, pending phase 4.
use crate::api::jadx_decompiler::JadxDecompiler;
use crate::api::resource_file::ResourceFile;
use crate::api::resource_type::ResourceType;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::export::export_gradle_type::ExportGradleType;
use crate::core::export::r#gen::android_gradle_generator::AndroidGradleGenerator;
use crate::core::export::r#gen::i_export_gradle_generator::IExportGradleGenerator;
use crate::core::export::r#gen::simple_java_gradle_generator::SimpleJavaGradleGenerator;
use crate::core::export::out_dirs::OutDirs;
use crate::core::utils::android::android_manifest_parser;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::java::io::File;
use crate::jthrow;

/// Java `public class ExportGradle` (value scope, identity equality: no `PartialEq`).
///
/// `root` is not stored: OWNERSHIP.tsv `ExportGradle.root` = `/*&RootNode param*/`, so the methods
/// that read it take `root: &RootNode`, and the constructor (which only stored it) drops it.
///
/// `generator`: OWNERSHIP.tsv:1165 says owned `Option<IExportGradleGenerator>`; the interface is
/// a trait (`i_export_gradle_generator.rs`), so the owned form is `Option<Box<dyn ..>>`. Java
/// never aliases the generator (only this class touches it), so owning it is observationally
/// equal to the `Shared<dyn ..>` form of PORTING.md rule 9.
pub struct ExportGradle {
	project_dir: File,
	resources: Vec<ResourceFile>,
	generator: Option<Box<dyn IExportGradleGenerator>>,
}

impl ExportGradle {
	/// Java `public ExportGradle(RootNode root, File projectDir, List<ResourceFile> resources)`.
	pub fn new(project_dir: File, resources: Vec<ResourceFile>) -> ExportGradle {
		ExportGradle {
			project_dir,
			resources,
			generator: None,
		}
	}

	/// Java `public OutDirs init()`. Returns the generator's own `OutDirs` object (Java returns the
	/// same reference), so the result borrows `self`. `root` arrives as its owning decompiler,
	/// borrowed from the caller's guard (rule 13e; see `IExportGradleGenerator::init`).
	pub fn init(&mut self, decompiler: &mut JadxDecompiler) -> &OutDirs {
		let export_type = self.get_export_gradle_type(decompiler.get_root());
		tracing::info!("Export Gradle project using '{}' template", export_type.to_jstring());
		match export_type {
			ExportGradleType::ANDROID_APP | ExportGradleType::ANDROID_LIBRARY => {
				// JAVA: the generator shares the same `resources` list; ResourceFile is never
				// mutated through the list, so a cloned Vec is observationally equal.
				self.generator = Some(Box::new(AndroidGradleGenerator::new(
					self.project_dir.clone(),
					self.resources.clone(),
					export_type,
				)));
			}
			ExportGradleType::SIMPLE_JAVA => {
				self.generator = Some(Box::new(SimpleJavaGradleGenerator::new(
					self.project_dir.clone(),
					self.resources.clone(),
				)));
			}
			_ => {
				jthrow!(
					JADX_RUNTIME_EXCEPTION,
					"Unexpected export type: {}",
					export_type.to_jstring()
				);
			}
		}
		let generator = self.generator.as_mut().expect("NullPointerException: generator");
		generator.init(decompiler);
		let out_dirs = generator.get_out_dirs();
		out_dirs.make_dirs();
		out_dirs
	}

	/// Java `private ExportGradleType getExportGradleType()`.
	fn get_export_gradle_type(&self, root: &RootNode) -> ExportGradleType {
		let args_export_type: Option<ExportGradleType> = root.get_args().get_export_gradle_type();
		let detected_type = detect_export_type(root, &self.resources);
		if args_export_type.is_none()
			|| args_export_type == Some(ExportGradleType::AUTO)
			|| args_export_type == Some(detected_type)
		{
			return detected_type;
		}
		args_export_type.unwrap()
	}

	/// Java `public void generateGradleFiles()`.
	pub fn generate_gradle_files(&mut self, root: &RootNode) {
		self.generator
			.as_mut()
			.expect("NullPointerException: generator")
			.generate_files(root);
	}
}

/// Java `public static ExportGradleType detectExportType(RootNode root, List<ResourceFile> resources)`.
/// `root` is unused in Java too; kept for the signature.
pub fn detect_export_type(_root: &RootNode, resources: &[ResourceFile]) -> ExportGradleType {
	let android_manifest: Option<&ResourceFile> = android_manifest_parser::get_android_manifest(resources);
	if android_manifest.is_some() {
		if resources.iter().any(|r| r.get_original_name() == "classes.jar") {
			return ExportGradleType::ANDROID_LIBRARY;
		}
		if resources.iter().any(|r| r.get_type() == ResourceType::ARSC) {
			return ExportGradleType::ANDROID_APP;
		}
	}
	ExportGradleType::SIMPLE_JAVA
}
