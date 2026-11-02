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
	// AssertJ isSameAs: reference identity.
	assert!(result.ptr_eq(&access_info));
}
