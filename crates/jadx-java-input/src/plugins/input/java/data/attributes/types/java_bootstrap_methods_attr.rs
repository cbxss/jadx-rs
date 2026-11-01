// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/JavaBootstrapMethodsAttr.java

use jadx_java::shared::Shared;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::attributes::types::data::raw_bootstrap_method::RawBootstrapMethod;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class JavaBootstrapMethodsAttr implements IJavaAttribute`.
///
/// TYPES.tsv: kind `value`, equality `identity` (no `PartialEq` derive).
/// OWNERSHIP.tsv: `list: List<RawBootstrapMethod>` (final) -> `Vec<RawBootstrapMethod>`.
#[derive(Debug)]
pub struct JavaBootstrapMethodsAttr {
	list: Vec<RawBootstrapMethod>,
}

impl JavaBootstrapMethodsAttr {
	/// Java `public JavaBootstrapMethodsAttr(List<RawBootstrapMethod> list)`.
	pub fn new(list: Vec<RawBootstrapMethod>) -> Self {
		Self { list }
	}

	/// Java `public List<RawBootstrapMethod> getList()`.
	// JAVA: returns the internal list; callers only read it -> borrowed slice view.
	pub fn get_list(&self) -> &[RawBootstrapMethod] {
		&self.list
	}

	/// Java `public static IJavaAttributeReader reader()`.
	// JAVA: returns a capture-free lambda `(clsData, reader) -> { .. }`; here a closure covered by
	// the blanket `IJavaAttributeReader` impl over `Fn` (as `LineNumberTableAttr::reader()`), so it
	// is `Send + Sync + 'static` for the static `JavaAttrType` table.
	pub fn reader() -> impl IJavaAttributeReader + Send + Sync + 'static {
		|_cls_data: &JavaClassData, reader: &mut DataReader| -> Shared<dyn IJavaAttribute> {
			let len = reader.read_u2();
			// JAVA: `new ArrayList<>(len)`: `len` comes from readU2 (0..=0xFFFF), never negative.
			let mut list: Vec<RawBootstrapMethod> = Vec::with_capacity(len as usize);
			for _i in 0..len {
				let method_handle_idx = reader.read_u2();
				let args_count = reader.read_u2();
				// JAVA: `new int[argsCount]` filled in order by readU2.
				let mut args: Vec<i32> = Vec::with_capacity(args_count as usize);
				for _j in 0..args_count {
					args.push(reader.read_u2());
				}
				list.push(RawBootstrapMethod::new(method_handle_idx, args.into_boxed_slice()));
			}
			Shared::new(JavaBootstrapMethodsAttr::new(list)).upcast(|a| a as _)
		}
	}
}

impl IJavaAttribute for JavaBootstrapMethodsAttr {}
