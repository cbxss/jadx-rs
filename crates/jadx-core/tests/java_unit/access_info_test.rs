//! Port of jadx-core/src/test/java/jadx/core/dex/info/AccessInfoTest.java

use jadx_core::core::dex::info::access_info::{AFType, AccessInfo};
use jadx_input_api::api::plugins::input::data::access_flags;

/// Java: jadx.core.dex.info.AccessInfoTest#changeVisibility
#[test]
fn change_visibility() {
	let access_info = AccessInfo::new(access_flags::PROTECTED | access_flags::STATIC, AFType::METHOD);
	let result = access_info.change_visibility(access_flags::PUBLIC);

	assert!(result.is_public());
	assert!(!result.is_private());
	assert!(!result.is_protected());

	assert!(result.is_static());
}

/// Java: jadx.core.dex.info.AccessInfoTest#changeVisibilityNoOp
#[test]
fn change_visibility_no_op() {
	let access_info = AccessInfo::new(access_flags::PUBLIC, AFType::METHOD);
	let result = access_info.change_visibility(access_flags::PUBLIC);
	// AssertJ isSameAs: reference identity. PORTING.md 31 a M5: `AccessInfo` is a value; the
	// identity Java checks is `changeVisibility`'s `return this` branch.
	assert!(access_info.change_visibility_returns_this(access_flags::PUBLIC));
	assert_eq!(result.raw_value(), access_info.raw_value());
	assert_eq!(result.get_type(), access_info.get_type());
}

/// PORTING.md 31 a M5: `change_visibility_returns_this` is exactly Java's `return this` branch:
/// it holds iff the visibility bits equal the flag, and every other call yields the flags Java's
/// new object has; the stored value is 8 bytes.
#[test]
fn m5_change_visibility_identity_branch() {
	let vis = [0, access_flags::PUBLIC, access_flags::PROTECTED, access_flags::PRIVATE];
	for &cur in &vis {
		for other in [0, access_flags::STATIC, access_flags::STATIC | access_flags::FINAL] {
			let a = AccessInfo::new(cur | other, AFType::FIELD);
			for &flag in &vis {
				let r = a.change_visibility(flag);
				assert_eq!(a.change_visibility_returns_this(flag), cur == flag);
				assert_eq!(r.raw_value(), (cur | other) & !(access_flags::PUBLIC | access_flags::PROTECTED | access_flags::PRIVATE) | flag);
				assert_eq!(r.get_type(), AFType::FIELD);
			}
		}
	}
	assert_eq!(std::mem::size_of::<AccessInfo>(), 8);
	assert_eq!(std::mem::size_of::<Option<AccessInfo>>(), 8);
}
