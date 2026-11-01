// Ported from jadx-core/src/main/java/jadx/core/utils/ListUtils.java

//! `ListUtils`: static list helpers.
//!
//! Conventions used here (generic `T`):
//! - Java `Objects.equals` / `List.indexOf` / `List.remove(Object)` / `containsAll` on elements →
//!   `T: PartialEq` (value types: Java `equals`; arena IDs: ID equality, which is what jadx's
//!   node `equals` reduces to for interned nodes).
//! - `Comparable<T>` (TreeSet) → a caller-supplied comparator that must be the Java `compareTo`
//!   (it may need `root`, so it can't be a plain `Ord` bound).
//! - `List<T>` read-only parameters → `&[T]` (a `&JList<T>` coerces); `Collection<T>` parameters →
//!   `impl IntoIterator<Item = &T>` (iterated in the collection's own Java order). Element-returning
//!   methods return owned clones (`T: Clone`), since Java returns the shared reference.
//! - Lists the method may mutate and return (`safeAdd`, ...) are taken by value and returned, so the
//!   Java pattern `x = ListUtils.safeAdd(x, obj)` stays `x = safe_add(x, obj)`.
//! - No Java caller passes `null` for any list parameter (PORTING.md resolved question 3), so none
//!   is `Option`; each Java `list == null` check is kept as a `// JAVA:` comment.

use std::cmp::Ordering;

use crate::java::JList;

/// Java `public static <T> List<T> mutableListOf(T obj)`.
pub fn mutable_list_of_t<T>(obj: T) -> JList<T> {
	let mut list: JList<T> = JList::new();
	list.add(obj);
	list
}

/// Java `public static <T> List<T> mutableListOf(T obj1, T obj2)`.
pub fn mutable_list_of_t_t<T>(obj1: T, obj2: T) -> JList<T> {
	let mut list: JList<T> = JList::new();
	list.add(obj1);
	list.add(obj2);
	list
}

/// Java `public static <T> List<T> mutableListOf(T... objs)`.
pub fn mutable_list_of_t_varargs<T>(objs: Vec<T>) -> JList<T> {
	JList::from(objs)
}

/// Java `public static <T> boolean isSingleElement(@Nullable List<T> list, T obj)`.
pub fn is_single_element<T: PartialEq>(list: &[T], obj: &T) -> bool {
	// JAVA: list == null unreachable — callers (EnumVisitor, FixMultiEntryLoops, LoopRegionMaker,
	// PassMerge) pass non-null getter results / locals.
	if list.len() != 1 {
		return false;
	}
	list[0] == *obj
}

/// Java `public static <T> boolean unorderedEquals(List<T> first, List<T> second)`.
pub fn unordered_equals<T: PartialEq>(first: &[T], second: &[T]) -> bool {
	if first.len() != second.len() {
		return false;
	}
	// first.containsAll(second)
	second.iter().all(|e| first.contains(e))
}

/// Java `public static <T, U> boolean orderedEquals(List<T> list1, List<U> list2, BiPredicate<T, U> comparer)`.
pub fn ordered_equals<T, U>(list1: &[T], list2: &[U], mut comparer: impl FnMut(&T, &U) -> bool) -> bool {
	// JAVA: list1 == list2 (same list object) → same slice (data pointer + length). This only
	// skips the comparer calls; distinct empty lists may share a dangling pointer, but the loop
	// returns true for them anyway.
	if list1.as_ptr() as *const () == list2.as_ptr() as *const () && list1.len() == list2.len() {
		return true;
	}
	if list1.len() != list2.len() {
		return false;
	}
	let mut iter1 = list1.iter();
	let mut iter2 = list2.iter();
	let mut next1 = iter1.next();
	let mut next2 = iter2.next();
	while let (Some(item1), Some(item2)) = (next1, next2) {
		if !comparer(item1, item2) {
			return false;
		}
		next1 = iter1.next();
		next2 = iter2.next();
	}
	next1.is_none() && next2.is_none()
}

/// Java `public static <T, R> List<R> map(Collection<T> list, Function<T, R> mapFunc)`.
pub fn map<'a, T: 'a, R>(list: impl IntoIterator<Item = &'a T>, mut map_func: impl FnMut(&T) -> R) -> JList<R> {
	let mut iter = list.into_iter().peekable();
	// JAVA: list == null unreachable — no Java caller passes null; only the isEmpty() case remains.
	if iter.peek().is_none() {
		return JList::empty_list();
	}
	let mut result: JList<R> = JList::with_capacity(iter.size_hint().0);
	for t in iter {
		result.add(map_func(t));
	}
	result
}

/// Java `public static <T> T first(List<T> list)`.
pub fn first<T: Clone>(list: &[T]) -> T {
	list[0].clone()
}

/// Java `public static <T> T firstOrNull(List<T> list)`.
pub fn first_or_null<T: Clone>(list: &[T]) -> Option<T> {
	// JAVA: list == null unreachable — caller (RegionUtils) passes a non-null getter result.
	if list.is_empty() {
		return None;
	}
	Some(list[0].clone())
}

/// Java `public static <T> @Nullable T last(List<T> list)`.
pub fn last<T: Clone>(list: &[T]) -> Option<T> {
	// JAVA: list == null unreachable — callers (RegionUtils, SwitchBreakVisitor, SwitchRegionMaker,
	// SwitchOverStringVisitor) pass non-null getter results / locals.
	if list.is_empty() {
		return None;
	}
	Some(list[list.len() - 1].clone())
}

/// Java `public static <T> @Nullable T removeLast(@Nullable List<T> list)`.
pub fn remove_last<T>(list: &mut JList<T>) -> Option<T> {
	// JAVA: list == null unreachable — callers (ResolveJavaJSR, SwitchBreakVisitor,
	// DepthRegionTraversal, TypeUpdateInfo, FileUtils) pass non-null fields / locals.
	let size = list.len();
	if size == 0 {
		return None;
	}
	Some(list.remove_at(size - 1))
}

/// Java `public static <T extends Comparable<T>> List<T> distinctMergeSortedLists(List<T> first, List<T> second)`.
///
/// `cmp` must be the Java `compareTo` of `T` (e.g. `MethodNode.compareTo` → `MethodInfo.compareTo`).
pub fn distinct_merge_sorted_lists<T>(
	first: JList<T>,
	second: JList<T>,
	mut cmp: impl FnMut(&T, &T) -> Ordering,
) -> JList<T> {
	// JAVA: the next two branches return the caller's own list object (the result aliases the
	// argument); here the argument is moved back to the caller.
	if first.is_empty() {
		return second;
	}
	if second.is_empty() {
		return first;
	}
	// new TreeSet<>(first); set.addAll(second); new ArrayList<>(set):
	// insert order first-then-second, stable sort by compareTo, keep the first-inserted element of
	// each compareTo == 0 group (TreeSet.add never replaces an existing element).
	let mut items: Vec<T> = first.into_items();
	items.extend(second.into_items());
	items.sort_by(|a, b| cmp(a, b));
	let mut result: JList<T> = JList::with_capacity(items.len());
	for e in items {
		let duplicate = match result.last() {
			Some(kept) => cmp(kept, &e) == Ordering::Equal,
			None => false,
		};
		if !duplicate {
			result.add(e);
		}
	}
	result
}

/// Java `public static <T> List<T> distinctList(List<T> list)`.
/// `new ArrayList<>(new LinkedHashSet<>(list))`: first occurrence by Java `equals`, original order.
pub fn distinct_list<T: PartialEq + Clone>(list: &[T]) -> JList<T> {
	let mut result: Vec<T> = Vec::with_capacity(list.len());
	for e in list.iter() {
		if !result.contains(e) {
			result.push(e.clone());
		}
	}
	JList::from(result)
}

/// Java `public static <T> List<T> concat(T first, T[] values)`.
pub fn concat<T: Clone>(first: T, values: &[T]) -> JList<T> {
	let mut list: JList<T> = JList::with_capacity(1 + values.len());
	list.add(first);
	list.add_all(values.iter().cloned());
	list
}

/// Replace old element to new one.
/// Support null and empty immutable list (created by Collections.emptyList())
///
/// Java `public static <T> List<T> safeReplace(List<T> list, T oldObj, T newObj)`.
pub fn safe_replace<T: PartialEq>(mut list: JList<T>, old_obj: &T, new_obj: T) -> JList<T> {
	// JAVA: list == null unreachable — callers (InlineMethods) pass non-null useIn/useInMth lists.
	if list.is_empty() {
		// immutable empty list
		let mut new_list: JList<T> = JList::with_capacity(1);
		new_list.add(new_obj);
		return new_list;
	}
	let idx = list.iter().position(|e| e == old_obj);
	if let Some(idx) = idx {
		list.set(idx, new_obj);
	} else {
		list.add(new_obj);
	}
	list
}

/// Java `public static <T> void safeRemove(List<T> list, T obj)`.
pub fn safe_remove<T: PartialEq>(list: &mut JList<T>, obj: &T) {
	// JAVA: list != null always true — caller (ProcessAnonymous) passes the non-null useIn list.
	if !list.is_empty() {
		list.remove_first(|e| e == obj);
	}
}

/// Java `public static <T> List<T> safeRemoveAndTrim(List<T> list, T obj)`.
pub fn safe_remove_and_trim<T: PartialEq>(mut list: JList<T>, obj: &T) -> JList<T> {
	// JAVA: list == null unreachable — caller (ClassNode.removeDependency) passes the non-null
	// dependencies list.
	if list.is_empty() {
		return list;
	}
	if list.remove_first(|e| e == obj) {
		if list.is_empty() {
			return JList::empty_list();
		}
	}
	list
}

/// Java `public static <T> List<T> safeAdd(List<T> list, T obj)`.
pub fn safe_add<T>(mut list: JList<T>, obj: T) -> JList<T> {
	// JAVA: list == null unreachable — callers (FieldNode, ClassNode, ProcessAnonymous) pass
	// non-null useIn/dependencies/codegenDeps lists.
	if list.is_empty() {
		let mut new_list: JList<T> = JList::with_capacity(1);
		new_list.add(obj);
		return new_list;
	}
	list.add(obj);
	list
}

/// Java `public static <T> List<T> filter(Collection<T> list, Predicate<T> filter)`.
pub fn filter<'a, T: Clone + 'a>(list: impl IntoIterator<Item = &'a T>, mut filter: impl FnMut(&T) -> bool) -> JList<T> {
	let mut iter = list.into_iter().peekable();
	// JAVA: list == null unreachable — no Java caller passes null; only the isEmpty() case remains.
	if iter.peek().is_none() {
		return JList::empty_list();
	}
	let mut result: JList<T> = JList::new();
	for element in iter {
		if filter(element) {
			result.add(element.clone());
		}
	}
	result
}

/// Search exactly one element in list by filter
///
/// Returns null if found not exactly one element (zero or more than one)
///
/// Java `@Nullable public static <T> T filterOnlyOne(List<T> list, Predicate<T> filter)`.
pub fn filter_only_one<T: Clone>(list: &[T], mut filter: impl FnMut(&T) -> bool) -> Option<T> {
	// JAVA: list == null unreachable — no Java caller passes null; only the isEmpty() case remains.
	if list.is_empty() {
		return None;
	}
	let mut found: Option<&T> = None;
	for element in list.iter() {
		if filter(element) {
			if found.is_some() {
				// found second
				return None;
			}
			found = Some(element);
		}
	}
	found.cloned()
}

/// Java `public static <T> boolean allMatch(Collection<T> list, Predicate<T> test)`.
pub fn all_match<'a, T: 'a>(list: impl IntoIterator<Item = &'a T>, mut test: impl FnMut(&T) -> bool) -> bool {
	let mut iter = list.into_iter().peekable();
	// JAVA: list == null unreachable — no Java caller passes null; only the isEmpty() case remains.
	if iter.peek().is_none() {
		return false;
	}
	for element in iter {
		if !test(element) {
			return false;
		}
	}
	true
}

/// Java `public static <T> boolean noneMatch(Collection<T> list, Predicate<T> test)`.
pub fn none_match<'a, T: 'a>(list: impl IntoIterator<Item = &'a T>, test: impl FnMut(&T) -> bool) -> bool {
	!any_match(list, test)
}

/// Java `public static <T> boolean anyMatch(Collection<T> list, Predicate<T> test)`.
pub fn any_match<'a, T: 'a>(list: impl IntoIterator<Item = &'a T>, mut test: impl FnMut(&T) -> bool) -> bool {
	let mut iter = list.into_iter().peekable();
	// JAVA: list == null unreachable — no Java caller passes null; only the isEmpty() case remains.
	if iter.peek().is_none() {
		return false;
	}
	for element in iter {
		if test(element) {
			return true;
		}
	}
	false
}

/// Java `public static <T> List<T> enumerationToList(Enumeration<T> enumeration)`.
/// `Enumeration` → any iterator; `null` → `None`.
pub fn enumeration_to_list<T, I: Iterator<Item = T>>(enumeration: Option<I>) -> JList<T> {
	// JAVA: `enumeration == Collections.emptyEnumeration()` (identity with the JDK singleton) has
	// no counterpart for a generic iterator; such an enumeration takes the loop below and yields a
	// mutable empty list instead of the immutable `emptyList()`.
	let enumeration = match enumeration {
		None => return JList::empty_list(),
		Some(enumeration) => enumeration,
	};
	let mut list: JList<T> = JList::new();
	for e in enumeration {
		list.add(e);
	}
	list
}
