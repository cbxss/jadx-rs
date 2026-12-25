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

/// Not Java: `getMap().get(resId)` read straight from the bundled file, for callers that ask for
/// few ids: the map does not have to be built first. The file has one `%08x=type/name` line per id,
/// in ascending order (`TextResMapFile.write`).
pub fn find_res_name(res_id: i32) -> Option<JStr> {
	static FILE: LazyLock<&'static [u8]> = LazyLock::new(|| {
		resources::get_resource_bytes("jadx.core.utils.android.AndroidResourcesMap", "/android/res-map.txt")
			.expect("res-map.txt")
	});
	let file: &'static [u8] = *FILE;
	const ID_LEN: usize = 8;
	let id_at = |line: usize| -> u32 {
		let digits = std::str::from_utf8(&file[line..line + ID_LEN]).expect("hex id in res-map.txt");
		u32::from_str_radix(digits, 16).expect("hex id in res-map.txt")
	};
	let res_id = res_id as u32;
	// `low` and `high` are line starts (or the end of the file)
	let (mut low, mut high) = (0, file.len());
	if res_id < id_at(low) {
		return None;
	}
	while low < high {
		let middle = low + (high - low) / 2;
		let line = file[low..middle].iter().rposition(|&b| b == b'\n').map_or(low, |i| low + i + 1);
		let line_end = file[line..].iter().position(|&b| b == b'\n').map_or(file.len(), |i| line + i);
		match id_at(line).cmp(&res_id) {
			std::cmp::Ordering::Equal => {
				let name = &file[line + ID_LEN + 1..line_end];
				return Some(JStr::from(std::str::from_utf8(name).expect("name in res-map.txt")));
			}
			std::cmp::Ordering::Less => low = (line_end + 1).min(file.len()),
			std::cmp::Ordering::Greater => high = line,
		}
	}
	None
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

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn find_res_name_agrees_with_the_map() {
		let map = get_map();
		for (id, name) in map.iter() {
			assert_eq!(find_res_name(*id).as_ref(), Some(name), "{id:08x}");
			for near in [id.wrapping_sub(1), id.wrapping_add(1)] {
				assert_eq!(find_res_name(near).as_ref(), map.get(&near), "{near:08x}");
			}
		}
		for id in [0, 1, -1, i32::MIN, i32::MAX, 0x0100_ffff, 0x01ff_0001, 0x7f01_0000] {
			assert_eq!(find_res_name(id).as_ref(), map.get(&id), "{id:08x}");
		}
	}
}
