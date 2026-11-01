// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/JavaAttrStorage.java

use std::sync::LazyLock;

use jadx_java::java::{JStr, JStrBuilder};
use jadx_java::shared::Shared;

use super::i_java_attribute::IJavaAttribute;
use super::java_attr_type::JavaAttrType;

/// Java `public class JavaAttrStorage`: parsed class-file attributes indexed by `JavaAttrType` id.
///
/// TYPES.tsv: equality `identity`, ownership `value` (fields hold `Option<JavaAttrStorage>`).
#[derive(Clone)]
pub struct JavaAttrStorage {
	// JAVA: `IJavaAttribute[] map = new IJavaAttribute[JavaAttrType.size()]`; array slots start as
	// null, so each element is `Option<Shared<dyn IJavaAttribute>>` (IJavaAttribute is an
	// identity interface with an empty Rust column → `Shared<dyn ..>`, PORTING.md resolved question 9).
	map: Box<[Option<Shared<dyn IJavaAttribute>>]>,
}

/// Java `public static final JavaAttrStorage EMPTY = new JavaAttrStorage();`
///
/// `IJavaAttribute: Send + Sync`, so the `Shared<dyn IJavaAttribute>` slots are `Sync` →
/// `LazyLock` (PORTING.md static-constant row).
pub static EMPTY: LazyLock<JavaAttrStorage> = LazyLock::new(JavaAttrStorage::new);

/// The Java constant `JavaAttrStorage.EMPTY`.
// JAVA: Java hands out the one EMPTY instance; the storage is a value type here (OWNERSHIP.tsv), so
// callers get a clone of it. EMPTY is never mutated (`AttributesReader` returns it only when the
// attribute count is 0) and its identity is never compared, so the copy is observably the same.
pub fn empty() -> JavaAttrStorage {
	EMPTY.clone()
}

impl JavaAttrStorage {
	/// Java `new JavaAttrStorage()` (implicit constructor running the field initializer).
	pub fn new() -> JavaAttrStorage {
		// JAVA: `JavaAttrType.size()` is a static of the generic class `JavaAttrType<T>`; the type
		// argument is irrelevant to the static call.
		let size = JavaAttrType::<dyn IJavaAttribute>::size();
		JavaAttrStorage { map: vec![None; size as usize].into_boxed_slice() }
	}

	/// Java `public void add(JavaAttrType<?> type, IJavaAttribute value)`.
	pub fn add<T: ?Sized>(&mut self, type_: &JavaAttrType<T>, value: Shared<dyn IJavaAttribute>) {
		self.map[type_.get_id() as usize] = Some(value);
	}

	/// Java `@Nullable public <A extends IJavaAttribute> A get(JavaAttrType<A> type)`.
	pub fn get<A: IJavaAttribute>(&self, type_: &JavaAttrType<A>) -> Option<Shared<A>> {
		// JAVA: unchecked cast `(A) map[type.getId()]` (PORTING.md resolved question 10).
		self.map[type_.get_id() as usize].as_ref().map(|attr| {
			attr.downcast::<A>(|a| a as &dyn std::any::Any)
				.expect("ClassCastException: JavaAttrStorage.get attribute type mismatch")
		})
	}

	/// Java `public int size()`: number of non-null slots.
	pub fn size(&self) -> i32 {
		let mut size = 0;
		for attr in self.map.iter() {
			if attr.is_some() {
				size += 1;
			}
		}
		size
	}

	/// Java `public String toString()`: `"AttributesStorage{size=" + size() + '}'`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("AttributesStorage{size=");
		sb.append_str(&self.size().to_string());
		sb.append_char(b'}' as u16);
		sb.build()
	}
}

impl Default for JavaAttrStorage {
	fn default() -> Self {
		JavaAttrStorage::new()
	}
}
