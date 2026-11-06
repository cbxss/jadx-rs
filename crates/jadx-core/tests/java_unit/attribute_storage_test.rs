//! Port of jadx-core/src/test/java/jadx/tests/functional/AttributeStorageTest.java

use std::sync::LazyLock;

use jadx_core::core::dex::attributes::a_flag::AFlag::SYNTHETIC;
use jadx_core::core::dex::attributes::a_type;
use jadx_core::core::dex::attributes::attribute_storage::AttributeStorage;
use jadx_core::ir::context::{Attr, Ctx};
use jadx_core::ir::{AttrRef, Shared};
use jadx_core::java::JStr;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

/// Java `public static final AType<TestAttr> TEST = new AType<>();`
static TEST: LazyLock<AttrTypeKey> = LazyLock::new(a_type::new);

/// Java `public static class TestAttr implements IJadxAttribute` (no `equals` override: identity).
struct TestAttr;
jadx_core::java_object!(TestAttr, "jadx.tests.functional.AttributeStorageTest$TestAttr");

impl IJadxAttribute for TestAttr {
	fn get_attr_type(&self) -> AttrTypeKey {
		*TEST
	}
}

impl Attr for TestAttr {
	fn trace(&self, _m: &mut jadx_core::ir::sweep::Marker) {}
	fn to_attr_string_cx(&self, _cx: &Ctx<'_>) -> JStr {
		self.to_attr_string()
	}
}

fn new_test_attr() -> AttrRef<TestAttr> {
	Shared::new(TestAttr)
}

fn as_attr(a: &AttrRef<TestAttr>) -> AttrRef<dyn Attr> {
	a.clone().upcast(|a| a as _)
}

/// Java `@BeforeEach setup()`.
fn setup() -> AttributeStorage {
	AttributeStorage::new()
}

/// Java: jadx.tests.functional.AttributeStorageTest#testAdd
#[test]
fn test_add() {
	let mut storage = setup();
	storage.add_a_flag(SYNTHETIC);
	assert!(storage.contains_a_flag(SYNTHETIC));
}

/// Java: jadx.tests.functional.AttributeStorageTest#testRemove
#[test]
fn test_remove() {
	let mut storage = setup();
	storage.add_a_flag(SYNTHETIC);
	storage.remove_a_flag(SYNTHETIC);
	assert!(!storage.contains_a_flag(SYNTHETIC));
}

/// Java: jadx.tests.functional.AttributeStorageTest#testAddAttribute
#[test]
fn test_add_attribute() {
	let mut storage = setup();
	let attr = new_test_attr();
	storage.add_i_jadx_attribute(as_attr(&attr));

	assert!(storage.contains_i_jadx_attr_type(&TEST));
	// isEqualTo(attr): TestAttr has no equals override, so Object.equals identity
	let got = storage.get::<TestAttr>(&TEST);
	assert!(got.is_some_and(|g| g.ptr_eq(&attr)));
}

/// Java: jadx.tests.functional.AttributeStorageTest#testRemoveAttribute
#[test]
fn test_remove_attribute() {
	let mut storage = setup();
	let attr = new_test_attr();
	storage.add_i_jadx_attribute(as_attr(&attr));
	storage.remove_i_jadx_attribute(&as_attr(&attr));

	assert!(!storage.contains_i_jadx_attr_type(&TEST));
	assert!(storage.get::<TestAttr>(&TEST).is_none());
}

/// Java: jadx.tests.functional.AttributeStorageTest#testRemoveOtherAttribute
#[test]
fn test_remove_other_attribute() {
	let mut storage = setup();
	let attr = new_test_attr();
	storage.add_i_jadx_attribute(as_attr(&attr));
	storage.remove_i_jadx_attribute(&as_attr(&new_test_attr()));

	assert!(storage.contains_i_jadx_attr_type(&TEST));
	let got = storage.get::<TestAttr>(&TEST);
	assert!(got.is_some_and(|g| g.ptr_eq(&attr)));
}
