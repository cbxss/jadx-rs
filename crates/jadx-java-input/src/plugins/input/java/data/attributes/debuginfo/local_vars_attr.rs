// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/debuginfo/LocalVarsAttr.java

use jadx_java::shared::Shared;

use crate::plugins::input::java::data::attributes::debuginfo::java_local_var::JavaLocalVar;
use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class LocalVarsAttr implements IJavaAttribute`.
///
/// TYPES.tsv: scope `value`, equality `identity` (no `equals`/`hashCode` override, never compared).
/// Field per OWNERSHIP.tsv:1558: `vars` -> `Vec<JavaLocalVar>`, owned here (the only constructor
/// caller, `reader()`, builds a fresh list).
pub struct LocalVarsAttr {
	vars: Vec<JavaLocalVar>,
}

impl LocalVarsAttr {
	/// Java `public LocalVarsAttr(List<JavaLocalVar> vars)`.
	pub fn new(vars: Vec<JavaLocalVar>) -> LocalVarsAttr {
		LocalVarsAttr { vars }
	}

	/// Java `public List<JavaLocalVar> getVars()`: returns the internal list (live view).
	pub fn get_vars(&self) -> &Vec<JavaLocalVar> {
		&self.vars
	}

	/// Java `public static IJavaAttributeReader reader()`.
	///
	/// JAVA: returns a lambda `(clsData, reader) -> { .. }`; here a closure implementing
	/// `IJavaAttributeReader` through its blanket impl over `Fn`. It captures nothing, so it is
	/// `Send + Sync + 'static` and can be bound into the static `JavaAttrType` table.
	pub fn reader() -> impl IJavaAttributeReader + Send + Sync + 'static {
		|cls_data: &JavaClassData, reader: &mut DataReader| -> Shared<dyn IJavaAttribute> {
			let const_pool = cls_data.get_const_pool_reader();
			let count = reader.read_u2();
			// JAVA: `new ArrayList<>(count)`: `count` comes from readU2, so it is in 0..=0xFFFF.
			let mut vars_list: Vec<JavaLocalVar> = Vec::with_capacity(count as usize);
			for _i in 0..count {
				let start_offset = reader.read_u2();
				let length = reader.read_u2();
				// JAVA: int arithmetic; operands are u2 values, so this cannot overflow.
				let end_offset = start_offset + length - 1;
				let name_idx = reader.read_u2();
				let type_idx = reader.read_u2();
				let var_num = reader.read_u2();
				// JAVA: `getUtf8` returns null for index 0. `JavaLocalVar.name` is non-null
				// (OWNERSHIP), so a null name panics here; Java would store it and only NPE later in
				// `JavaLocalVar.hashCode`/`equals`. `type` is `@Nullable`, so the Option passes through.
				vars_list.push(JavaLocalVar::new(
					var_num,
					const_pool
						.get_utf8(name_idx)
						.expect("NPE: LocalVarsAttr: null local var name (OWNERSHIP JavaLocalVar.name non-null)"),
					const_pool.get_utf8(type_idx),
					None,
					start_offset,
					end_offset,
				));
			}
			Shared::new(LocalVarsAttr::new(vars_list)).upcast(|a| a as _)
		}
	}
}

impl IJavaAttribute for LocalVarsAttr {}
