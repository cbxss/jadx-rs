// Ported from jadx-core/src/main/java/jadx/core/export/gen/AndroidGradleGenerator.java

// The shared core has no `java.io.FileOutputStream`; `saveGradleProperties` writes through
// `java::nio::files::write`, which has the same create/truncate/write semantics.
//
// GUIDE GAP (reported): `i_export_gradle_generator.rs` declares `init(&mut self)` and
// `generate_files(&mut self)` without `root`, but both methods here read `RootNode` (field
// `root` is `/*&RootNode param*/` in OWNERSHIP.tsv) and `export_gradle.rs` already calls
// `init(root)` / `generate_files(root)`. This file implements the root-taking form; the trait
// must be aligned in phase 4.

use crate::api::resource_file::ResourceFile;
use crate::api::resource_type::ResourceType;
use crate::api::security::i_jadx_security::IJadxSecurity;
use crate::api::security::sanitize_type::SanitizeType;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::export::export_gradle_type::ExportGradleType;
use crate::core::export::r#gen::gradle_generator_tools;
use crate::core::export::r#gen::i_export_gradle_generator::IExportGradleGenerator;
use crate::core::export::gradle_info_storage::GradleInfoStorage;
use crate::core::export::out_dirs::OutDirs;
use crate::core::export::template_file::TemplateFile;
use crate::core::utils::android::android_manifest_parser::{self, AndroidManifestParser};
use crate::core::utils::android::app_attribute::AppAttribute;
use crate::core::utils::android::application_params::ApplicationParams;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::utils;
use crate::core::xmlgen::res_container::ResContainer;
use crate::ir::Shared;
use crate::java::exceptions::{self, java_try, JResult, JavaThrowable, EXCEPTION};
use crate::java::io::File;
use crate::java::nio::files;
use crate::java::util::EnumSet;
use crate::java::{JList, JStr, JStrBuilder, JavaBoxed};

/// Java `public class AndroidGradleGenerator implements IExportGradleGenerator` (value scope,
/// identity equality: no `PartialEq`).
///
/// `root` is not stored: OWNERSHIP.tsv `AndroidGradleGenerator.root` = `/*&RootNode param*/`, so
/// the methods that read it take `root: &RootNode`, and the constructor (which only stored it)
/// drops it.
pub struct AndroidGradleGenerator {
	project_dir: File,
	resources: Vec<ResourceFile>,
	export_app: bool,

	out_dirs: Option<OutDirs>,
	base_dir: Option<File>,
	application_params: Option<ApplicationParams>,
}

impl AndroidGradleGenerator {
	/// Java `public AndroidGradleGenerator(RootNode root, File projectDir, List<ResourceFile>
	/// resources, ExportGradleType exportType)`.
	pub fn new(project_dir: File, resources: Vec<ResourceFile>, export_type: ExportGradleType) -> AndroidGradleGenerator {
		AndroidGradleGenerator {
			project_dir,
			resources,
			export_app: export_type == ExportGradleType::ANDROID_APP,
			out_dirs: None,
			base_dir: None,
			application_params: None,
		}
	}
}

impl IExportGradleGenerator for AndroidGradleGenerator {
	/// Java `public void init()`.
	fn init(&mut self, root: &RootNode) {
		let module_dir = if self.export_app { "app" } else { "lib" };
		let base_dir = File::new_file_string(&self.project_dir, &JStr::from(module_dir));
		self.out_dirs = Some(OutDirs::new(
			File::new_file_string(&base_dir, &JStr::from("src/main/java")),
			File::new_file_string(&base_dir, &JStr::from("src/main")),
		));
		self.base_dir = Some(base_dir);
		self.application_params = Some(self.parse_application_params(root));
	}

	/// Java `public void generateFiles()`.
	fn generate_files(&mut self, root: &RootNode) {
		let r = java_try(|| {
			self.save_project_build_gradle(root)?;
			if self.export_app {
				self.save_application_build_gradle(root)?;
			} else {
				self.save_library_build_gradle(root)?;
			}
			self.save_settings_gradle(root)?;
			self.save_gradle_properties(root)?;
			Ok(())
		});
		match r {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				exceptions::throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, "Gradle export failed").with_cause(e))
			}
			Err(e) => exceptions::throw(e),
		}
	}

	/// Java `public OutDirs getOutDirs()`.
	fn get_out_dirs(&self) -> &OutDirs {
		self.out_dirs.as_ref().expect("NPE: AndroidGradleGenerator.outDirs")
	}
}

impl AndroidGradleGenerator {
	/// Java `private ApplicationParams parseApplicationParams()`.
	fn parse_application_params(&self, root: &RootNode) -> ApplicationParams {
		let r = java_try(|| {
			let android_manifest: Option<&ResourceFile> = android_manifest_parser::get_android_manifest(&self.resources);
			let android_manifest = match android_manifest {
				None => {
					tracing::warn!("AndroidManifest.xml not found, exported files will contains 'null' fields");
					return Ok(ApplicationParams::new());
				}
				Some(m) => m,
			};
			// Holds the loaded ARSC container that `strings` borrows from.
			let arsc_content: ResContainer;
			let mut strings: Option<&ResContainer> = None;
			if self.export_app {
				let arsc_file: Option<&ResourceFile> =
					self.resources.iter().find(|resource_file| resource_file.get_type() == ResourceType::ARSC);
				if let Some(arsc_file) = arsc_file {
					arsc_content = arsc_file.load_content();
					let res_containers: &[ResContainer] = arsc_content.get_sub_files();
					strings = res_containers
						.iter()
						.find(|res_container| res_container.get_name().contains(&JStr::from("values/strings.xml")))
						.or_else(|| {
							res_containers
								.iter()
								.find(|res_container| res_container.get_name().contains(&JStr::from("strings.xml")))
						});
				}
			}

			let mut attrs: EnumSet<AppAttribute> = EnumSet::none_of();
			attrs.add(AppAttribute::MIN_SDK_VERSION);
			if self.export_app {
				attrs.add(AppAttribute::APPLICATION_LABEL);
				attrs.add(AppAttribute::TARGET_SDK_VERSION);
				attrs.add(AppAttribute::COMPILE_SDK_VERSION);
				attrs.add(AppAttribute::VERSION_NAME);
				attrs.add(AppAttribute::VERSION_CODE);
			}

			let security: Shared<dyn IJadxSecurity> = root.get_args().get_security().clone();
			let parser = AndroidManifestParser::new_resource_file_res_container_enum_set_i_jadx_security(
				Some(android_manifest),
				strings,
				attrs,
				security,
			);
			Ok(parser.parse())
		});
		match r {
			Ok(params) => params,
			Err(t) if t.is_instance_of(&EXCEPTION) => {
				tracing::warn!(error = %t, "Failed to parse AndroidManifest.xml");
				ApplicationParams::new()
			}
			Err(t) => exceptions::throw(t),
		}
	}

	/// Java `private void saveGradleProperties() throws IOException`.
	fn save_gradle_properties(&self, root: &RootNode) -> JResult<()> {
		let gradle_info: &GradleInfoStorage = root.get_gradle_info_storage();
		/*
		 * For Android Gradle Plugin >=8.0.0 the property "android.nonFinalResIds=false" has to be set in
		 * "gradle.properties" when resource identifiers are used as constant expressions.
		 */
		if gradle_info.is_non_final_res_ids() {
			let gradle_properties_file = File::new_file_string(&self.project_dir, &JStr::from("gradle.properties"));
			// JAVA: try (FileOutputStream fos = new FileOutputStream(gradlePropertiesFile)) {
			//     fos.write("android.nonFinalResIds=false".getBytes(StandardCharsets.UTF_8)); }
			// FileOutputStream(File) opens with create+truncate and writes the bytes, which is exactly
			// `Files.write(path, bytes)` (CREATE, TRUNCATE_EXISTING, WRITE); only the IOException
			// subclass on open failure differs, and the caller wraps any Exception anyway.
			let bytes: Vec<i8> = "android.nonFinalResIds=false".bytes().map(|b| b as i8).collect();
			files::write(&gradle_properties_file.to_path(), &bytes)?;
		}
		Ok(())
	}

	/// Java `private void saveProjectBuildGradle() throws IOException`.
	fn save_project_build_gradle(&self, root: &RootNode) -> JResult<()> {
		let mut tmpl = self.load_gradle_template(root, JStr::from("/export/android/build.gradle.tmpl"))?;
		tmpl.save(&File::new_file_string(&self.project_dir, &JStr::from("build.gradle")))
	}

	/// Java `private void saveSettingsGradle() throws IOException`.
	fn save_settings_gradle(&self, root: &RootNode) -> JResult<()> {
		let mut tmpl = self.load_gradle_template(root, JStr::from("/export/android/settings.gradle.tmpl"))?;
		let app_name: Option<JStr> = self.application_params().get_application_label().cloned();
		let project_name: JStr;
		if let Some(app_name) = app_name {
			project_name = app_name;
		} else {
			project_name = gradle_generator_tools::guess_project_name(root);
		}
		tmpl.add(JStr::from("projectName"), Some(JavaBoxed::String(project_name)));
		tmpl.add(JStr::from("mainModuleName"), Some(JavaBoxed::String(self.base_dir().get_name())));
		tmpl.save(&File::new_file_string(&self.project_dir, &JStr::from("settings.gradle")))
	}

	/// Java `private void saveApplicationBuildGradle() throws IOException`.
	fn save_application_build_gradle(&self, root: &RootNode) -> JResult<()> {
		let app_package: JStr = utils::get_or_else(root.get_app_package().cloned(), JStr::from("UNKNOWN"));
		let min_sdk_version: i32 = utils::get_or_else(self.application_params().get_min_sdk_version(), 0);

		let mut tmpl = self.load_gradle_template(root, JStr::from("/export/android/app.build.gradle.tmpl"))?;
		tmpl.add(JStr::from("applicationId"), Some(JavaBoxed::String(app_package)));
		tmpl.add(JStr::from("minSdkVersion"), Some(JavaBoxed::Integer(min_sdk_version)));
		tmpl.add(
			JStr::from("compileSdkVersion"),
			self.application_params().get_compile_sdk_version().map(JavaBoxed::Integer),
		);
		tmpl.add(
			JStr::from("targetSdkVersion"),
			self.application_params().get_target_sdk_version().map(JavaBoxed::Integer),
		);
		tmpl.add(JStr::from("versionCode"), self.application_params().get_version_code().map(JavaBoxed::Integer));
		tmpl.add(JStr::from("versionName"), self.application_params().get_version_name().cloned().map(JavaBoxed::String));
		tmpl.add(
			JStr::from("additionalOptions"),
			Some(JavaBoxed::String(self.gen_additional_android_plugin_options(root, min_sdk_version))),
		);
		tmpl.save(&File::new_file_string(self.base_dir(), &JStr::from("build.gradle")))
	}

	/// Java `private void saveLibraryBuildGradle() throws IOException`.
	fn save_library_build_gradle(&self, root: &RootNode) -> JResult<()> {
		let pkg: JStr = utils::get_or_else(root.get_app_package().cloned(), JStr::from("UNKNOWN"));
		let min_sdk_version: i32 = utils::get_or_else(self.application_params().get_min_sdk_version(), 0);

		let mut tmpl = self.load_gradle_template(root, JStr::from("/export/android/lib.build.gradle.tmpl"))?;
		tmpl.add(JStr::from("packageId"), Some(JavaBoxed::String(pkg)));
		tmpl.add(JStr::from("minSdkVersion"), Some(JavaBoxed::Integer(min_sdk_version)));
		tmpl.add(
			JStr::from("compileSdkVersion"),
			self.application_params().get_compile_sdk_version().map(JavaBoxed::Integer),
		);
		tmpl.add(
			JStr::from("additionalOptions"),
			Some(JavaBoxed::String(self.gen_additional_android_plugin_options(root, min_sdk_version))),
		);

		tmpl.save(&File::new_file_string(self.base_dir(), &JStr::from("build.gradle")))
	}

	/// Java `private TemplateFile loadGradleTemplate(String templatePath) throws FileNotFoundException`.
	fn load_gradle_template(&self, root: &RootNode, template_path: JStr) -> JResult<TemplateFile> {
		let mut tmpl = TemplateFile::from_resources(template_path)?;
		let security: Shared<dyn IJadxSecurity> = root.get_args().get_security().clone();
		tmpl.set_value_sanitizer(Some(Box::new(move |str_: JStr| {
			security.get().sanitize_string(&str_, SanitizeType::GRADLE_GROOVY)
		})));
		Ok(tmpl)
	}

	/// Java `private String genAdditionalAndroidPluginOptions(int minSdkVersion)`.
	fn gen_additional_android_plugin_options(&self, root: &RootNode, min_sdk_version: i32) -> JStr {
		let mut additional_options: JList<JStr> = JList::new();
		let gradle_info: &GradleInfoStorage = root.get_gradle_info_storage();
		if gradle_info.is_vector_path_data() && min_sdk_version < 21
			|| gradle_info.is_vector_fill_type() && min_sdk_version < 24
		{
			additional_options.add(JStr::from("vectorDrawables.useSupportLibrary = true"));
		}
		if gradle_info.is_use_apache_http_legacy() {
			additional_options.add(JStr::from("useLibrary 'org.apache.http.legacy'"));
		}
		let mut sb = JStrBuilder::new();
		for additional_option in additional_options.iter() {
			sb.append_str("        ").append(additional_option).append_char(u16::from(b'\n'));
		}
		sb.build()
	}

	/// Java reads of the `applicationParams` field (null until `init()`; NPE like Java if unset).
	fn application_params(&self) -> &ApplicationParams {
		self.application_params.as_ref().expect("NPE: AndroidGradleGenerator.applicationParams")
	}

	/// Java reads of the `baseDir` field (null until `init()`; NPE like Java if unset).
	fn base_dir(&self) -> &File {
		self.base_dir.as_ref().expect("NPE: AndroidGradleGenerator.baseDir")
	}
}
