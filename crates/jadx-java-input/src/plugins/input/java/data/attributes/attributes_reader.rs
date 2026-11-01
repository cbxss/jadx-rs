// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/AttributesReader.java

use std::sync::{Mutex, Weak};

use jadx_java::java::exceptions::{java_try, JResult, EXCEPTION};
use jadx_java::java::util::HashMap;
use jadx_java::java::JStr;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::java_attr_storage::JavaAttrStorage;
use crate::plugins::input::java::data::attributes::java_attr_type::JavaAttrType;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::{JavaClassData, JavaClassDataInner};

/// Java `public class AttributesReader`.
///
/// `clsData` is the owning `JavaClassData` (built in its constructor with `this`): a weak
/// back-reference (PORTING.md resolved question 13b). `constPool` is the same object as
/// `clsData.getConstPoolReader()` (Java passes `this.constPoolReader`), so it is read through the
/// owner. `attrCache` is mutated from `&self` methods (behind a lock, never held across calls).
pub struct AttributesReader {
	cls_data: Weak<JavaClassDataInner>,
	attr_cache: Mutex<HashMap<i32, JavaAttrType>>,
}

impl AttributesReader {
	/// Java `public AttributesReader(JavaClassData clsData, ConstPoolReader constPoolReader)`.
	pub fn new(cls_data: Weak<JavaClassDataInner>) -> AttributesReader {
		AttributesReader { cls_data, attr_cache: Mutex::new(HashMap::with_capacity(JavaAttrType::size() as usize)) }
	}

	fn cls_data(&self) -> JavaClassData {
		JavaClassData::from_weak(&self.cls_data)
	}

	/// Java `public JavaAttrStorage loadAll(DataReader reader)`.
	pub fn load_all(&self, reader: &DataReader) -> JavaAttrStorage {
		// JAVA: LOAD_ALL = type -> true
		self.load_attributes(reader, &|_type| true)
	}

	/// Java `public JavaAttrStorage loadMulti(DataReader reader, Set<JavaAttrType<?>> types)`.
	pub fn load_multi(&self, reader: &DataReader, types: &[JavaAttrType]) -> JavaAttrStorage {
		self.load_attributes(reader, &|t| types.contains(&t))
	}

	/// Load attributes into storage
	///
	/// `reader` - reader pos should be set to attributes section start
	/// `condition` - check if attribute should be parsed and added to storage
	fn load_attributes(&self, reader: &DataReader, condition: &dyn Fn(JavaAttrType) -> bool) -> JavaAttrStorage {
		let count = reader.read_u2();
		if count == 0 {
			return JavaAttrStorage::empty();
		}
		let mut storage = JavaAttrStorage::new();
		for _ in 0..count {
			let name_idx = reader.read_u2();
			let len = reader.read_u4();
			let end = reader.get_offset().wrapping_add(len);
			let r = java_try(|| {
				let attr_type = self.resolve_attr_reader(name_idx);
				if let Some(attr_type) = attr_type {
					if condition(attr_type) {
						let attr_reader = attr_type.get_reader();
						if let Some(attr_reader) = attr_reader {
							let attr_value = attr_reader.read(&self.cls_data(), reader);
							if let Some(attr_value) = attr_value {
								storage.add(attr_type, attr_value);
							}
						}
					}
				}
				Ok(())
			});
			match r {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					let name = self.cls_data().get_const_pool_reader().get_utf8(name_idx);
					tracing::error!(error = %e, "Failed to parse attribute: {}", jadx_java::java::jstr::value_of_nullable(name.as_ref()));
				}
				Err(e) => {
					// finally
					reader.abs_pos(end);
					let _: JResult<()> = e.rethrow();
				}
			}
			// finally
			reader.abs_pos(end);
		}
		storage
	}

	/// Java `public <T extends IJavaAttribute> @Nullable T loadOne(DataReader reader, JavaAttrType<T> type)`.
	/// The typed cast `(T)` is done by the caller.
	pub fn load_one(&self, reader: &DataReader, type_: JavaAttrType) -> Option<IJavaAttribute> {
		let count = reader.read_u2();
		for _ in 0..count {
			let name_idx = reader.read_u2();
			let len = reader.read_u4();
			let end = reader.get_offset().wrapping_add(len);
			let r = java_try(|| {
				let attr_type = self.resolve_attr_reader(name_idx);
				if attr_type == Some(type_) {
					let attr_reader = type_.get_reader().expect("NPE: JavaAttrType.getReader()");
					return Ok(Some(attr_reader.read(&self.cls_data(), reader)));
				}
				Ok(None)
			});
			match r {
				Ok(Some(v)) => {
					// finally
					reader.abs_pos(end);
					return v;
				}
				Ok(None) => {}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					let name = self.cls_data().get_const_pool_reader().get_utf8(name_idx);
					tracing::error!(error = %e, "Failed to parse attribute: {}", jadx_java::java::jstr::value_of_nullable(name.as_ref()));
				}
				Err(e) => {
					// finally
					reader.abs_pos(end);
					let _: JResult<()> = e.rethrow();
				}
			}
			// finally
			reader.abs_pos(end);
		}
		None
	}

	/// Java `private JavaAttrType<?> resolveAttrReader(int nameIdx)`.
	///
	/// `attrCache.computeIfAbsent(nameIdx, ..)`: a null result (unknown attribute) records no
	/// mapping, so the lookup (and the warning) repeats next time, as in Java.
	fn resolve_attr_reader(&self, name_idx: i32) -> Option<JavaAttrType> {
		{
			let cache = self.attr_cache.lock().expect("attrCache lock");
			if let Some(t) = cache.get(&name_idx) {
				return Some(*t);
			}
		}
		let attr_name = self.cls_data().get_const_pool_reader().get_utf8(name_idx);
		let attr_type = attr_name.as_ref().and_then(JavaAttrType::by_name);
		match attr_type {
			None => {
				tracing::warn!(
					"Unknown java class attribute type: {}",
					jadx_java::java::jstr::value_of_nullable(attr_name.as_ref())
				);
				None
			}
			Some(attr_type) => {
				self.attr_cache.lock().expect("attrCache lock").insert(name_idx, attr_type);
				Some(attr_type)
			}
		}
	}
}
