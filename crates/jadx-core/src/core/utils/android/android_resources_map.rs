// Ported from jadx-core/src/main/java/jadx/core/utils/android/AndroidResourcesMap.java

//! Store resources id to name mapping.

use std::sync::LazyLock;

use crate::core::utils::android::text_res_map_file::read_input_stream;
use crate::core::utils::exceptions::jadx_runtime_exception::new_string_throwable;
use crate::java::exceptions::{java_try, throw, EXCEPTION};
use crate::java::util::HashMap;
use crate::java::JStr;

/// `private static final Map<Integer, String> RES_MAP = loadBundled();`
static RES_MAP: LazyLock<HashMap<i32, JStr>> = LazyLock::new(load_bundled);

/// `public static @Nullable String getResName(int resId)`
pub fn get_res_name(res_id: i32) -> Option<JStr> {
	// JAVA: return RES_MAP.get(resId);
	RES_MAP.get(&res_id).cloned()
}

/// `public static Map<Integer, String> getMap()`
///
/// Java returns the live map; callers only read it (`AddAndroidConstants` iterates it).
pub fn get_map() -> &'static HashMap<i32, JStr> {
	&RES_MAP
}

/// `private static Map<Integer, String> loadBundled()`
fn load_bundled() -> HashMap<i32, JStr> {
	match java_try(|| {
		// JAVA: try (InputStream is = AndroidResourcesMap.class.getResourceAsStream("/android/res-map.txt")) {
		// The bundled resource is jadx-core/src/main/resources/android/res-map.txt. No Rust
		// resource-loading convention exists yet, so the bytes are not provided here.
		let is: &[u8] = todo!(
			"AndroidResourcesMap.java:25: needs the bundled classpath resource /android/res-map.txt (jadx-core/src/main/resources/android/res-map.txt); no Rust resource-loading convention yet"
		);
		// JAVA: return TextResMapFile.read(is);
		Ok(read_input_stream(is))
	}) {
		Ok(res_map) => res_map,
		// JAVA: catch (Exception e) { throw new JadxRuntimeException("Failed to load android resource file (res-map.txt)", e); }
		Err(e) if e.is_instance_of(&EXCEPTION) => throw(new_string_throwable(
			Some(JStr::from("Failed to load android resource file (res-map.txt)")),
			Some(e),
		)),
		Err(e) => throw(e),
	}
}
