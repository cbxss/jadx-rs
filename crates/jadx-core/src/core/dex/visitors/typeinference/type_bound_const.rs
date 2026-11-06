// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeBoundConst.java

use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::visitors::typeinference::bound_enum::BoundEnum;
use crate::core::dex::visitors::typeinference::i_type_bound::ITypeBound;
use crate::ir::context::Ctx;
use crate::ir::ids::ArgId;
use crate::java::hash::{identity_hash_stand_in, objects_hash};
use crate::java::util::JavaEnum;
use crate::java::{JavaHash, JStr, JStrBuilder};

/// Java `public final class TypeBoundConst implements ITypeBound`.
///
/// Value type (TYPES.tsv: `java` equality). `arg` is the `RegisterArg` of the bound, a body-scope
/// arena node, so it is `Option<ArgId>`: the 2-argument constructor passes Java `null`.
#[derive(Clone)]
pub struct TypeBoundConst {
	bound: BoundEnum,
	/// Java field `type` (`type` is a Rust keyword).
	type_: ArgType,
	arg: Option<ArgId>,
}

impl TypeBoundConst {
	/// Java `public TypeBoundConst(BoundEnum bound, ArgType type)`: `this(bound, type, null)`.
	pub fn new_bound_enum_arg_type(bound: BoundEnum, type_: ArgType) -> TypeBoundConst {
		TypeBoundConst::new_bound_enum_arg_type_register_arg(bound, type_, None)
	}

	/// Java `public TypeBoundConst(BoundEnum bound, ArgType type, RegisterArg arg)`.
	pub fn new_bound_enum_arg_type_register_arg(bound: BoundEnum, type_: ArgType, arg: Option<ArgId>) -> TypeBoundConst {
		TypeBoundConst { bound, type_, arg }
	}

	/// Java `public ArgType getType()` (needs no context).
	pub fn get_type(&self) -> ArgType {
		self.type_.clone()
	}

	/// Java `public RegisterArg getArg()` (needs no context).
	pub fn get_arg(&self) -> Option<ArgId> {
		self.arg
	}
}

impl ITypeBound for TypeBoundConst {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		crate::ir::sweep::Trace::trace(self, m);
	}

	/// Java `public BoundEnum getBound()`.
	fn get_bound(&self) -> BoundEnum {
		self.bound
	}

	/// Java `public ArgType getType()`.
	fn get_type_cx(&self, _cx: &mut Ctx<'_>) -> Option<ArgType> {
		Some(self.get_type())
	}

	/// Java `public RegisterArg getArg()`.
	fn get_arg_cx(&self, _cx: &Ctx<'_>) -> Option<ArgId> {
		self.get_arg()
	}

	/// Java `public String toString()`.
	fn java_to_string_cx(&self, _cx: &mut Ctx<'_>) -> JStr {
		self.to_jstring()
	}
}

impl PartialEq for TypeBoundConst {
	/// Java `public boolean equals(Object o)`: `arg` is not compared. `getClass() != o.getClass()`
	/// is covered by the static type (the class is final).
	fn eq(&self, other: &Self) -> bool {
		self.bound == other.bound && self.type_ == other.type_
	}
}

impl Eq for TypeBoundConst {}

impl JavaHash for TypeBoundConst {
	/// Java `public int hashCode()`: `Objects.hash(bound, type)`. `BoundEnum.hashCode()` is the
	/// identity hash in Java, so its ordinal stands in (DIVERGENCES.md "identity hash"); it only
	/// affects lookup, not the insertion-ordered `LinkedHashSet` iteration.
	fn java_hash(&self) -> i32 {
		objects_hash(&[identity_hash_stand_in(self.bound.ordinal()), self.type_.java_hash()])
	}
}

impl TypeBoundConst {
	/// Java `public String toString()`: `"{" + bound + ": " + type + '}'`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("{").append_str(self.bound.name()).append_str(": ").append(&self.type_.to_jstring()).append_char(
			'}' as u16,
		);
		sb.build()
	}
}

crate::java_to_string_no_cx!(TypeBoundConst);

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for TypeBoundConst {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.arg.trace(m);
	}
}
