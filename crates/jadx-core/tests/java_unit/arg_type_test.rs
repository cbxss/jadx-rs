//! Port of jadx-core/src/test/java/jadx/core/dex/instructions/args/ArgTypeTest.java

use jadx_core::core::dex::instructions::args::arg_type::{self, ArgType, WildcardBound, STRING};
use jadx_core::java::JStr;

fn s(v: &str) -> JStr {
	JStr::from(v)
}

/// Java: jadx.core.dex.instructions.args.ArgTypeTest#testEqualsOfGenericTypes
#[test]
fn test_equals_of_generic_types() {
	let first = arg_type::generic_string_arg_type(&s("java.lang.List"), &STRING);
	let second = arg_type::generic_string_arg_type(&s("Ljava/lang/List;"), &STRING);

	assert_eq!(first, second);
}

/// Java: jadx.core.dex.instructions.args.ArgTypeTest#testContainsGenericType
#[test]
fn test_contains_generic_type() {
	let wildcard =
		arg_type::wildcard_arg_type_wildcard_bound(&arg_type::generic_type_string(&s("T")), WildcardBound::SUPER);
	assert!(wildcard.contains_type_variable());

	let type_: ArgType = arg_type::generic_string_arg_type(&s("java.lang.List"), &wildcard);
	assert!(type_.contains_type_variable());
}

/// Java: jadx.core.dex.instructions.args.ArgTypeTest#testInnerGeneric
#[test]
fn test_inner_generic() {
	let generic_types = [arg_type::generic_type_string(&s("K")), arg_type::generic_type_string(&s("V"))];
	let base = arg_type::generic_string_arg_type_varargs(&s("java.util.Map"), &generic_types);

	let generic_inner =
		arg_type::outer_generic(&base, &arg_type::generic_string_arg_type_varargs(&s("Entry"), &generic_types));
	assert_eq!(generic_inner.to_string(), "java.util.Map<K, V>$Entry<K, V>");
	assert!(generic_inner.contains_type_variable());

	let generic_inner2 = arg_type::outer_generic(&base, &arg_type::object(&s("Entry")));
	assert_eq!(generic_inner2.to_string(), "java.util.Map<K, V>$Entry");
	assert!(generic_inner2.contains_type_variable());
}
