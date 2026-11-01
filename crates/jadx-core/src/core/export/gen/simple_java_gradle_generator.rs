// Ported from jadx-core/src/main/java/jadx/core/export/gen/SimpleJavaGradleGenerator.java

// GUIDE GAP (reported): `i_export_gradle_generator.rs` declares `init(&mut self)` and
// `generate_files(&mut self)` without `root`, but `generate_files` here reads `RootNode`
// (`root` is `/*&RootNode param*/` in OWNERSHIP.tsv, not stored) and `export_gradle.rs` already
// calls `generate_files(root)`. This file implements the root-taking form, as the sibling
// `android_gradle_generator.rs` does; the trait is aligned to `init(&mut self, root: &RootNode)` /
// `generate_files(&mut self, root: &RootNode)` in phase 4. Java `init()` here touches no root data,
// so the `root` parameter of `init` is unused.
//
// GUIDE GAP (reported): `appDir` is `default null` in OWNERSHIP.tsv. In Java a null parent makes
// `new File(null, child)` equal to `new File(child)`; this port treats a null `appDir` as
// unreachable, because `ExportGradle` always calls `init()` before `generateFiles()`.

use crate::api::resource_file::ResourceFile;
use crate::api::security::i_jadx_security::IJadxSecurity;
use crate::api::security::sanitize_type::SanitizeType;
use crate::api::jadx_decompiler::JadxDecompiler;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::export::r#gen::gradle_generator_tools;
use crate::core::export::r#gen::i_export_gradle_generator::IExportGradleGenerator;
use crate::core::export::out_dirs::OutDirs;
use crate::core::export::template_file::TemplateFile;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::Shared;
use crate::java::exceptions::{self, java_try, JResult, JavaThrowable, EXCEPTION};
use crate::java::io::File;
use crate::java::{JStr, JavaBoxed};

/// Java `public class SimpleJavaGradleGenerator implements IExportGradleGenerator` (value scope,
/// identity equality: no `PartialEq`).
///
/// `root` is not stored: OWNERSHIP.tsv `SimpleJavaGradleGenerator.root` = `/*&RootNode param*/`, so
/// the methods that read it take `root: &RootNode`, and the constructor (which only stored it)
/// drops it.
pub struct SimpleJavaGradleGenerator {
	project_dir: File,
	resources: Vec<ResourceFile>,

	out_dirs: Option<OutDirs>,
	app_dir: Option<File>,
}

impl SimpleJavaGradleGenerator {
	/// Java `public SimpleJavaGradleGenerator(RootNode root, File projectDir, List<ResourceFile>
	/// resources)`.
	pub fn new(project_dir: File, resources: Vec<ResourceFile>) -> SimpleJavaGradleGenerator {
		SimpleJavaGradleGenerator {
			project_dir,
			resources,
			out_dirs: None,
			app_dir: None,
		}
	}
}

impl IExportGradleGenerator for SimpleJavaGradleGenerator {
	/// Java `public void init()`. `_decompiler` is unused (Java `init()` reads no root data); it is
	/// here only because the trait passes the root's owner to every implementor.
	fn init(&mut self, _decompiler: &mut JadxDecompiler) {
		let app_dir = File::new_file_string(&self.project_dir, &JStr::from("app"));
		let src_out_dir = File::new_file_string(&app_dir, &JStr::from("src/main/java"));
		let res_out_dir = File::new_file_string(&app_dir, &JStr::from("src/main/resources"));
		self.app_dir = Some(app_dir);
		self.out_dirs = Some(OutDirs::new(src_out_dir, res_out_dir));
	}

	/// Java `public void generateFiles()`.
	fn generate_files(&mut self, root: &RootNode) {
		let r = java_try(|| {
			self.save_settings_gradle(root)?;
			self.save_build_gradle(root)?;
			Ok(())
		});
		match r {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => exceptions::throw(
				JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, "Failed to generate gradle files").with_cause(e),
			),
			Err(e) => exceptions::throw(e),
		}
	}

	/// Java `public OutDirs getOutDirs()`.
	fn get_out_dirs(&self) -> &OutDirs {
		self.out_dirs.as_ref().expect("NullPointerException: SimpleJavaGradleGenerator.outDirs")
	}
}

impl SimpleJavaGradleGenerator {
	/// Java `private void saveSettingsGradle() throws IOException`.
	fn save_settings_gradle(&self, root: &RootNode) -> JResult<()> {
		let mut tmpl = self.load_gradle_template(root, JStr::from("/export/java/settings.gradle.kts.tmpl"))?;
		tmpl.add(
			JStr::from("projectName"),
			Some(JavaBoxed::String(gradle_generator_tools::guess_project_name(root))),
		);
		tmpl.save(&File::new_file_string(&self.project_dir, &JStr::from("settings.gradle.kts")))
	}

	/// Java `private void saveBuildGradle() throws IOException`.
	fn save_build_gradle(&self, root: &RootNode) -> JResult<()> {
		let mut tmpl = self.load_gradle_template(root, JStr::from("/export/java/build.gradle.kts.tmpl"))?;
		// JAVA: appDir is null only before init(); unreachable (see the guide-gap note above).
		let app_dir = self.app_dir.as_ref().expect("NullPointerException: SimpleJavaGradleGenerator.appDir");
		tmpl.save(&File::new_file_string(app_dir, &JStr::from("build.gradle.kts")))
	}

	/// Java `private TemplateFile loadGradleTemplate(String templatePath) throws FileNotFoundException`.
	fn load_gradle_template(&self, root: &RootNode, template_path: JStr) -> JResult<TemplateFile> {
		let mut tmpl = TemplateFile::from_resources(template_path)?;
		let security: Shared<dyn IJadxSecurity> = root.get_args().get_security().clone();
		tmpl.set_value_sanitizer(Some(Box::new(move |str_: JStr| {
			let sanitized = security.get().sanitize_string(&str_, SanitizeType::GRADLE_KOTLIN);
			sanitized
		})));
		Ok(tmpl)
	}
}
