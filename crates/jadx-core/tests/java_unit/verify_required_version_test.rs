//! Port of jadx-core/src/test/java/jadx/core/plugins/versions/VerifyRequiredVersionTest.java

use jadx_core::core::plugins::versions::verify_required_version::VerifyRequiredVersion;
use jadx_core::java::JStr;

fn is_compatible(required_version: &str, jadx_version: &str, result: bool) {
	assert_eq!(
		VerifyRequiredVersion::new_string(JStr::from(jadx_version)).is_compatible(Some(&JStr::from(required_version))),
		result,
		"Expect plugin with required version {} is{} compatible with jadx {}",
		required_version,
		if result { "" } else { " not" },
		jadx_version
	);
}

/// Java: jadx.core.plugins.versions.VerifyRequiredVersionTest#test
#[test]
fn test() {
	is_compatible("1.5.0, r2000", "1.5.1", true);
	is_compatible("1.5.1, r3000", "1.5.1", true);
	is_compatible("1.5.1, r3000", "1.6.0", true);
	is_compatible("1.5.1, r3000", "1.5.0", false);

	is_compatible("1.5.1, r3000", "r3001.417bb7a", true);
	is_compatible("1.5.1, r3000", "r4000", true);
	is_compatible("1.5.1, r3000", "r3000", true);
	is_compatible("1.5.1, r3000", "r2000", false);
}
