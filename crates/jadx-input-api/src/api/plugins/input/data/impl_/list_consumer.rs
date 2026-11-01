// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/impl/ListConsumer.java

use jadx_java::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION;
use jadx_java::java::JList;

use crate::api::plugins::input::data::i_seq_consumer::ISeqConsumer;

/// Java `public class ListConsumer<T, R> implements ISeqConsumer<T>`.
///
/// Collects converted elements into a list. Fields (OWNERSHIP.tsv):
/// - `convert`: `final Function<T, R>`, never null -> `Box<dyn FnMut(T) -> R + 'a>`.
///   A Java `Function` is not required to be pure and may capture root/unit state that it mutates
///   (`ClassNode` passes `fld -> FieldNode.build(this, fld)`, and `FieldNode.build` interns a
///   `FieldInfo` into `cls.root()`), so `Fn` is too narrow and `'static` is too strict. The struct
///   carries the closure's lifetime `'a`.
/// - `list`: `List<R>`, initially `new ArrayList<>()`, replaced by `init(count)` with
///   `Collections.emptyList()` (count == 0) or `new ArrayList<>(count)`. Per PORTING.md
///   ("ArrayList / List field -> JList<T>") the field is `JList<R>`; OWNERSHIP.tsv lists `Vec<R>`
///   but that would lose the `emptyList()` immutability (`add` throws UnsupportedOperationException).
///   The OWNERSHIP.tsv row needs an `overrides.tsv` entry (not hand-edited here).
pub struct ListConsumer<'a, T, R> {
	convert: Box<dyn FnMut(T) -> R + 'a>,
	list: JList<R>,
}

impl<'a, T, R> ListConsumer<'a, T, R> {
	/// Java `public ListConsumer(Function<T, R> convert)`.
	pub fn new(convert: Box<dyn FnMut(T) -> R + 'a>) -> Self {
		ListConsumer { convert, list: JList::new() }
	}

	/// Java `public List<R> getResult()`: returns the internal list (live view).
	pub fn get_result(&self) -> &JList<R> {
		&self.list
	}

	/// Move-out twin of `getResult()` for callers that keep the list (Java `this.fields =
	/// fieldsConsumer.getResult();`). The consumer is not used after this in Java, so moving the
	/// live list out is the same object the caller would have aliased.
	pub fn into_result(self) -> JList<R> {
		self.list
	}
}

impl<'a, T, R> ISeqConsumer<T> for ListConsumer<'a, T, R> {
	/// Java `public void init(int count)`.
	fn init(&mut self, count: i32) {
		// JAVA: count == 0 ? Collections.emptyList() : new ArrayList<>(count)
		self.list = if count == 0 {
			JList::empty_list()
		} else {
			// JAVA: new ArrayList<>(int initialCapacity) throws for negative capacity
			if count < 0 {
				jadx_java::jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Illegal Capacity: {}", count);
			}
			JList::with_capacity(count as usize)
		};
	}

	/// Java `public void accept(T t)`.
	fn accept(&mut self, t: T) {
		// JAVA: list.add(convert.apply(t))
		self.list.add((self.convert)(t));
	}
}
