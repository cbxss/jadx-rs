// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/ITypeBound.java

use std::hash::{Hash, Hasher};

use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::visitors::typeinference::bound_enum::BoundEnum;
use crate::core::dex::visitors::typeinference::i_type_bound_dynamic::ITypeBoundDynamic;
use crate::core::dex::visitors::typeinference::type_bound_check_cast_assign::TypeBoundCheckCastAssign;
use crate::core::dex::visitors::typeinference::type_bound_const::TypeBoundConst;
use crate::core::dex::visitors::typeinference::type_bound_field_get_assign::TypeBoundFieldGetAssign;
use crate::core::dex::visitors::typeinference::type_bound_invoke_assign::TypeBoundInvokeAssign;
use crate::core::dex::visitors::typeinference::type_bound_invoke_use::TypeBoundInvokeUse;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::ids::ArgId;
use crate::ir::Shared;
use crate::java::{JStr, JavaHash};

/// Java `public interface ITypeBound` (open implementors: `TypeBoundConst`,
/// `TypeBoundCheckCastAssign`, `TypeBoundFieldGetAssign`, `TypeBoundInvokeAssign`,
/// `TypeBoundInvokeUse`), so a trait. Java-side handles are `Shared<dyn ITypeBound>` (TYPES.tsv:
/// identity/java equality, empty Rust column; PORTING.md rule 9).
///
/// Bounds are stringified (`LOG.warn("  {}", bound)`, `"" + bound`), so the trait takes the tier
/// covering all implementors as a supertrait (PORTING.md resolved question 11:
/// `ITypeBound: JavaToString`).
///
/// Java `@Nullable RegisterArg getArg()` returns a body-scope arena node, so it is `Option<ArgId>`;
/// the `RegisterArg` is read through `cx` by callers, never held here.
pub trait ITypeBound: JavaToString {
	/// Java `BoundEnum getBound()`.
	fn get_bound(&self) -> BoundEnum;

	/// Java `ArgType getType()`. `ArgType` is an `Arc` handle, so this returns a clone of the
	/// handle (the same Java object). Only cx-free bounds (`TypeBoundConst`) can answer this; the
	/// dynamic bounds read body IR, so callers holding a `Ctx` use `get_type_cx`.
	fn get_type(&self) -> ArgType;

	/// Java `ArgType getType()` with the context the dynamic implementors need to read body IR
	/// (`insn.getArg(0).getType()`, `root.getTypeUtils()`). Java callers filter the result with
	/// `Objects::nonNull`, so it is nullable. The default forwards to the cx-free `get_type`
	/// (correct for `TypeBoundConst`); every `ITypeBoundDynamic` implementor overrides it.
	/// Takes `&mut Ctx` because the dynamic implementors reach `TypeUtils.replaceClassGenerics`
	/// and `MethodUtils.getMethodDetails`, which mutate root caches.
	fn get_type_cx(&self, _cx: &mut Ctx<'_>) -> Option<ArgType> {
		Some(self.get_type())
	}

	/// Java `@Nullable RegisterArg getArg()`.
	fn get_arg(&self) -> Option<ArgId>;

	/// Java `@Nullable RegisterArg getArg()` with the context the dynamic implementors need to read
	/// body IR (e.g. `invokeNode.getResult()`). The default forwards to the cx-free `get_arg`
	/// (correct for `TypeBoundConst`); the dynamic bounds (`TypeBoundCheckCastAssign`,
	/// `TypeBoundFieldGetAssign`, `TypeBoundInvokeAssign`, `TypeBoundInvokeUse`) override it.
	/// Same pattern as `get_type_cx`; callers holding a `Ctx` use this.
	fn get_arg_cx(&self, _cx: &Ctx<'_>) -> Option<ArgId> {
		self.get_arg()
	}

	/// Java `bound instanceof ITypeBoundDynamic` + cast. Default `None` (`TypeBoundConst`); the four
	/// `ITypeBoundDynamic` implementors override it with `Some(self)`.
	fn as_dynamic(&self) -> Option<&dyn ITypeBoundDynamic> {
		None
	}
}

/// Element of Java `TypeInfo.bounds` (`Set<ITypeBound>` as a `LinkedHashSet`; OWNERSHIP.tsv:
/// `IndexSet<TypeBoundKey>`). The same bound object is shared across `TypeInfo`s, so the key holds
/// the `Shared<dyn ITypeBound>` handle.
///
/// `Eq`/`Hash` follow Java `equals`/`hashCode` of the concrete class: `TypeBoundConst`,
/// `TypeBoundFieldGetAssign`, `TypeBoundInvokeAssign` and `TypeBoundInvokeUse` override them
/// (`getClass() != o.getClass()` → different concrete classes are never equal);
/// `TypeBoundCheckCastAssign` does not, so it uses `Object` identity (Arc pointer identity).
#[derive(Clone)]
pub struct TypeBoundKey(pub Shared<dyn ITypeBound>);

impl TypeBoundKey {
	/// Wraps a bound handle (Java: the `ITypeBound` reference added to the set).
	pub fn new(b: Shared<dyn ITypeBound>) -> TypeBoundKey {
		TypeBoundKey(b)
	}

	/// The Java `ITypeBound` object.
	pub fn bound(&self) -> &Shared<dyn ITypeBound> {
		&self.0
	}

	/// The Java `ITypeBound` object (same as `bound()`).
	pub fn get(&self) -> &Shared<dyn ITypeBound> {
		&self.0
	}

	/// Java `bound instanceof TypeBoundCheckCastAssign` + cast: the same object under its concrete
	/// type. `Shared::downcast` checks the recorded type and never calls its `as_any` argument.
	pub fn as_check_cast(&self) -> Option<Shared<TypeBoundCheckCastAssign>> {
		self.0.downcast::<TypeBoundCheckCastAssign>(|_| unreachable!("Shared::downcast does not call as_any"))
	}

	/// Java `equals` of two values of the same concrete class `C` (its `PartialEq`), `None` if
	/// either side is not a `C`.
	fn eq_as<C: PartialEq + 'static>(&self, other: &TypeBoundKey) -> Option<bool> {
		let a = self.0.downcast::<C>(|_| unreachable!("Shared::downcast does not call as_any"))?;
		let b = other.0.downcast::<C>(|_| unreachable!("Shared::downcast does not call as_any"))?;
		let a_ref = a.get_ref();
		let b_ref = b.get_ref();
		Some(*a_ref == *b_ref)
	}

	/// Java `hashCode` of the concrete class `C` (its `JavaHash`), `None` if this is not a `C`.
	fn hash_as<C: JavaHash + 'static>(&self) -> Option<i32> {
		let a = self.0.downcast::<C>(|_| unreachable!("Shared::downcast does not call as_any"))?;
		let a_ref = a.get_ref();
		Some(a_ref.java_hash())
	}
}

impl PartialEq for TypeBoundKey {
	/// Java `bound.equals(other)`: identity first (`this == o` in every override, and the only
	/// test for `TypeBoundCheckCastAssign`), then the concrete class's value equality.
	fn eq(&self, other: &TypeBoundKey) -> bool {
		if self.0.ptr_eq(&other.0) {
			return true;
		}
		if self.0.is::<TypeBoundCheckCastAssign>() {
			// No `equals` override: `Object.equals` is identity.
			return false;
		}
		if let Some(r) = self.eq_as::<TypeBoundConst>(other) {
			return r;
		}
		if let Some(r) = self.eq_as::<TypeBoundFieldGetAssign>(other) {
			return r;
		}
		if let Some(r) = self.eq_as::<TypeBoundInvokeAssign>(other) {
			return r;
		}
		if let Some(r) = self.eq_as::<TypeBoundInvokeUse>(other) {
			return r;
		}
		// Different concrete classes (`getClass() != o.getClass()`).
		false
	}
}

impl Eq for TypeBoundKey {}

impl Hash for TypeBoundKey {
	/// Java `bound.hashCode()`: the concrete class's `hashCode`, or the identity hash for
	/// `TypeBoundCheckCastAssign` (Arc pointer address; only affects lookup, not the
	/// insertion-ordered iteration of the `LinkedHashSet`).
	fn hash<H: Hasher>(&self, state: &mut H) {
		let h: Option<i32> = self
			.hash_as::<TypeBoundConst>()
			.or_else(|| self.hash_as::<TypeBoundFieldGetAssign>())
			.or_else(|| self.hash_as::<TypeBoundInvokeAssign>())
			.or_else(|| self.hash_as::<TypeBoundInvokeUse>());
		match h {
			Some(h) => state.write_i32(h),
			// `TypeBoundCheckCastAssign` (no `hashCode` override): `Object.hashCode` identity.
			None => state.write_usize(self.0.identity()),
		}
	}
}

impl JavaToString for TypeBoundKey {
	/// Java `bound.toString()` of the element.
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.0.get_ref().java_to_string(cx)
	}
}
