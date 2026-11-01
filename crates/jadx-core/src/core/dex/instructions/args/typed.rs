// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/args/Typed.java

use crate::core::dex::attributes::attr_node::AttrNode;
use crate::core::dex::instructions::args::arg_type::ArgType;

/// Java `public abstract class Typed extends AttrNode`.
///
/// TYPES.tsv: scope `value`, equality `identity|java`, implementors
/// `InsnArg, InsnWrapArg, LiteralArg, NamedArg, RegisterArg`.
/// PORTING.md "class hierarchy": this is the base-field part of the `InsnArg` struct; the
/// inherited `AttrNode` part is embedded as `attr_node`. No `PartialEq`/`JavaHash`: Java
/// `Typed` defines no `equals`/`hashCode` (subclass equality lives in `InsnArg`).
pub struct Typed {
	/// Inherited `AttrNode` state (`AttrNode.storage`).
	pub attr_node: AttrNode,
	/// Java `protected ArgType type`.
	/// OWNERSHIP.tsv `Typed.type`: `Option<ArgType>` (default null, not set in every constructor).
	pub(crate) type_: Option<ArgType>,
}

impl Typed {
	/// Java implicit protected constructor of the abstract class: `type` starts as null,
	/// `AttrNode` part is default-constructed by `AttrNode`'s own constructor.
	pub fn new() -> Typed {
		Typed { attr_node: AttrNode::new(), type_: None }
	}

	/// Java `ArgType getType()`. Returns a clone of the `ArgType` handle so callers keep
	/// Java identity (`ArgType::same`).
	pub fn get_type(&self) -> Option<ArgType> {
		self.type_.clone()
	}

	/// Java `void setType(ArgType type)`.
	pub fn set_type(&mut self, r#type: Option<ArgType>) {
		self.type_ = r#type;
	}

	/// Java `boolean isTypeImmutable()` — the base (non-overridden) implementation.
	/// `RegisterArg` overrides it (reads `sVar` through the body); that virtual dispatch is done
	/// by `InsnArg::is_type_immutable(cx, this: ArgId)` matching on the arg kind, which falls back
	/// to this method for the non-overriding kinds.
	pub fn is_type_immutable(&self) -> bool {
		false
	}
}
