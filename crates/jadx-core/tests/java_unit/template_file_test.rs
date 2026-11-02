//! Port of jadx-core/src/test/java/jadx/tests/functional/TemplateFileTest.java

use jadx_core::core::export::template_file::TemplateFile;
use jadx_core::java::{JStr, JavaBoxed};

fn s(v: &str) -> Option<JavaBoxed> {
	Some(JavaBoxed::String(JStr::from(v)))
}

fn i(v: i32) -> Option<JavaBoxed> {
	Some(JavaBoxed::Integer(v))
}

fn assert_contains(res: &str, part: &str) {
	assert!(res.contains(part), "Expecting actual:\n  {:?}\nto contain:\n  {:?}", res, part);
}

/// Java: jadx.tests.functional.TemplateFileTest#testBuildGradle
#[test]
fn test_build_gradle() {
	let mut tmpl = TemplateFile::from_resources(JStr::from("/export/android/app.build.gradle.tmpl"))
		.unwrap_or_else(|e| panic!("{:?}", e));
	tmpl.add(JStr::from("applicationId"), s("SOME_ID"));
	tmpl.add(JStr::from("minSdkVersion"), i(1));
	tmpl.add(JStr::from("targetSdkVersion"), i(2));
	tmpl.add(JStr::from("versionCode"), i(3));
	tmpl.add(JStr::from("versionName"), s("1.2.3"));
	tmpl.add(JStr::from("additionalOptions"), s("useLibrary 'org.apache.http.legacy'"));
	tmpl.add(JStr::from("compileSdkVersion"), i(4));
	let res = tmpl.build().unwrap_or_else(|e| panic!("{:?}", e)).to_string_lossy().to_string();
	println!("{}", res);

	assert_contains(&res, "applicationId 'SOME_ID'");
	assert_contains(&res, "targetSdkVersion 2");
	assert_contains(&res, "versionCode 3");
	assert_contains(&res, "versionName \"1.2.3\"");
	assert_contains(&res, "compileSdkVersion 4");
}
