//! Port of jadx-core/src/test/java/jadx/core/xmlgen/entry/ValuesParserTest.java

use jadx_core::core::utils::android::android_resources_map;

/// Java: jadx.core.xmlgen.entry.ValuesParserTest#testResMapLoad
#[test]
fn test_res_map_load() {
	// JAVA: Map<Integer, String> androidResMap = AndroidResourcesMap.getMap();
	let android_res_map = android_resources_map::get_map();
	// JAVA: assertThat(androidResMap).isNotNull().isNotEmpty();
	// (isNotNull: a Rust reference is never null)
	assert!(!android_res_map.is_empty(), "expected android resource map to be not empty");
}
