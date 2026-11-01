// Ported from jadx-core/src/main/java/jadx/core/utils/android/AndroidResourcesMap.java

//! Store resources id to name mapping.

use std::sync::LazyLock;

use crate::core::utils::android::text_res_map_file::read_input_stream;
use crate::core::utils::exceptions::jadx_runtime_exception::new_string_throwable;
use crate::java::exceptions::{java_try, throw, JavaThrowable, EXCEPTION, NULL_POINTER_EXCEPTION};
use crate::java::io::InputStream;
use crate::java::util::HashMap;
use crate::java::JStr;
use crate::resources;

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
		// JAVA: a null stream makes TextResMapFile.read fail with NullPointerException (from the
		// InputStreamReader constructor), which reaches the `catch (Exception e)` below.
		let Some(mut is) =
			resources::get_resource_as_stream("jadx.core.utils.android.AndroidResourcesMap", "/android/res-map.txt")
		else {
			return Err(JavaThrowable::without_message(&NULL_POINTER_EXCEPTION));
		};
		// TextResMapFile.read_input_stream takes a std::io::Read: hand it the stream's bytes.
		let bytes: Vec<u8> = is.read_all_bytes()?.into_iter().map(|b| b as u8).collect();
		// try-with-resources: `is` is closed (dropped) at the end of this scope.
		// JAVA: return TextResMapFile.read(is);
		Ok(read_input_stream(bytes.as_slice()))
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
