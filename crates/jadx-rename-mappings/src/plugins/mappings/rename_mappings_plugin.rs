// Ported from jadx-plugins/jadx-rename-mappings/src/main/java/jadx/plugins/mappings/RenameMappingsPlugin.java

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use jadx_core::api::args::user_renames_mappings_mode::UserRenamesMappingsMode;
use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::api::plugins::jadx_plugin::JadxPlugin;
use jadx_core::api::plugins::jadx_plugin_context::JadxPluginContext;
use jadx_core::api::plugins::jadx_plugin_info::JadxPluginInfo;
use jadx_core::core::utils::files::file_utils;
use jadx_java::java::exceptions::{self, java_try, EXCEPTION};
use jadx_java::java::file::files;
use jadx_java::java::file::path::JPath;
use jadx_java::java::{JResult, JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::plugins::mappings::load::apply_mappings_pass::ApplyMappingsPass;
use crate::plugins::mappings::load::code_mappings_pass::CodeMappingsPass;
use crate::plugins::mappings::load::load_mappings_pass::LoadMappingsPass;
use crate::plugins::mappings::rename_mappings_options::RenameMappingsOptions;

/// Java `public static final String PLUGIN_ID = "rename-mappings";`
///
/// Module-level static (no associated statics in Rust), as `rename_mappings_options.rs` imports it.
pub static PLUGIN_ID: LazyLock<JStr> = LazyLock::new(|| JStr::from("rename-mappings"));

/// Java `public class RenameMappingsPlugin implements JadxPlugin`.
///
/// `options` is `Shared<RenameMappingsOptions>`: Java aliases the one object in the plugin, the
/// plugin context (`registerOptions`), `LoadMappingsPass` and the inputs-hash supplier.
pub struct RenameMappingsPlugin {
	/// Java `private final RenameMappingsOptions options = new RenameMappingsOptions();`
	options: Shared<RenameMappingsOptions>,
}

jadx_java::java_object!(RenameMappingsPlugin, "jadx.plugins.mappings.RenameMappingsPlugin");

impl RenameMappingsPlugin {
	/// Java implicit default constructor (field initializers). Returns a handle because plugins
	/// are held as `Shared<dyn JadxPlugin>` (`ServiceLoader` registration in `lib.rs`).
	pub fn new() -> Shared<RenameMappingsPlugin> {
		Shared::new(RenameMappingsPlugin { options: Shared::new(RenameMappingsOptions::new()) })
	}

	/// Java `private String getInputsHashString(Path mappingsPath)`.
	///
	/// An instance method in Java that only reads `options`; it takes the shared options handle so
	/// the `'static` hash supplier closure can call it without borrowing `self`.
	fn get_inputs_hash_string(options: &Shared<RenameMappingsOptions>, mappings_path: &Path) -> JStr {
		// JAVA: `getFileHashString(mappingsPath) + ':' + options.getOptionsHashString()`
		// (left-to-right evaluation).
		let file_hash = get_file_hash_string(mappings_path);
		let options_hash = options.get_ref().get_options_hash_string();
		let mut sb = JStrBuilder::new();
		sb.append(&file_hash).append_str(":").append(&options_hash);
		sb.build()
	}
}

/// Java `private static String getFileHashString(Path mappingsPath)`.
fn get_file_hash_string(mappings_path: &Path) -> JStr {
	let r: JResult<JStr> = java_try(|| {
		// JAVA: `Path + ":" + long` — `Path.toString()`, then the decimal long.
		let abs: PathBuf = mappings_path.to_absolute_path().normalize();
		let mut sb = JStrBuilder::new();
		sb.append(&abs.to_jstring()).append_str(":");
		let millis: i64 = files::get_last_modified_time(mappings_path)?.to_millis();
		sb.append_str(&millis.to_string());
		Ok(sb.build())
	});
	match r {
		Ok(s) => s,
		Err(e) if e.is_instance_of(&EXCEPTION) => JStr::from(""),
		// JAVA: `catch (Exception e)` does not catch Errors (e.g. `toAbsolutePath()`'s IOError).
		Err(e) => exceptions::throw(e),
	}
}

impl JadxPlugin for RenameMappingsPlugin {
	/// Java `public JadxPluginInfo getPluginInfo()`.
	fn get_plugin_info(&self) -> JadxPluginInfo {
		JadxPluginInfo::new_string_string_string(
			PLUGIN_ID.clone(),
			JStr::from("Rename Mappings"),
			JStr::from("various mappings support"),
		)
	}

	/// Java `public void init(JadxPluginContext context)`.
	fn init(&mut self, context: &mut dyn JadxPluginContext) {
		context.register_options(self.options.clone().upcast(|a| a as _));
		let args: Shared<JadxArgs> = context.get_args();
		// JAVA: the args guard is dropped before any further context call.
		let (mode, mappings_path): (UserRenamesMappingsMode, Option<PathBuf>) = {
			let a = args.get_ref();
			(a.get_user_renames_mappings_mode(), a.get_user_renames_mappings_path().cloned())
		};
		if mode == UserRenamesMappingsMode::IGNORE {
			return;
		}
		// JAVA: `mappingsPath == null || !Files.isReadable(mappingsPath)`
		let mappings_path: PathBuf = match mappings_path {
			Some(p) if files::is_readable(&p) => p,
			_ => return,
		};
		context.add_pass(Shared::new(LoadMappingsPass::new(self.options.clone())).upcast(|a| a as _));
		context.add_pass(Shared::new(ApplyMappingsPass::new()).upcast(|a| a as _));
		context.add_pass(Shared::new(CodeMappingsPass::new()).upcast(|a| a as _));

		// use mapping file time modification to check for changes
		let options = self.options.clone();
		context.register_inputs_hash_supplier(Box::new(move || {
			file_utils::md5_sum_string(&RenameMappingsPlugin::get_inputs_hash_string(&options, &mappings_path))
		}));
	}
}
