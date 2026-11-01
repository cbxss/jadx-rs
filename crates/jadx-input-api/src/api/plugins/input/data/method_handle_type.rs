// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/MethodHandleType.java

use jadx_java::java::jstr::JStr;
use jadx_java::java::util::JavaEnum;

/// Java `enum MethodHandleType`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(non_camel_case_types)]
pub enum MethodHandleType {
	STATIC_PUT,
	STATIC_GET,
	INSTANCE_PUT,
	INSTANCE_GET,
	INVOKE_STATIC,
	INVOKE_INSTANCE,
	INVOKE_DIRECT,
	INVOKE_CONSTRUCTOR,
	INVOKE_INTERFACE,
}

impl JavaEnum for MethodHandleType {
	const VALUES: &'static [Self] = &[
		MethodHandleType::STATIC_PUT,
		MethodHandleType::STATIC_GET,
		MethodHandleType::INSTANCE_PUT,
		MethodHandleType::INSTANCE_GET,
		MethodHandleType::INVOKE_STATIC,
		MethodHandleType::INVOKE_INSTANCE,
		MethodHandleType::INVOKE_DIRECT,
		MethodHandleType::INVOKE_CONSTRUCTOR,
		MethodHandleType::INVOKE_INTERFACE,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl MethodHandleType {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			MethodHandleType::STATIC_PUT => "STATIC_PUT",
			MethodHandleType::STATIC_GET => "STATIC_GET",
			MethodHandleType::INSTANCE_PUT => "INSTANCE_PUT",
			MethodHandleType::INSTANCE_GET => "INSTANCE_GET",
			MethodHandleType::INVOKE_STATIC => "INVOKE_STATIC",
			MethodHandleType::INVOKE_INSTANCE => "INVOKE_INSTANCE",
			MethodHandleType::INVOKE_DIRECT => "INVOKE_DIRECT",
			MethodHandleType::INVOKE_CONSTRUCTOR => "INVOKE_CONSTRUCTOR",
			MethodHandleType::INVOKE_INTERFACE => "INVOKE_INTERFACE",
		}
	}

	/// Java `Enum.toString()` (not overridden in MethodHandleType, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}

	/// Java `public boolean isField()`.
	pub fn is_field(self) -> bool {
		match self {
			MethodHandleType::STATIC_PUT
			| MethodHandleType::STATIC_GET
			| MethodHandleType::INSTANCE_PUT
			| MethodHandleType::INSTANCE_GET => true,

			_ => false,
		}
	}
}
