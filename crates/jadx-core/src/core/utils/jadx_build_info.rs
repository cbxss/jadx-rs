// Ported from jadx-core/src/main/java/jadx/core/utils/JadxBuildInfo.java

//! Build information (version and bundle type) read from the bundled
//! `/jadx-build-info.properties` resource.
//!
//! GUIDE GAP: the shared core has no classpath-resource lookup (`Class.getResourceAsStream`) and no
//! `java.util.Properties`. Both are `todo!`s in `load()`; the rest of the flow is ported as written.

use std::sync::LazyLock;

use crate::core::utils::exceptions::jadx_runtime_exception;
use crate::java::exceptions::{java_try, throw, EXCEPTION, ILLEGAL_STATE_EXCEPTION};
use crate::java::io::InputStream;
use crate::java::{JStr, JStrBuilder};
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
#[allow(unreachable_code)]
fn load() -> BuildData {
	match java_try(|| {
		// JAVA: try (InputStream in = JadxBuildInfo.class.getResourceAsStream("/jadx-build-info.properties")) {
		let in_: Option<Box<dyn InputStream>> = todo!(
			"JadxBuildInfo.java:35: JadxBuildInfo.class.getResourceAsStream(\"/jadx-build-info.properties\") needs a classpath resource lookup API (jadx-core/src/main/resources/jadx-build-info.properties)"
		);
		let Some(_in) = in_ else {
			// JAVA: throw new IllegalStateException("jadx-build-info.properties not found");
			jthrow!(ILLEGAL_STATE_EXCEPTION, "jadx-build-info.properties not found");
		};
		// JAVA: Properties props = new Properties();
		// JAVA: props.load(in);
		let _props = todo!("JadxBuildInfo.java:41: new Properties() + props.load(in): java.util.Properties is not in TYPES.tsv / crate::java");
		// JAVA: String version = props.getProperty("jadx-version", Jadx.VERSION_DEV);
		let version: JStr = todo!("JadxBuildInfo.java:42: props.getProperty(\"jadx-version\", Jadx.VERSION_DEV) (crate::core::jadx::VERSION_DEV)");
		// JAVA: String bundleType = props.getProperty("jadx-bundle-type", "");
		let bundle_type: JStr = todo!("JadxBuildInfo.java:43: props.getProperty(\"jadx-bundle-type\", \"\")");
		// JAVA: return new BuildData(version, bundleType);
		Ok(BuildData::new(version, bundle_type))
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
