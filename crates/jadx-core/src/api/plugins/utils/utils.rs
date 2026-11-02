// Ported from jadx-core/src/main/java/jadx/api/plugins/utils/Utils.java

//! Java `public class Utils` (static helpers only): every member is a free function.

use std::hash::Hash;

use crate::java::util::{HashSet, LinkedHashSet};
use crate::java::{JList, JStr, JStrBuilder, JavaHash};

/// Java `public static <T> void addToList(Collection<T> list, @Nullable T item)`.
pub fn add_to_list_collection_t<T>(list: &mut JList<T>, item: Option<T>) {
	if let Some(item) = item {
		list.add(item);
	}
}

/// Java `public static <T, I> void addToList(Collection<T> list, @Nullable I item, Function<I, T> map)`.
///
/// `map` may return null in Java (`ConstValueAttr::getValue`), hence `Option<T>`.
pub fn add_to_list_collection_i_function<T, I>(list: &mut JList<T>, item: Option<I>, map: impl FnOnce(I) -> Option<T>) {
	if let Some(item) = item {
		let value: Option<T> = map(item);
		if let Some(value) = value {
			list.add(value);
		}
	}
}

/// Java `public static <T> List<T> concat(List<T> a, List<T> b)`.
///
/// Java returns `a` or `b` itself when the other is empty; here that is a clone of the list
/// (`JList::clone` keeps its mutability kind). Callers checked: AttachTryCatchVisitor.java:98 passes
/// the result to `CatchAttr.build`, which sorts it in place — harmless, the aliased list was itself
/// built (and sorted) by `build`, and `JList::sort_by` on an empty/singleton list is a no-op;
/// JavaAnnotationsAttr.java:72 / JavaParamAnnsAttr.java:61 only store the result.
pub fn concat<T: Clone>(a: &JList<T>, b: &JList<T>) -> JList<T> {
	let a_size = a.len();
	let b_size = b.len();
	if a_size == 0 && b_size == 0 {
		return JList::empty_list();
	}
	if a_size == 0 {
		return b.clone();
	}
	if b_size == 0 {
		return a.clone();
	}
	let mut list: JList<T> = JList::with_capacity(a_size + b_size);
	list.add_all(a.iter().cloned());
	list.add_all(b.iter().cloned());
	list
}

/// Java `public static <T> List<T> concatDistinct(List<T> a, List<T> b)`.
///
/// `LinkedHashSet` keyed by `T`'s Rust `Eq`/`Hash`: only for `T` whose Rust equality is Java's
/// `equals` (`BlockId`: `BlockNode.equals` compares `cid`, 1:1 with the ID). For arena types with
/// value `equals` (`HandlerId`, `ExceptionHandler.equals`) use [`concat_distinct_by`].
///
/// Java returns `a` or `b` itself when the other is empty; here a clone. Aliasing callers:
/// BlockExceptionHandler.java:279 (new `TryCatchBlockAttr` shares the removed outer attr's handlers
/// list) and :295 (`outerTryBlock.setBlocks(..)` may share inner's blocks list when outer's is empty,
/// and `TryCatchBlockAttr.removeBlock`/`clear` mutate it later). `OWNERSHIP.tsv`
/// `TryCatchBlockAttr.blocks/handlers` are `Vec<..>`, so that aliasing is not modelled (reported).
pub fn concat_distinct<T: Clone + Eq + Hash>(a: &JList<T>, b: &JList<T>) -> JList<T> {
	let a_size = a.len();
	let b_size = b.len();
	if a_size == 0 && b_size == 0 {
		return JList::empty_list();
	}
	if a_size == 0 {
		return b.clone();
	}
	if b_size == 0 {
		return a.clone();
	}
	let mut set: LinkedHashSet<T> = LinkedHashSet::with_capacity_and_hasher(a_size + b_size, Default::default());
	for e in a.iter() {
		set.insert(e.clone());
	}
	for e in b.iter() {
		set.insert(e.clone());
	}
	JList::from(set.into_iter().collect::<Vec<T>>())
}

/// Java `public static <T> List<T> concatDistinct(List<T> a, List<T> b)` with Java `equals` given
/// explicitly (`|x, y| ExceptionHandler::java_equals(cx, *x, *y)` for `HandlerId`): same
/// `LinkedHashSet` semantics — insertion order, first occurrence kept (`add` never replaces).
pub fn concat_distinct_by<T: Clone>(a: &JList<T>, b: &JList<T>, mut eq: impl FnMut(&T, &T) -> bool) -> JList<T> {
	let a_size = a.len();
	let b_size = b.len();
	if a_size == 0 && b_size == 0 {
		return JList::empty_list();
	}
	if a_size == 0 {
		return b.clone();
	}
	if b_size == 0 {
		return a.clone();
	}
	let mut set: Vec<T> = Vec::with_capacity(a_size + b_size);
	for e in a.iter().chain(b.iter()) {
		if !set.iter().any(|x| eq(x, e)) {
			set.push(e.clone());
		}
	}
	JList::from(set)
}

/// Java `public static <T> String listToStr(List<T> list)`.
///
/// Every Java caller (DexMethodProto.java:47, DexMethodRef.java:95, JavaMethodProto.java:33) passes
/// a `List<String>` from a cx-free `toString`, so elements are `JStr` (`Objects.toString(String)` is
/// the string itself). `None` = Java null: `OWNERSHIP.tsv` `DexMethodRef.argTypes` is nullable.
pub fn list_to_str(list: Option<&[JStr]>) -> JStr {
	let Some(list) = list else {
		return JStr::from("null");
	};
	if list.is_empty() {
		return JStr::from("");
	}
	if list.len() == 1 {
		return list[0].clone();
	}
	let mut sb = JStrBuilder::new();
	let mut it = list.iter();
	sb.append(it.next().unwrap());
	for e in it {
		sb.append_str(", ").append(e);
	}
	sb.build()
}

/// Java `public static String formatOffset(int offset)`: `String.format("0x%04x", offset)`
/// (`%x` on an `int` prints its two's complement).
pub fn format_offset(offset: i32) -> JStr {
	JStr::from(format!("0x{:04x}", offset as u32))
}

/// Java `@SafeVarargs public static <T> Set<T> constSet(T... arr)`:
/// `Collections.unmodifiableSet(new HashSet<>(Arrays.asList(arr)))`. Unmodifiability is enforced
/// by returning an owned set that callers keep in an immutable static (only Java caller:
/// CommonFileUtils `ZIP_FILE_EXTS`, lookup-only; jadx-gui `JadxTokenMaker` is out of scope).
pub fn const_set<T: JavaHash + Eq>(arr: Vec<T>) -> HashSet<T> {
	// `new HashSet<>(Collection c)` (JDK 19+): `HashMap.newHashMap(Math.max(c.size(), 12))`,
	// i.e. initial capacity `(int) Math.ceil(n / 0.75)`
	let cap = ((std::cmp::max(arr.len(), 12) as f64) / 0.75f64).ceil() as usize;
	let mut set: HashSet<T> = HashSet::with_capacity(cap);
	for e in arr {
		set.add(e);
	}
	set
}
