// Ported from jadx-core/src/main/java/jadx/core/utils/JadxBuildInfo.java

//! Build information (version and bundle type) read from the bundled
//! `/jadx-build-info.properties` resource.

use std::sync::LazyLock;

use crate::core::jadx::VERSION_DEV;
use crate::core::utils::exceptions::jadx_runtime_exception;
use crate::java::exceptions::{java_try, throw, EXCEPTION, ILLEGAL_STATE_EXCEPTION};
use crate::java::io::InputStream;
use crate::java::util::Properties;
use crate::java::{JResult, JStr, JStrBuilder};
use crate::jthrow;

/// `private static class BuildData`
struct BuildData {
	/// `private final String jadxVersion;`
	jadx_version: JStr,
	/// `private final String jadxBundleType;`
	jadx_bundle_type: JStr,
}

impl BuildData {
	/// `private BuildData(String jadxVersion, String jadxBundleType)`
	fn new(jadx_version: JStr, jadx_bundle_type: JStr) -> BuildData {
		BuildData { jadx_version, jadx_bundle_type }
	}

	/// `public String getJadxVersion()`
	pub fn get_jadx_version(&self) -> JStr {
		self.jadx_version.clone()
	}

	/// `public String getJadxBundleType()`
	pub fn get_jadx_bundle_type(&self) -> JStr {
		self.jadx_bundle_type.clone()
	}

	/// `public String toString()`
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("{jadx-version:")
			.append(&self.jadx_version)
			.append_str(", jadx-bundle-type:")
			.append(&self.jadx_bundle_type)
			.append_str("}");
		sb.build()
	}
}

crate::java_to_string_no_cx!(BuildData);

/// `private static final BuildData BUILD_DATA = load();`
static BUILD_DATA: LazyLock<BuildData> = LazyLock::new(load);

/// `private static BuildData load()`
fn load() -> BuildData {
	match java_try(|| {
		// JAVA: try (InputStream in = JadxBuildInfo.class.getResourceAsStream("/jadx-build-info.properties")) {
		let in_: Option<Box<dyn InputStream>> =
			crate::resources::get_resource_as_stream("jadx.core.utils.JadxBuildInfo", "/jadx-build-info.properties");
		let Some(mut in_) = in_ else {
			// JAVA: throw new IllegalStateException("jadx-build-info.properties not found");
			jthrow!(ILLEGAL_STATE_EXCEPTION, "jadx-build-info.properties not found");
		};
		let body = (|| -> JResult<BuildData> {
			// JAVA: Properties props = new Properties();
			let mut props = Properties::new();
			// JAVA: props.load(in);
			props.load(&mut *in_)?;
			// JAVA: String version = props.getProperty("jadx-version", Jadx.VERSION_DEV);
			let version: JStr = props.get_property_or(&JStr::from("jadx-version"), &JStr::from(VERSION_DEV));
			// JAVA: String bundleType = props.getProperty("jadx-bundle-type", "");
			let bundle_type: JStr = props.get_property_or(&JStr::from("jadx-bundle-type"), &JStr::from(""));
			// JAVA: return new BuildData(version, bundleType);
			Ok(BuildData::new(version, bundle_type))
		})();
		// try-with-resources: close `in`; a close failure is suppressed if the body already threw
		let close_res = in_.close();
		let data = body?;
		close_res?;
		Ok(data)
	}) {
		Ok(data) => data,
		// JAVA: catch (Exception e) { throw new JadxRuntimeException("Failed to load build properties", e); }
		Err(e) if e.is_instance_of(&EXCEPTION) => throw(jadx_runtime_exception::new_string_throwable(
			Some(JStr::from("Failed to load build properties")),
			Some(e),
		)),
		Err(e) => throw(e),
	}
}

/// `public static String getJadxBundleType()`
pub fn get_jadx_bundle_type() -> JStr {
	BUILD_DATA.get_jadx_bundle_type()
}

/// `public static String getJadxVersion()`
pub fn get_jadx_version() -> JStr {
	BUILD_DATA.get_jadx_version()
}
