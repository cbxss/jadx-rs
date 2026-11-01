// Ported from jadx-cli/src/main/java/jadx/cli/config/JadxConfigAdapter.java

//! `public class JadxConfigAdapter<T extends IJadxConfig>`: loads/saves a config object as JSON.
//!
//! Gson is `jadx_java::java::ext::gson` (PORTING.md "External libraries"); `Class<T>` is
//! `PhantomData<T>`. `gson.toJson` / `gson.fromJson` need `T: Reflect + Default`, and
//! `JadxCLIArgs` has no `Reflect` impl yet, so those four calls stay `todo!`.
//! `jadx.commons.app.JadxCommonFiles` is outside port-map.tsv (its call sites stay `todo!`).
//! Java structure, member order and evaluation order are kept.

use std::marker::PhantomData;
use std::path::{Path, PathBuf};

use jadx_java::java::exceptions::{java_try, throw, EXCEPTION, IO_EXCEPTION};
use jadx_java::java::ext::gson::{ExclusionStrategy, Gson, GsonBuilder};
use jadx_java::java::reflect::{Annotation, JField};
use jadx_java::java::{JStr, JavaThrowable};

use jadx_core::core::utils::exceptions::jadx_args_validate_exception;
use jadx_core::core::utils::exceptions::jadx_runtime_exception;
use jadx_core::core::utils::gson_utils;

use crate::cli::config::i_jadx_config::IJadxConfig;

/// `private static final ExclusionStrategy GSON_EXCLUSION_STRATEGY = new ExclusionStrategy() {..}`.
///
/// `shouldSkipField(FieldAttributes f)`: `return f.getAnnotation(JadxConfigExclude.class) != null;`
/// `shouldSkipClass(Class<?> clazz)`: `return false;` (the binding's `ExclusionStrategy` is the
/// field predicate only; `shouldSkipClass` is always `false` in jadx).
const GSON_EXCLUSION_STRATEGY: ExclusionStrategy = should_skip_field;

fn should_skip_field(f: &JField) -> bool {
	f.has_annotation(&Annotation::Custom("JadxConfigExclude"))
}

pub struct JadxConfigAdapter<T: IJadxConfig> {
	/// `private final Class<T> configCls;`
	config_cls: PhantomData<T>,
	/// `private final String defaultConfigFileName;`
	default_config_file_name: JStr,
	/// `private final Gson gson;`
	gson: Gson,
	/// `private Path configPath;` (null until `useConfigRef`)
	config_path: Option<PathBuf>,
}

impl<T: IJadxConfig> JadxConfigAdapter<T> {
	/// `public JadxConfigAdapter(Class<T> configCls, String defaultConfigName)`:
	/// `this(configCls, defaultConfigName, gsonBuilder -> {});`
	pub fn new_class_string(config_cls: PhantomData<T>, default_config_name: JStr) -> JadxConfigAdapter<T> {
		Self::new_class_string_consumer(config_cls, default_config_name, |_gson_builder: &mut GsonBuilder| {})
	}

	/// `public JadxConfigAdapter(Class<T> configCls, String defaultConfigName, Consumer<GsonBuilder> applyGsonOptions)`
	pub fn new_class_string_consumer(
		config_cls: PhantomData<T>,
		default_config_name: JStr,
		apply_gson_options: impl FnOnce(&mut GsonBuilder),
	) -> JadxConfigAdapter<T> {
		let default_config_file_name = default_config_name.concat(&JStr::from(".json"));
		let mut gson_builder: GsonBuilder = gson_utils::default_gson_builder();
		gson_builder.set_exclusion_strategies(GSON_EXCLUSION_STRATEGY);
		apply_gson_options(&mut gson_builder);
		let gson: Gson = gson_builder.create();
		JadxConfigAdapter { config_cls, default_config_file_name, gson, config_path: None }
	}

	/// `public void useConfigRef(String configRef)`
	pub fn use_config_ref(&mut self, config_ref: JStr) {
		self.config_path = Some(self.resolve_config_ref(config_ref));
	}

	/// `public Path getConfigPath()` (null before `useConfigRef`)
	pub fn get_config_path(&self) -> Option<&Path> {
		self.config_path.as_deref()
	}

	/// `public String getDefaultConfigFileName()`
	pub fn get_default_config_file_name(&self) -> JStr {
		self.default_config_file_name.clone()
	}

	/// `public @Nullable T load()`
	pub fn load(&self) -> Option<T> {
		// Files.isRegularFile(null) -> NPE
		let config_path: &Path = self.config_path.as_deref().expect("NPE: configPath");
		if !config_path.is_file() {
			// file not found
			return None;
		}
		match java_try(|| {
			// try (JsonReader reader = gson.newJsonReader(Files.newBufferedReader(configPath)))
			let _reader = std::fs::File::open(config_path).map(std::io::BufReader::new).map_err(io_exception)?;
			todo!("JadxConfigAdapter.java:71-72: gson.newJsonReader(..) / gson.fromJson(reader, configCls) need `T: Reflect + Default` (JadxCLIArgs has no Reflect impl yet)")
		}) {
			Ok(v) => Some(v),
			// catch (Exception e)
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let msg = JStr::from("Failed to load config file: ").concat(&path_to_jstr(config_path));
				throw(jadx_runtime_exception::new_string_throwable(Some(msg), Some(e)))
			}
			// Errors propagate unchanged
			Err(e) => throw(e),
		}
	}

	/// `public void save(T configObject)`
	pub fn save(&self, config_object: &T) {
		match java_try(|| {
			let json_str: JStr = self.object_to_json_string(config_object);
			// don't use stream writer here because serialization errors will corrupt config
			let config_path: &Path = self.config_path.as_deref().expect("NPE: configPath");
			// Files.writeString(configPath, jsonStr) (UTF-8)
			// JAVA: an unmappable lone surrogate makes writeString throw; lossy conversion here.
			std::fs::write(config_path, json_str.to_string_lossy()).map_err(io_exception)?;
			Ok(())
		}) {
			Ok(()) => {}
			// catch (Exception e)
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let msg = JStr::from("Failed to save config file: ").concat(&opt_path_to_jstr(self.config_path.as_deref()));
				throw(jadx_runtime_exception::new_string_throwable(Some(msg), Some(e)))
			}
			// Errors propagate unchanged
			Err(e) => throw(e),
		}
	}

	/// `public String objectToJsonString(T configObject)`: `return gson.toJson(configObject, configCls);`
	#[allow(unused_variables)]
	pub fn object_to_json_string(&self, config_object: &T) -> JStr {
		todo!("JadxConfigAdapter.java:89: gson.toJson(configObject, configCls) needs `T: Reflect` (JadxCLIArgs has no Reflect impl yet)")
	}

	/// `public T jsonStringToObject(String jsonStr)`: `return gson.fromJson(jsonStr, configCls);`
	#[allow(unused_variables)]
	pub fn json_string_to_object(&self, json_str: &JStr) -> T {
		todo!("JadxConfigAdapter.java:93: gson.fromJson(jsonStr, configCls) needs `T: Reflect` (JadxCLIArgs has no Reflect impl yet)")
	}

	/// `private Path resolveConfigRef(String configRef)`
	fn resolve_config_ref(&self, config_ref: JStr) -> PathBuf {
		// JAVA: configRef == null unreachable — callers pass JadxCLIArgs.config (default ""),
		// saveConfig after a != null check (JadxCLIArgs.java:406), or "" (GUI); OWNERSHIP.tsv: JStr.
		if config_ref.is_empty() {
			// use default config file
			let _ = &self.default_config_file_name;
			todo!("JadxConfigAdapter.java:99: JadxCommonFiles.getConfigDir().resolve(defaultConfigFileName): jadx.commons.app.JadxCommonFiles is outside port-map.tsv")
		}
		if config_ref.contains(&JStr::from("/")) || config_ref.contains(&JStr::from("\\")) {
			if !config_ref.to_lower_case().ends_with(&JStr::from(".json")) {
				throw(jadx_args_validate_exception::new_string(Some(JStr::from(
					"Config file extension should be '.json'",
				))));
			}
			// Path.of(configRef)
			return PathBuf::from(config_ref.to_string_lossy());
		}
		// treat as a short name
		todo!("JadxConfigAdapter.java:108: JadxCommonFiles.getConfigDir().resolve(configRef + \".json\"): jadx.commons.app.JadxCommonFiles is outside port-map.tsv")
	}
}

/// IOException from `Files.*`.
// JAVA: the JDK throws IOException subclasses (NoSuchFileException, AccessDeniedException, ..)
// usually with the path as message; the shared core has no io::Error -> IOException mapping yet
// (guide gap), so this maps every io::Error to a plain IOException with Rust's message.
fn io_exception(e: std::io::Error) -> JavaThrowable {
	JavaThrowable::new(&IO_EXCEPTION, e.to_string())
}

/// `"" + path` (`Path.toString()`).
fn path_to_jstr(p: &Path) -> JStr {
	JStr::from(p.to_string_lossy().into_owned())
}

/// `"" + path` where the path may be null (`"null"`).
fn opt_path_to_jstr(p: Option<&Path>) -> JStr {
	match p {
		Some(p) => path_to_jstr(p),
		None => JStr::from("null"),
	}
}
