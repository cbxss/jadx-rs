// Ported from jadx-commons/jadx-app-commons/src/main/java/jadx/commons/app/JadxCommonEnv.java

use jadx_java::java::JStr;
use jadx_java::java::lang::Integer;

/// `System.getenv(varName)`: `None` when unset.
// JAVA: the JVM decodes the environment with the platform charset; non-UTF-8 bytes are replaced.
pub(crate) fn getenv(var_name: &str) -> Option<JStr> {
	std::env::var_os(var_name).map(|v| JStr::from(v.to_string_lossy().as_ref()))
}

/// Java `public static @Nullable String get(String varName, @Nullable String defValue)`.
pub fn get(var_name: &str, def_value: Option<JStr>) -> Option<JStr> {
	let str_value = getenv(var_name);
	if is_null_or_empty(str_value.as_ref()) { def_value } else { str_value }
}

/// Java `public static boolean getBool(String varName, boolean defValue)`.
pub fn get_bool(var_name: &str, def_value: bool) -> bool {
	let str_value = getenv(var_name);
	if is_null_or_empty(str_value.as_ref()) {
		return def_value;
	}
	str_value.unwrap().equals_ignore_case(&JStr::from("true"))
}

/// Java `public static int getInt(String varName, int defValue)`.
pub fn get_int(var_name: &str, def_value: i32) -> i32 {
	let str_value = getenv(var_name);
	if is_null_or_empty(str_value.as_ref()) {
		return def_value;
	}
	Integer::parse_int(&str_value.unwrap())
}

/// Java `private static boolean isNullOrEmpty(@Nullable String value)`.
fn is_null_or_empty(value: Option<&JStr>) -> bool {
	value.is_none_or(|v| v.is_empty())
}
