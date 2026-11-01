// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/debuginfo/LocalVarTypesAttr.java

use jadx_java::shared::Shared;

use crate::plugins::input::java::data::attributes::debuginfo::java_local_var::JavaLocalVar;
use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class LocalVarTypesAttr implements IJavaAttribute`.
///
/// TYPES.tsv: scope `value`, equality `identity` (no `equals`/`hashCode` override).
/// Field per OWNERSHIP.tsv:1557: `vars` -> `Vec<JavaLocalVar>`, owned here (the only constructor
/// caller, `reader()`, builds a fresh list).
pub struct LocalVarTypesAttr {
	vars: Vec<JavaLocalVar>,
}

impl LocalVarTypesAttr {
	/// Java `public LocalVarTypesAttr(List<JavaLocalVar> vars)`.
	pub fn new(vars: Vec<JavaLocalVar>) -> LocalVarTypesAttr {
		LocalVarTypesAttr { vars }
	}

	/// Java `public List<JavaLocalVar> getVars()`: returns the internal list (live view).
	pub fn get_vars(&self) -> &Vec<JavaLocalVar> {
		&self.vars
	}

	/// Java `public static IJavaAttributeReader reader()`.
	///
	/// JAVA: returns a lambda `(clsData, reader) -> { .. }`; here a capture-free closure covered
	/// by the `IJavaAttributeReader` blanket impl over `Fn` (as `LineNumberTableAttr::reader()`),
	/// so it is `Send + Sync + 'static` for the static `JavaAttrType` table.
	pub fn reader() -> impl IJavaAttributeReader + Send + Sync + 'static {
		|cls_data: &JavaClassData, reader: &mut DataReader| -> Shared<dyn IJavaAttribute> {
			let const_pool = cls_data.get_const_pool_reader();
			let len = reader.read_u2();
			// JAVA: `new ArrayList<>(len)`: `len` comes from readU2, so it is in 0..=0xFFFF.
			let mut vars_list: Vec<JavaLocalVar> = Vec::with_capacity(len as usize);
			for _i in 0..len {
				let start_offset = reader.read_u2();
				// JAVA: int arithmetic; both operands are u2 so this cannot overflow.
				let end_offset = start_offset + reader.read_u2() - 1;
				let name_idx = reader.read_u2();
				let type_idx = reader.read_u2();
				let var_num = reader.read_u2();
				// JAVA: the LocalVariableTypeTable entry carries a generic signature, so `type`
				// is passed as `null` and the utf8 at `typeIdx` goes into the `sign` slot.
				// JAVA: a null name (nameIdx 0) is stored and NPEs only when later dereferenced;
				// JavaLocalVar.name is a non-null JStr (OWNERSHIP), so this panics eagerly instead
				// (same as LocalVarsAttr).
				vars_list.push(JavaLocalVar::new(
					var_num,
					const_pool
						.get_utf8(name_idx)
						.expect("NPE: LocalVarTypesAttr: null local var name (OWNERSHIP JavaLocalVar.name non-null)"),
					None,
					const_pool.get_utf8(type_idx),
					start_offset,
					end_offset,
				));
			}
			Shared::new(LocalVarTypesAttr::new(vars_list)).upcast(|a| a as _)
		}
	}
}

impl IJavaAttribute for LocalVarTypesAttr {}
