// Ported from jadx-core/src/main/java/jadx/core/utils/ImmutableList.java

use crate::ir::context::{Ctx, JavaToString};
use crate::java::exceptions::{throw, NO_SUCH_ELEMENT_EXCEPTION, UNSUPPORTED_OPERATION_EXCEPTION};
use crate::java::hash::list_hash;
use crate::java::{JList, JStr, JStrBuilder, JavaHash, JavaThrowable};

/// Simple immutable list implementation
/// Warning: some methods not implemented!
#[derive(Clone, Debug)]
pub struct ImmutableList<E> {
	arr: Box<[E]>,
}

fn unsupported() -> ! {
	throw(JavaThrowable::without_message(&UNSUPPORTED_OPERATION_EXCEPTION))
}

impl<E> ImmutableList<E> {
	/// `ImmutableList(Collection<E> col)`: `this((E[]) Objects.requireNonNull(col).toArray())`.
	/// Takes ownership of the collection's elements (`toArray` copies them in Java).
	pub fn new_collection(col: impl IntoIterator<Item = E>) -> ImmutableList<E> {
		// JAVA: Objects.requireNonNull(col) unreachable — col is a non-null owned value
		ImmutableList::new_e_arr(col.into_iter().collect::<Vec<E>>().into_boxed_slice())
	}

	pub fn new_e_arr(arr: Box<[E]>) -> ImmutableList<E> {
		// JAVA: Objects.requireNonNull(arr) unreachable — OWNERSHIP.tsv ImmutableList.arr non-null
		ImmutableList { arr }
	}

	pub fn size(&self) -> i32 {
		self.arr.len() as i32
	}

	pub fn is_empty(&self) -> bool {
		self.arr.len() == 0
	}

	pub fn get(&self, index: i32) -> &E {
		&self.arr[index as usize]
	}

	pub fn index_of(&self, o: &E) -> i32
	where
		E: PartialEq,
	{
		let len = self.arr.len();
		for i in 0..len {
			let e = &self.arr[i];
			if e == o {
				return i as i32;
			}
		}
		-1
	}

	pub fn last_index_of(&self, o: &E) -> i32
	where
		E: PartialEq,
	{
		let mut i = self.arr.len() as i32 - 1;
		while i >= 0 {
			let e = &self.arr[i as usize];
			if e == o {
				return i;
			}
			i -= 1;
		}
		-1
	}

	pub fn contains(&self, o: &E) -> bool
	where
		E: PartialEq,
	{
		self.index_of(o) != -1
	}

	pub fn contains_all(&self, c: &[E]) -> bool
	where
		E: PartialEq,
	{
		for obj in c {
			if !self.contains(obj) {
				return false;
			}
		}
		true
	}

	pub fn iterator(&self) -> ImmutableListItr<'_, E> {
		ImmutableListItr { arr: &self.arr, len: self.arr.len() as i32, index: 0 }
	}

	pub fn for_each(&self, mut action: impl FnMut(&E)) {
		for e in self.arr.iter() {
			action(e);
		}
	}

	pub fn to_array(&self) -> Box<[E]>
	where
		E: Clone,
	{
		self.arr.clone()
	}

	/// `<T> T[] toArray(T[] a)`: Java ignores `a` and copies the backing array.
	pub fn to_array_t_arr(&self, _a: &[E]) -> Box<[E]>
	where
		E: Clone,
	{
		self.arr.clone()
	}

	pub fn add_e(&mut self, _e: E) -> bool {
		unsupported()
	}

	pub fn remove_object(&mut self, _o: &E) -> bool {
		unsupported()
	}

	pub fn add_all_collection(&mut self, _c: impl IntoIterator<Item = E>) -> bool {
		unsupported()
	}

	pub fn add_all_int_collection(&mut self, _index: i32, _c: impl IntoIterator<Item = E>) -> bool {
		unsupported()
	}

	pub fn remove_all(&mut self, _c: &[E]) -> bool {
		unsupported()
	}

	pub fn retain_all(&mut self, _c: &[E]) -> bool {
		unsupported()
	}

	pub fn replace_all(&mut self, _operator: impl FnMut(&E) -> E) {
		unsupported()
	}

	pub fn sort(&mut self, _c: impl FnMut(&E, &E) -> std::cmp::Ordering) {
		unsupported()
	}

	pub fn remove_if(&mut self, _filter: impl FnMut(&E) -> bool) -> bool {
		unsupported()
	}

	pub fn clear(&mut self) {
		unsupported()
	}

	pub fn set(&mut self, _index: i32, _element: E) -> E {
		unsupported()
	}

	pub fn add_int_e(&mut self, _index: i32, _element: E) {
		unsupported()
	}

	pub fn remove_int(&mut self, _index: i32) -> E {
		unsupported()
	}

	pub fn list_iterator(&self) -> ImmutableListItr<'_, E> {
		unsupported()
	}

	pub fn list_iterator_int(&self, _index: i32) -> ImmutableListItr<'_, E> {
		unsupported()
	}

	pub fn sub_list(&self, _from_index: i32, _to_index: i32) -> JList<E> {
		unsupported()
	}
}

/// `equals(Object o)`: `this == o` / `o instanceof ImmutableList` branch (`Arrays.equals`).
impl<E: PartialEq> PartialEq for ImmutableList<E> {
	fn eq(&self, other: &Self) -> bool {
		if std::ptr::eq(self, other) {
			return true;
		}
		self.arr[..] == other.arr[..]
	}
}

impl<E: Eq> Eq for ImmutableList<E> {}

/// `equals(Object o)`: `o instanceof List` branch.
impl<E: PartialEq> PartialEq<JList<E>> for ImmutableList<E> {
	fn eq(&self, other: &JList<E>) -> bool {
		let size = self.size();
		if size != other.len() as i32 {
			return false;
		}
		for i in 0..size as usize {
			let e1 = &self.arr[i];
			let e2 = &other[i];
			if e1 != e2 {
				return false;
			}
		}
		true
	}
}

/// `equals(Object o)` seen from the other side: `ArrayList.equals(immutableList)`
/// (`AbstractList.equals`, element by element) is true for the same elements in order.
impl<E: PartialEq> PartialEq<ImmutableList<E>> for JList<E> {
	fn eq(&self, other: &ImmutableList<E>) -> bool {
		other == self
	}
}

/// `hashCode()`: `Arrays.hashCode(arr)`.
impl<E: JavaHash> JavaHash for ImmutableList<E> {
	fn java_hash(&self) -> i32 {
		list_hash(&self.arr)
	}
}

impl<E> ImmutableList<E> {
	/// `toString()`: `"ImmutableList{" + Arrays.toString(arr) + '}'`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr
	where
		E: JavaToString,
	{
		let mut sb = JStrBuilder::new();
		sb.append_str("ImmutableList{");
		// Arrays.toString(arr)
		sb.append_char(b'[' as u16);
		for (i, e) in self.arr.iter().enumerate() {
			if i != 0 {
				sb.append_str(", ");
			}
			sb.append(&e.java_to_string(cx));
		}
		sb.append_char(b']' as u16);
		sb.append_char(b'}' as u16);
		sb.build()
	}
}

impl<E: JavaToString> JavaToString for ImmutableList<E> {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

impl<E> std::ops::Deref for ImmutableList<E> {
	type Target = [E];
	fn deref(&self) -> &[E] {
		&self.arr
	}
}

/// `Utils.lockList` returns the `ImmutableList` as a `List<T>`: an unmodifiable `JList`
/// (mutators throw UOE like here). Its `toString` is `[..]`, not `ImmutableList{[..]}`.
impl<E> From<ImmutableList<E>> for JList<E> {
	fn from(list: ImmutableList<E>) -> JList<E> {
		JList::unmodifiable(list.arr.into_vec())
	}
}

impl<E> ImmutableList<E> {
	/// Move the elements out (consumes the list), like `JList::into_items`.
	pub fn into_items(self) -> Vec<E> {
		self.arr.into_vec()
	}
}

impl<'a, E> IntoIterator for &'a ImmutableList<E> {
	type Item = &'a E;
	type IntoIter = ImmutableListItr<'a, E>;
	fn into_iter(self) -> ImmutableListItr<'a, E> {
		self.iterator()
	}
}

/// The anonymous `Iterator<E>` returned by `iterator()`.
pub struct ImmutableListItr<'a, E> {
	arr: &'a [E],
	len: i32,
	index: i32,
}

impl<'a, E> ImmutableListItr<'a, E> {
	pub fn has_next(&self) -> bool {
		self.index < self.len
	}

	pub fn next(&mut self) -> &'a E {
		let i = self.index;
		self.index = self.index.wrapping_add(1);
		match self.arr.get(i as usize).filter(|_| i >= 0) {
			Some(e) => e,
			None => {
				// catch (IndexOutOfBoundsException e) -> NoSuchElementException(e.getMessage())
				throw(JavaThrowable::new(
					&NO_SUCH_ELEMENT_EXCEPTION,
					format!("Index {} out of bounds for length {}", i, self.arr.len()),
				))
			}
		}
	}
}

impl<'a, E> Iterator for ImmutableListItr<'a, E> {
	type Item = &'a E;
	fn next(&mut self) -> Option<&'a E> {
		if self.has_next() {
			Some(ImmutableListItr::next(self))
		} else {
			None
		}
	}
}
