// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeInfo.java

use crate::core::dex::instructions::args::arg_type::{ArgType, UNKNOWN};
use crate::core::dex::visitors::typeinference::i_type_bound::TypeBoundKey;
use crate::ir::context::Ctx;
use crate::java::jstr::{JStr, JStrBuilder};
use crate::java::util::LinkedHashSet;

/// Java `public class TypeInfo`: the current type of a variable plus the bounds collected for it.
/// Value class (identity equality, TYPES.tsv), so no `PartialEq`/`JavaHash`.
pub struct TypeInfo {
	/// Java `private ArgType type = ArgType.UNKNOWN;`
	type_: ArgType,
	/// Java `private final Set<ITypeBound> bounds = new LinkedHashSet<>();`
	/// (OWNERSHIP.tsv: `IndexSet<TypeBoundKey>`, shared across TypeInfos.)
	bounds: LinkedHashSet<TypeBoundKey>,
}

impl TypeInfo {
	/// Java implicit default constructor with the field initializers above.
	pub fn new() -> TypeInfo {
		TypeInfo {
			type_: (*UNKNOWN).clone(),
			bounds: LinkedHashSet::default(),
		}
	}

	/// Java `@NotNull public ArgType getType()`.
	pub fn get_type(&self) -> &ArgType {
		&self.type_
	}

	/// Java `public void setType(ArgType type)`.
	pub fn set_type(&mut self, type_: ArgType) {
		self.type_ = type_;
	}

	/// Java `public Set<ITypeBound> getBounds()`: the internal set, returned by reference
	/// (PORTING.md "getter returning an internal list").
	pub fn get_bounds(&self) -> &LinkedHashSet<TypeBoundKey> {
		&self.bounds
	}

	/// `_mut` twin of `get_bounds`: callers add bounds to the returned set.
	pub fn get_bounds_mut(&mut self) -> &mut LinkedHashSet<TypeBoundKey> {
		&mut self.bounds
	}

	/// Java `@Override public String toString()`:
	/// `"TypeInfo{type=" + type + ", bounds=" + bounds + '}'`. The set is rendered through
	/// `AbstractCollection.toString()` (`"[e1, e2, ...]"`), and each bound's `toString()` renders
	/// other objects, so this takes `cx`; `&mut` because the dynamic bounds' `toString()` call
	/// `getType()` (see `ITypeBound::java_to_string_cx`).
	pub fn to_jstring(&self, cx: &mut Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("TypeInfo{type=");
		sb.append(&self.type_.to_jstring());
		sb.append_str(", bounds=");
		// Java `AbstractCollection.toString()`: "[e1, e2, ...]".
		sb.append_char(u16::from(b'['));
		for (i, bound) in self.bounds.iter().enumerate() {
			if i != 0 {
				sb.append_str(", ");
			}
			sb.append(&bound.to_jstring(cx));
		}
		sb.append_char(u16::from(b']'));
		sb.append_char(u16::from(b'}'));
		sb.build()
	}
}
