// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/JavaAttrStorage.java

use jadx_java::java::JStr;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::java_attr_type::JavaAttrType;

/// Java `public class JavaAttrStorage`.
pub struct JavaAttrStorage {
	map: Vec<Option<IJavaAttribute>>,
}

impl JavaAttrStorage {
	/// Java implicit `public JavaAttrStorage()`:
	/// `map = new IJavaAttribute[JavaAttrType.size()]`.
	pub fn new() -> JavaAttrStorage {
		let size = JavaAttrType::size() as usize;
		let mut map = Vec::with_capacity(size);
		map.resize_with(size, || None);
		JavaAttrStorage { map }
	}

	/// Java `public static final JavaAttrStorage EMPTY`. Java never adds to it (only freshly
	/// created storages get `add`), so a fresh empty storage is observably the same
	/// (PORTING.md resolved question 5).
	pub fn empty() -> JavaAttrStorage {
		JavaAttrStorage::new()
	}

	/// Java `public void add(JavaAttrType<?> type, IJavaAttribute value)`.
	pub fn add(&mut self, type_: JavaAttrType, value: IJavaAttribute) {
		self.map[type_.get_id() as usize] = Some(value);
	}

	/// Java `public <A extends IJavaAttribute> A get(JavaAttrType<A> type)`.
	/// The typed cast is done by the caller (`match` on the variant).
	pub fn get(&self, type_: JavaAttrType) -> Option<&IJavaAttribute> {
		self.map[type_.get_id() as usize].as_ref()
	}

	/// Mutable twin of `get` (Java callers mutate the returned attribute objects).
	pub fn get_mut(&mut self, type_: JavaAttrType) -> Option<&mut IJavaAttribute> {
		self.map[type_.get_id() as usize].as_mut()
	}

	/// Java `public int size()`.
	pub fn size(&self) -> i32 {
		let mut size = 0;
		for attr in &self.map {
			if attr.is_some() {
				size += 1;
			}
		}
		size
	}

	/// Java `public String toString()`.
	pub fn to_jstring(&self) -> JStr {
		JStr::from(format!("AttributesStorage{{size={}}}", self.size()))
	}
}
