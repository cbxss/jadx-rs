// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/AttributesReader.java

use std::cell::RefCell;

use jadx_core::core::utils::utils::get_stack_trace_throwable;
use jadx_java::java::exceptions::{java_try, throw, EXCEPTION};
use jadx_java::java::jstr;
use jadx_java::java::util::HashMap;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use super::i_java_attribute::IJavaAttribute;
use super::java_attr_storage::{self, JavaAttrStorage};
use super::java_attr_type::JavaAttrType;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `JavaAttrType<?>`: the type argument is erased; a resolved type is one of the static
/// `JavaAttrType` instances (`JavaAttrType.byName`).
type AnyAttrType = &'static JavaAttrType<dyn IJavaAttribute>;

/// Java `private static final Predicate<JavaAttrType<?>> LOAD_ALL = type -> true;`
fn load_all_predicate(_type: &JavaAttrType<dyn IJavaAttribute>) -> bool {
	true
}

/// Java `public class AttributesReader`.
///
/// TYPES.tsv: kind `value`, equality `identity`.
// JAVA: fields `clsData` and `constPool` are back-references: `JavaClassData` owns this reader
// (OWNERSHIP.tsv `JavaClassData.attributesReader` owned) and builds it with
// `new AttributesReader(this, this.constPoolReader)` inside its own constructor; `constPool` is
// `clsData`'s own `constPoolReader`. So they are not stored: every load method takes `cls_data`
// (the object Java stored) and reads `constPool` as `cls_data.get_const_pool_reader()`.
pub struct AttributesReader {
	// JAVA: `Map<Integer, JavaAttrType<?>> attrCache` is filled lazily from the load methods
	// (Java mutates it through the shared reference) → `RefCell`; no borrow is held across a call.
	attr_cache: RefCell<HashMap<i32, AnyAttrType>>,
}

impl AttributesReader {
	/// Java `public AttributesReader(JavaClassData clsData, ConstPoolReader constPoolReader)`.
	// JAVA: both arguments are the back-references described on the struct; callers pass
	// `cls_data` to each load method instead.
	pub fn new() -> AttributesReader {
		// JAVA: `JavaAttrType.size()` is a static of the generic class; the type argument is irrelevant.
		let size = JavaAttrType::<dyn IJavaAttribute>::size();
		AttributesReader { attr_cache: RefCell::new(HashMap::with_capacity(size as usize)) }
	}

	/// Java `public JavaAttrStorage loadAll(DataReader reader)`.
	pub fn load_all(&self, cls_data: &JavaClassData, reader: &mut DataReader) -> JavaAttrStorage {
		self.load_attributes(cls_data, reader, &load_all_predicate)
	}

	/// Java `public JavaAttrStorage loadMulti(DataReader reader, Set<JavaAttrType<?>> types)`.
	// JAVA: the set is only used for `types::contains` (`JavaAttrType.equals` compares ids; the
	// caller passes a `Set.of(..)` constant) → lookup-only slice.
	pub fn load_multi(
		&self,
		cls_data: &JavaClassData,
		reader: &mut DataReader,
		types: &[&JavaAttrType<dyn IJavaAttribute>],
	) -> JavaAttrStorage {
		self.load_attributes(cls_data, reader, &|type_: &JavaAttrType<dyn IJavaAttribute>| {
			types.iter().any(|t| t.get_id() == type_.get_id())
		})
	}

	/// Load attributes into storage
	///
	/// `reader` - reader pos should be set to attributes section start
	/// `condition` - check if attribute should be parsed and added to storage
	fn load_attributes(
		&self,
		cls_data: &JavaClassData,
		reader: &mut DataReader,
		condition: &dyn Fn(&JavaAttrType<dyn IJavaAttribute>) -> bool,
	) -> JavaAttrStorage {
		let count = reader.read_u2();
		if count == 0 {
			// JAVA: `return JavaAttrStorage.EMPTY;`
			return java_attr_storage::empty();
		}
		let mut storage = JavaAttrStorage::new();
		let mut i = 0;
		while i < count {
			let name_idx = reader.read_u2();
			let len = reader.read_u4();
			let end = reader.get_offset().wrapping_add(len);
			let result = java_try(|| {
				let attr_type = self.resolve_attr_reader(cls_data, name_idx);
				if let Some(attr_type) = attr_type {
					if condition(attr_type) {
						if let Some(attr_reader) = attr_type.get_reader() {
							let attr_value = attr_reader.read(cls_data, reader);
							// JAVA: `if (attrValue != null)` unreachable — `IJavaAttributeReader.read`
							// never returns null (non-optional in its Rust signature).
							storage.add(attr_type, attr_value);
						}
					}
				}
				Ok(())
			});
			if let Err(e) = result {
				if !e.is_instance_of(&EXCEPTION) {
					// JAVA: catch (Exception e) only: other throwables propagate after `finally`.
					reader.abs_pos(end);
					throw(e);
				}
				let name = cls_data.get_const_pool_reader().get_utf8(name_idx);
				tracing::error!(
					"Failed to parse attribute: {}\n{}",
					jstr::value_of_nullable(name.as_ref()),
					get_stack_trace_throwable(&e)
				);
			}
			// JAVA: finally { reader.absPos(end); }
			reader.abs_pos(end);
			i += 1;
		}
		storage
	}

	/// Java `public <T extends IJavaAttribute> @Nullable T loadOne(DataReader reader, JavaAttrType<T> type)`.
	pub fn load_one<T: IJavaAttribute>(
		&self,
		cls_data: &JavaClassData,
		reader: &mut DataReader,
		type_: &JavaAttrType<T>,
	) -> Option<Shared<T>> {
		let count = reader.read_u2();
		let mut i = 0;
		while i < count {
			let name_idx = reader.read_u2();
			let len = reader.read_u4();
			let end = reader.get_offset().wrapping_add(len);
			let result = java_try(|| {
				let attr_type = self.resolve_attr_reader(cls_data, name_idx);
				// JAVA: `attrType == type`: every JavaAttrType is a unique static instance with a
				// unique id, so reference identity == id equality (a null attrType never matches).
				if let Some(attr_type) = attr_type {
					if attr_type.get_id() == type_.get_id() {
						// JAVA: `attrType.getReader()` is null for ignored types → NPE (caught below).
						let attr_reader = attr_type.get_reader().expect("NPE: attrType.getReader()");
						let value = attr_reader.read(cls_data, reader);
						// JAVA: unchecked cast `(T)` (PORTING.md resolved question 10).
						let value = value
							.downcast::<T>(|a| a as &dyn std::any::Any)
							.expect("ClassCastException: AttributesReader.loadOne attribute type mismatch");
						return Ok(Some(value));
					}
				}
				Ok(None)
			});
			match result {
				Ok(Some(value)) => {
					// JAVA: finally { reader.absPos(end); } runs before the return completes.
					reader.abs_pos(end);
					return Some(value);
				}
				Ok(None) => {}
				Err(e) => {
					if !e.is_instance_of(&EXCEPTION) {
						// JAVA: catch (Exception e) only: other throwables propagate after `finally`.
						reader.abs_pos(end);
						throw(e);
					}
					let name = cls_data.get_const_pool_reader().get_utf8(name_idx);
					tracing::error!(
						"Failed to parse attribute: {}\n{}",
						jstr::value_of_nullable(name.as_ref()),
						get_stack_trace_throwable(&e)
					);
				}
			}
			// JAVA: finally { reader.absPos(end); }
			reader.abs_pos(end);
			i += 1;
		}
		None
	}

	/// Java `private JavaAttrType<?> resolveAttrReader(int nameIdx)`.
	fn resolve_attr_reader(&self, cls_data: &JavaClassData, name_idx: i32) -> Option<AnyAttrType> {
		// JAVA: `attrCache.computeIfAbsent(nameIdx, idx -> ..)`: a null result is not stored, so
		// unknown names are resolved (and warned about) again on every lookup. The cache borrow is
		// released before the mapping function runs.
		let cached = self.attr_cache.borrow().get(&name_idx).copied();
		if let Some(attr_type) = cached {
			return Some(attr_type);
		}
		let idx = name_idx;
		let attr_name: Option<JStr> = cls_data.get_const_pool_reader().get_utf8(idx);
		// JAVA: `JavaAttrType.byName(null)` → `NAME_TO_TYPE_MAP.get(null)` returns null.
		let attr_type: Option<AnyAttrType> = match &attr_name {
			Some(name) => JavaAttrType::<dyn IJavaAttribute>::by_name(name),
			None => None,
		};
		let Some(attr_type) = attr_type else {
			tracing::warn!("Unknown java class attribute type: {}", jstr::value_of_nullable(attr_name.as_ref()));
			return None;
		};
		self.attr_cache.borrow_mut().insert(name_idx, attr_type);
		Some(attr_type)
	}
}

impl Default for AttributesReader {
	fn default() -> Self {
		AttributesReader::new()
	}
}
