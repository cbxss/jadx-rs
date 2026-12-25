//! Classpath resources of jadx-core (`X.class.getResourceAsStream(name)`), PORTING.md v2.3
//! "External libraries", "Resources". Hand-written.
//!
//! Files are verbatim copies of `jadx-core/src/main/resources/**` under
//! `crates/jadx-core/resources/` (same relative paths), embedded with `include_bytes!`.
//! `jadx-build-info.properties` is expanded the way Gradle's `processResources` does
//! (`jadx-core/build.gradle.kts`): `${jadxVersion}` from env `JADX_VERSION` (default `"dev"`),
//! `${jadxBundleType}` from env `JADX_BUNDLE_TYPE` (default `""`), read at compile time.

use std::sync::LazyLock;

use crate::java::io::{ByteArrayInputStream, InputStream};

/// Every resource the ported code loads, keyed by its resolved (classpath-absolute, no leading
/// `/`) name. Loaders: `ClsSet` (`/clst/core.jcst`), `AndroidResourcesMap`
/// (`/android/res-map.txt`), `ManifestAttributes` (`/android/attrs.xml`,
/// `/android/attrs_manifest.xml`), `ExcludePackageWithTLDNames.TldHolder` (`tlds.txt`, relative),
/// `TemplateFile.fromResources` (`/export/**.tmpl`), `JadxBuildInfo`
/// (`/jadx-build-info.properties`, see `BUILD_INFO`).
static RESOURCES: &[(&str, &[u8])] = &[
	("clst/core.jcst", include_bytes!("../resources/clst/core.jcst")),
	("android/attrs.xml", include_bytes!("../resources/android/attrs.xml")),
	("android/attrs_manifest.xml", include_bytes!("../resources/android/attrs_manifest.xml")),
	("android/res-map.txt", include_bytes!("../resources/android/res-map.txt")),
	("jadx/core/deobf/conditions/tlds.txt", include_bytes!("../resources/jadx/core/deobf/conditions/tlds.txt")),
	("export/android/app.build.gradle.tmpl", include_bytes!("../resources/export/android/app.build.gradle.tmpl")),
	("export/android/build.gradle.tmpl", include_bytes!("../resources/export/android/build.gradle.tmpl")),
	("export/android/lib.build.gradle.tmpl", include_bytes!("../resources/export/android/lib.build.gradle.tmpl")),
	("export/android/settings.gradle.tmpl", include_bytes!("../resources/export/android/settings.gradle.tmpl")),
	("export/java/build.gradle.kts.tmpl", include_bytes!("../resources/export/java/build.gradle.kts.tmpl")),
	("export/java/settings.gradle.kts.tmpl", include_bytes!("../resources/export/java/settings.gradle.kts.tmpl")),
];

const BUILD_INFO_NAME: &str = "jadx-build-info.properties";

/// `jadx-build-info.properties` after Gradle's `expand(...)` of
/// `jadx-version=${jadxVersion}\njadx-bundle-type=${jadxBundleType}\n`.
static BUILD_INFO: LazyLock<Vec<u8>> = LazyLock::new(|| {
	let version = option_env!("JADX_VERSION").unwrap_or("dev");
	let bundle_type = option_env!("JADX_BUNDLE_TYPE").unwrap_or("");
	format!("jadx-version={}\njadx-bundle-type={}\n", version, bundle_type).into_bytes()
});

/// `Class.resolveName(name)`: a leading `/` is stripped; otherwise the name is prefixed with the
/// class's package (`.` → `/`) and `/`. `class_fqcn` is the Java binary name
/// (`jadx.core.deobf.conditions.ExcludePackageWithTLDNames$TldHolder` for a nested class).
pub fn resolve_name(class_fqcn: &str, name: &str) -> String {
	if let Some(abs) = name.strip_prefix('/') {
		return abs.to_string();
	}
	match class_fqcn.rfind('.') {
		Some(dot) => format!("{}/{}", class_fqcn[..dot].replace('.', "/"), name),
		None => name.to_string(), // default package
	}
}

/// Raw bytes of a resource by resolved name.
fn lookup(resolved: &str) -> Option<&'static [u8]> {
	if resolved == BUILD_INFO_NAME {
		return Some(BUILD_INFO.as_slice());
	}
	RESOURCES.iter().find(|(n, _)| *n == resolved).map(|(_, b)| *b)
}

/// `<class>.class.getResourceAsStream(name)`: `None` (Java `null`) when the resource is missing.
/// ```ignore
/// let input = resources::get_resource_as_stream("jadx.core.clsp.ClsSet", "/clst/core.jcst");
/// ```
pub fn get_resource_as_stream(class_fqcn: &str, name: &str) -> Option<Box<dyn InputStream>> {
	let bytes = lookup(&resolve_name(class_fqcn, name))?;
	Some(Box::new(ByteArrayInputStream::new(bytes.iter().map(|&b| b as i8).collect())))
}

/// Not Java: the bytes that `get_resource_as_stream` would read, without a copy.
pub fn get_resource_bytes(class_fqcn: &str, name: &str) -> Option<&'static [u8]> {
	lookup(&resolve_name(class_fqcn, name))
}

#[cfg(test)]
mod tests {
	use super::*;

	fn read_all(mut is: Box<dyn InputStream>) -> Vec<u8> {
		is.read_all_bytes().unwrap().into_iter().map(|b| b as u8).collect()
	}

	#[test]
	fn resolves_like_class_resolve_name() {
		assert_eq!(resolve_name("jadx.core.clsp.ClsSet", "/clst/core.jcst"), "clst/core.jcst");
		assert_eq!(
			resolve_name("jadx.core.deobf.conditions.ExcludePackageWithTLDNames$TldHolder", "tlds.txt"),
			"jadx/core/deobf/conditions/tlds.txt"
		);
		assert_eq!(resolve_name("Foo", "x.txt"), "x.txt");
	}

	#[test]
	fn every_java_loader_finds_its_resource() {
		let cases: &[(&str, &str)] = &[
			("jadx.core.clsp.ClsSet", "/clst/core.jcst"),
			("jadx.core.utils.android.AndroidResourcesMap", "/android/res-map.txt"),
			("jadx.core.xmlgen.ManifestAttributes", "/android/attrs.xml"),
			("jadx.core.xmlgen.ManifestAttributes", "/android/attrs_manifest.xml"),
			("jadx.core.deobf.conditions.ExcludePackageWithTLDNames$TldHolder", "tlds.txt"),
			("jadx.core.export.TemplateFile", "/export/android/build.gradle.tmpl"),
			("jadx.core.export.TemplateFile", "/export/java/settings.gradle.kts.tmpl"),
			("jadx.core.utils.JadxBuildInfo", "/jadx-build-info.properties"),
		];
		for (cls, name) in cases {
			assert!(get_resource_as_stream(cls, name).is_some(), "{cls} {name}");
		}
		assert!(get_resource_as_stream("jadx.core.clsp.ClsSet", "clst/core.jcst").is_none());
		assert!(get_resource_as_stream("jadx.core.export.TemplateFile", "/export/missing.tmpl").is_none());
		let jcst = read_all(get_resource_as_stream("jadx.core.clsp.ClsSet", "/clst/core.jcst").unwrap());
		assert_eq!(&jcst[..8], b"jadx-cst");
	}

	#[test]
	fn build_info_defaults() {
		if option_env!("JADX_VERSION").is_none() && option_env!("JADX_BUNDLE_TYPE").is_none() {
			let s = read_all(get_resource_as_stream("jadx.core.utils.JadxBuildInfo", "/jadx-build-info.properties").unwrap());
			assert_eq!(s, b"jadx-version=dev\njadx-bundle-type=\n");
		}
	}
}
