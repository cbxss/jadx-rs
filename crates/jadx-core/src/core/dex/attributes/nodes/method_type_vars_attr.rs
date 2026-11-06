// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/MethodTypeVarsAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::ir::context::{Attr, Ctx};
use crate::ir::{AttrRef, Shared};
use crate::java::util::HashSet;
use crate::java::{JStr, JStrBuilder};

thread_local! {
	/// Java `private static final MethodTypeVarsAttr EMPTY = new MethodTypeVarsAttr(Collections.emptySet());`
	///
	/// Java's `this == EMPTY` identity is kept by the `is_empty_instance` flag below: `EMPTY` is the
	/// only object created with the flag set, and `build` returns it for every empty set, so the flag
	/// is exactly Java's `this == EMPTY` for every object reachable from `build`.
	// JAVA: Collections.emptySet() is an immutable set; core has no immutable HashSet, so the set is
	// a plain empty `HashSet` (mutation through `get_type_vars` is not guarded, see guide_gaps).
	// JAVA: one process-wide instance. Here it is one instance per thread: a `Shared` panics on
	// contention instead of blocking (jadx-java/src/shared.rs), so a process-wide handle attached to
	// methods of independent decompilers on different threads (e.g. parallel `cargo test`) raced on
	// its borrow flag and panicked with `re-entrant Shared access`. Nothing compares this object by
	// identity except `toString()`, which reads `is_empty_instance`, so per-thread copies are
	// observably the same as Java's single `EMPTY`.
	static EMPTY: AttrRef<MethodTypeVarsAttr> = Shared::new(MethodTypeVarsAttr {
		type_vars: HashSet::new(),
		is_empty_instance: true,
	});
}

/// Java `public class MethodTypeVarsAttr implements IJadxAttribute`.
///
/// Fields per OWNERSHIP.tsv: `typeVars` is `java_util::HashSet<ArgType>` (final, never null).
/// The stored set is the caller's set, taken by ownership (`build` receives it by value).
/// Stored as `AttrRef<MethodTypeVarsAttr>` (TYPES.tsv: equality `identity`, so no `PartialEq`).
pub struct MethodTypeVarsAttr {
	type_vars: HashSet<ArgType>,
	/// Java `this == EMPTY` (see `EMPTY`). Not an OWNERSHIP.tsv field: it stands in for the
	/// reference identity Java's `toString()` reads.
	is_empty_instance: bool,
}

crate::java_object!(MethodTypeVarsAttr, "jadx.core.dex.attributes.nodes.MethodTypeVarsAttr");

impl MethodTypeVarsAttr {
	/// Java `private MethodTypeVarsAttr(Set<ArgType> typeVars)`. Single constructor, so the name is
	/// `new`. Only `build` calls it, with a non-empty set.
	fn new(type_vars: HashSet<ArgType>) -> MethodTypeVarsAttr {
		MethodTypeVarsAttr {
			type_vars,
			is_empty_instance: false,
		}
	}

	/// Java `public Set<ArgType> getTypeVars()`: the internal set (live view), returned by reference
	/// (PORTING.md "getter returning an internal list"). The caller reads it through `get()`.
	pub fn get_type_vars(&self) -> &HashSet<ArgType> {
		&self.type_vars
	}

	/// Java `public AType<MethodTypeVarsAttr> getAttrType()`: `return AType.METHOD_TYPE_VARS;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::METHOD_TYPE_VARS
	}

	/// Java `public String toString()`:
	/// `"TYPE_VARS: EMPTY"` for `EMPTY`, otherwise `"TYPE_VARS: " + typeVars`, where the set is
	/// concatenated through `AbstractCollection.toString()`: `"[" + elements joined by ", " + "]"`,
	/// in the set's own iteration order. Elements are `ArgType`s rendered by `ArgType.toString()`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		if self.is_empty_instance {
			sb.append_str("TYPE_VARS: EMPTY");
			return sb.build();
		}
		sb.append_str("TYPE_VARS: ");
		sb.append_char('[' as u16);
		for (i, type_var) in self.type_vars.iter().enumerate() {
			if i > 0 {
				sb.append_str(", ");
			}
			sb.append(&type_var.to_jstring());
		}
		sb.append_char(']' as u16);
		sb.build()
	}
}

/// Java `public static MethodTypeVarsAttr build(Set<ArgType> typeVars)`.
///
/// Java static method, so a free function. `isEmpty(typeVars)` (`Utils.isEmpty(Collection)`) is
/// `col == null || col.isEmpty()`; the parameter is never null here, so only `is_empty()` remains.
/// Returns the shared `EMPTY` handle (this thread's, see `EMPTY`) for an empty set, otherwise a
/// new attribute object.
pub fn build(type_vars: HashSet<ArgType>) -> AttrRef<MethodTypeVarsAttr> {
	if type_vars.is_empty() {
		return EMPTY.with(|empty| empty.clone());
	}
	Shared::new(MethodTypeVarsAttr::new(type_vars))
}

impl IJadxAttribute for MethodTypeVarsAttr {
	/// Java `@Override public AType<MethodTypeVarsAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		MethodTypeVarsAttr::get_attr_type(self)
	}

	/// Inherited `IJadxAttribute.keepLoaded()` default: `false`. Not overridden in Java, so the
	/// trait default is kept.
	fn keep_loaded(&self) -> bool {
		false
	}

	/// Inherited `IJadxAttribute.toAttrString()` default delegates to `this.toString()`, which this
	/// class overrides (`to_jstring`).
	fn to_attr_string(&self) -> JStr {
		self.to_jstring()
	}
}

/// Core attribute view (`ir/context.rs` `Attr`): `toAttrString()` has no IR to render, so it
/// delegates to the overridden `toString()` (`to_jstring`).
impl Attr for MethodTypeVarsAttr {
	fn trace(&self, _m: &mut crate::ir::sweep::Marker) {}
	fn to_attr_string_cx(&self, _cx: &Ctx<'_>) -> JStr {
		self.to_jstring()
	}
}

crate::java_to_string_no_cx!(MethodTypeVarsAttr);

impl std::fmt::Display for MethodTypeVarsAttr {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
