//! Port of jadx-plugins/jadx-java-input/src/test/java/jadx/plugins/input/java/utils/DescriptorParserTest.java

use jadx_java::java::JStr;
use jadx_java_input::plugins::input::java::data::java_method_ref::JavaMethodRef;
use jadx_java_input::plugins::input::java::utils::descriptor_parser;

/// Java `private void check(String desc, String retType, String... argTypes)`.
// JAVA: `fail("Parse failed for: " + desc, e)` on exception -> a thrown Java exception is a Rust
// panic, which fails the test. `fillMethodProto(desc, mthRef)` passes the embedded
// `JavaMethodProto` (the Rust `JavaMethodRef` upcast).
fn check(desc: &str, ret_type: &str, arg_types: &[&str]) {
	let mut mth_ref = JavaMethodRef::new();
	descriptor_parser::fill_method_proto(&JStr::from(desc), mth_ref.java_method_proto_mut());

	assert_eq!(mth_ref.get_return_type(), Some(JStr::from(ret_type)));
	let expected: Vec<JStr> = arg_types.iter().map(|s| JStr::from(*s)).collect();
	assert_eq!(mth_ref.get_arg_types(), Some(expected.as_slice()));
}

/// Java: DescriptorParserTest#testPrimitives
#[test]
fn test_primitives() {
	check("()V", "V", &[]);
	check("(I)D", "D", &["I"]);
}

/// Java: DescriptorParserTest#testObjects
#[test]
fn test_objects() {
	check("(Ljava/lang/String;Ljava/lang/Object;)V", "V", &["Ljava/lang/String;", "Ljava/lang/Object;"]);
}
