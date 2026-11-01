// Ported from jadx-core/src/main/java/jadx/core/clsp/ClspClassSource.java

use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;

/// Java `enum ClspClassSource`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(non_camel_case_types)]
pub enum ClspClassSource {
	APP,
	CORE,
	ANDROID_CAR,
	APACHE_HTTP_LEGACY_CLIENT,
}

impl JavaEnum for ClspClassSource {
	/// Java `ClspClassSource.values()` (declaration order).
	const VALUES: &'static [Self] = &[
		ClspClassSource::APP,
		ClspClassSource::CORE,
		ClspClassSource::ANDROID_CAR,
		ClspClassSource::APACHE_HTTP_LEGACY_CLIENT,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl ClspClassSource {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			ClspClassSource::APP => "APP",
			ClspClassSource::CORE => "CORE",
			ClspClassSource::ANDROID_CAR => "ANDROID_CAR",
			ClspClassSource::APACHE_HTTP_LEGACY_CLIENT => "APACHE_HTTP_LEGACY_CLIENT",
		}
	}

	/// Java `Enum.toString()` (not overridden by ClspClassSource): returns `name()`.
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}

	/// Constructor argument `jarFile` (OWNERSHIP.tsv field `jarFile: JStr`), stored as a
	/// per-variant constant instead of a field; `get_jar_file` wraps it in a `JStr`.
	fn jar_file_str(self) -> &'static str {
		match self {
			ClspClassSource::APP => "",
			ClspClassSource::CORE => "android.jar",
			ClspClassSource::ANDROID_CAR => "android.car.jar",
			ClspClassSource::APACHE_HTTP_LEGACY_CLIENT => "org.apache.http.legacy.jar",
		}
	}

	/// Java `getJarFile()`.
	pub fn get_jar_file(self) -> JStr {
		JStr::from(self.jar_file_str())
	}
}

/// Java `ClspClassSource.getClspClassSource(String jarFile)`.
pub fn get_clsp_class_source(jar_file: &JStr) -> ClspClassSource {
	for class_source in ClspClassSource::VALUES {
		// JAVA: classSource.getJarFile().equals(jarFile) — `equals` on a non-null String
		if class_source.get_jar_file() == *jar_file {
			return *class_source;
		}
	}
	ClspClassSource::APP
}
