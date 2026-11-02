//! Port of jadx-core/src/test/java/jadx/core/utils/ImmutableListTest.java

use jadx_core::core::utils::immutable_list::ImmutableList;
use jadx_core::java::JStr;

/// Java `new ImmutableList<>(new String[] { ... })`.
fn list_of(arr: &[&str]) -> ImmutableList<JStr> {
	ImmutableList::new_e_arr(arr.iter().map(|s| JStr::from(*s)).collect::<Vec<_>>().into_boxed_slice())
}

/// Java: jadx.core.utils.ImmutableListTest#lastIndexOfElementOnlyAtIndex0
#[test]
fn last_index_of_element_only_at_index0() {
	let list = list_of(&["a", "b", "c"]);
	// "a" is at index 0 only; lastIndexOf should return 0
	assert_eq!(0, list.last_index_of(&JStr::from("a")));
}

/// Java: jadx.core.utils.ImmutableListTest#lastIndexOfElementAtIndex0AndLater
#[test]
fn last_index_of_element_at_index0_and_later() {
	let list = list_of(&["a", "b", "a"]);
	// "a" is at index 0 and 2; lastIndexOf should return 2
	assert_eq!(2, list.last_index_of(&JStr::from("a")));
}

/// Java: jadx.core.utils.ImmutableListTest#lastIndexOfElementNotPresent
#[test]
fn last_index_of_element_not_present() {
	let list = list_of(&["a", "b", "c"]);
	assert_eq!(-1, list.last_index_of(&JStr::from("z")));
}

/// Java: jadx.core.utils.ImmutableListTest#lastIndexOfSingleElementList
#[test]
fn last_index_of_single_element_list() {
	let list = list_of(&["only"]);
	assert_eq!(0, list.last_index_of(&JStr::from("only")));
}
