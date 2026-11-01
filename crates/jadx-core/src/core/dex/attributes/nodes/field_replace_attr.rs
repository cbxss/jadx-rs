// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/FieldReplaceAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::ir::context::{Attr, Ctx};
use crate::ir::{ArgId, BodyRef, ClassInfoId};
use crate::java::util::JavaEnum;
use crate::java::{JStr, JStrBuilder};

/// Java `public enum ReplaceWith { CLASS_INSTANCE, VAR }` (nested in this file).
/// Equality is Java enum identity (`==`), i.e. variant equality. Java `hashCode` is identity-based
/// (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ReplaceWith {
	CLASS_INSTANCE,
	VAR,
}

impl JavaEnum for ReplaceWith {
	/// Java `ReplaceWith.values()` (declaration order).
	const VALUES: &'static [Self] = &[ReplaceWith::CLASS_INSTANCE, ReplaceWith::VAR];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl ReplaceWith {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			ReplaceWith::CLASS_INSTANCE => "CLASS_INSTANCE",
			ReplaceWith::VAR => "VAR",
		}
	}
}

/// Java `private final Object replaceObj`, whose runtime type is either `ClassInfo`
/// (`ReplaceWith.CLASS_INSTANCE`) or `InsnArg` (`ReplaceWith.VAR`).
///
/// `ClassInfo` is root scope → `ClassInfoId`. The `InsnArg` lives in the anonymous constructor's
/// body, which is in the same unit but not necessarily the body being processed, so it is held as
/// `BodyRef<ArgId>` (`(MethodId, Epoch, ArgId)`, DIVERGENCES.md: checked on use).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FieldReplace {
	ClassInstance(ClassInfoId),
	Var(BodyRef<ArgId>),
}

/// Java `public class FieldReplaceAttr extends PinnedAttribute`.
///
/// Stored as `AttrRef<FieldReplaceAttr>` (TYPES.tsv: equality `identity`, no `equals` /
/// `hashCode` override, so no `PartialEq` is derived).
///
/// Fields per OWNERSHIP.tsv (both `final`):
/// - `replaceType: ReplaceWith` (value) -> `ReplaceWith`.
/// - `replaceObj: Object` (borrowed) -> `FieldReplace`.
pub struct FieldReplaceAttr {
	replace_type: ReplaceWith,
	replace_obj: FieldReplace,
}

crate::java_object!(FieldReplaceAttr, "jadx.core.dex.attributes.nodes.FieldReplaceAttr");

impl FieldReplaceAttr {
	/// Java `public FieldReplaceAttr(ClassInfo cls)`.
	pub fn new_class_info(cls: ClassInfoId) -> FieldReplaceAttr {
		FieldReplaceAttr {
			replace_type: ReplaceWith::CLASS_INSTANCE,
			replace_obj: FieldReplace::ClassInstance(cls),
		}
	}

	/// Java `public FieldReplaceAttr(InsnArg reg)`.
	pub fn new_insn_arg(reg: BodyRef<ArgId>) -> FieldReplaceAttr {
		FieldReplaceAttr {
			replace_type: ReplaceWith::VAR,
			replace_obj: FieldReplace::Var(reg),
		}
	}

	/// Java `public ReplaceWith getReplaceType()`.
	pub fn get_replace_type(&self) -> ReplaceWith {
		self.replace_type
	}

	/// Java `public ClassInfo getClsRef()`: `return (ClassInfo) replaceObj;`.
	/// A `VAR` attribute holds an `InsnArg`, so the cast throws ClassCastException.
	pub fn get_cls_ref(&self) -> ClassInfoId {
		match self.replace_obj {
			FieldReplace::ClassInstance(cls) => cls,
			FieldReplace::Var(_) => panic!("ClassCastException: InsnArg cannot be cast to ClassInfo"),
		}
	}

	/// Java `public InsnArg getVarRef()`: `return (InsnArg) replaceObj;`.
	///
	/// The body-scope argument is returned as its `BodyRef` after the epoch check (the body it
	/// points into must not have been unloaded and reloaded since the attribute was created). A
	/// `CLASS_INSTANCE` attribute holds a `ClassInfo`, so the cast throws ClassCastException.
	pub fn get_var_ref(&self, cx: &Ctx<'_>) -> BodyRef<ArgId> {
		match self.replace_obj {
			FieldReplace::Var(reg) => {
				assert_eq!(cx.body_of(reg.mth).epoch, reg.epoch, "stale FieldReplaceAttr body reference");
				reg
			}
			FieldReplace::ClassInstance(_) => panic!("ClassCastException: ClassInfo cannot be cast to InsnArg"),
		}
	}

	/// Java `@Override public AType<FieldReplaceAttr> getAttrType()`: `return AType.FIELD_REPLACE;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::FIELD_REPLACE
	}

	/// Java `@Override public String toString()`: `"REPLACE: " + replaceType + ' ' + replaceObj`.
	///
	/// `replaceObj` for `CLASS_INSTANCE` is a `ClassInfo`, rendered by `ClassInfo.toString()`
	/// (`getFullName()`), which reads the root. For `VAR` it is an `InsnArg` held as
	/// `BodyRef<ArgId>`: `InsnArg::to_jstring(cx, id)` reads `cx.body()`, so it runs when the
	/// current method is the referenced body. Rendering an arg of a different body needs
	/// `Ctx::for_mth` (`&mut self`), which `&Ctx` cannot provide; that case stays `todo!`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("REPLACE: ");
		sb.append_str(self.replace_type.name());
		sb.append_char(' ' as u16);
		let obj: JStr = match self.replace_obj {
			FieldReplace::ClassInstance(cls) => ClassInfo::to_jstring(&*cx.root, cls),
			FieldReplace::Var(reg) => {
				if cx.mth == Some(reg.mth) {
					assert_eq!(cx.body().epoch, reg.epoch, "stale FieldReplaceAttr body reference");
					InsnArg::to_jstring(cx, reg.id)
				} else {
					todo!(
						"FieldReplaceAttr.java:45: toString() renders replaceObj (InsnArg in another body, BodyRef<ArgId>) through InsnArg.toString(), which reads cx.body(); switching to that body needs Ctx::for_mth (&mut Ctx), but to_jstring and Attr::to_attr_string_cx take &Ctx"
					)
				}
			}
		};
		sb.append(&obj);
		sb.build()
	}
}

impl IJadxAttribute for FieldReplaceAttr {
	/// Java `@Override public AType<FieldReplaceAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		FieldReplaceAttr::get_attr_type(self)
	}

	/// Inherited `public final boolean keepLoaded()` (PinnedAttribute.java:5-7): the single body
	/// lives in `PinnedAttribute::keep_loaded`.
	fn keep_loaded(&self) -> bool {
		PinnedAttribute::keep_loaded()
	}

	// Inherited IJadxAttribute.java:17-19 toAttrString() -> toString(): core attributes leave the
	// cx-free `to_attr_string` at its default (PORTING rule 17a); the text is in `impl Attr` below.
}

/// Core attribute view (context.rs `Attr`): `IJadxAttribute.toAttrString()` -> `this.toString()`
/// with cx, i.e. `to_jstring(cx)`.
impl Attr for FieldReplaceAttr {
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
