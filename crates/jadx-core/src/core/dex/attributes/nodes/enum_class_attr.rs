// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/EnumClassAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::ir::sweep::Trace;
use crate::ir::context::{Attr, Ctx, JavaToString};
use crate::ir::{BodyRef, ClassId, FieldId, InsnId, MethodId};
use crate::java::{JStr, JStrBuilder};

/// Java `public static class EnumField` (nested in `EnumClassAttr`).
///
/// TYPES.tsv: scope `value`, equality `identity` (no `equals`/`hashCode` override, so no
/// `PartialEq`). Fields per OWNERSHIP.tsv:
/// - `field` (final) -> `FieldId` (root).
/// - `constrInsn` (final) -> `(MethodId, Epoch, InsnId)`, i.e. `BodyRef<InsnId>`: the class attr
///   points into the `<clinit>` body (cross-body, same unit). `ConstructorInsn` is an `InsnNode`
///   kind (TYPES.tsv `InsnId`).
/// - `nameStr` (final, `@Nullable`) -> `Option<JStr>`.
/// - `cls` (default null) -> `Option<ClassId>`.
pub struct EnumField {
	field: FieldId,
	constr_insn: BodyRef<InsnId>,
	name_str: Option<JStr>,
	cls: Option<ClassId>,
}

crate::java_object!(EnumField, "jadx.core.dex.attributes.nodes.EnumClassAttr$EnumField");

impl EnumField {
	/// Java `public EnumField(FieldNode field, ConstructorInsn co, @Nullable String nameStr)`.
	/// Single constructor, so the name is `new`. `cls` keeps its Java default `null`.
	pub fn new(field: FieldId, co: BodyRef<InsnId>, name_str: Option<JStr>) -> EnumField {
		EnumField {
			field,
			constr_insn: co,
			name_str,
			cls: None,
		}
	}

	/// Java `public FieldNode getField()`.
	pub fn get_field(&self) -> FieldId {
		self.field
	}

	/// Java `public ConstructorInsn getConstrInsn()`.
	///
	/// Returned as its `BodyRef` after the epoch check: the `<clinit>` body it points into must not
	/// have been unloaded and reloaded since the attribute was created.
	pub fn get_constr_insn(&self, cx: &Ctx<'_>) -> BodyRef<InsnId> {
		assert_eq!(
			cx.body_of(self.constr_insn.mth).epoch,
			self.constr_insn.epoch,
			"stale EnumField body reference"
		);
		self.constr_insn
	}

	/// Not a Java member: the method whose body holds the constructor insn (no epoch check; used to pick the unit before calling get_constr_insn).
	pub fn get_constr_insn_mth(&self) -> MethodId {
		self.constr_insn.mth
	}

	/// Java `public ClassNode getCls()` (nullable: default null until `setCls`).
	pub fn get_cls(&self) -> Option<ClassId> {
		self.cls
	}

	/// Java `public void setCls(ClassNode cls)`.
	pub fn set_cls(&mut self, cls: ClassId) {
		self.cls = Some(cls);
	}

	/// Java `public @Nullable String getNameStr()`.
	pub fn get_name_str(&self) -> Option<&JStr> {
		self.name_str.as_ref()
	}

	/// Java `@Override public String toString()`: `field + "(" + constrInsn + ") " + cls`.
	///
	/// `field` and `cls` render through their root-scope `toString()` (`FieldNode::to_jstring`,
	/// `ClassNode::to_jstring`); a null `cls` concatenates as `"null"`. `constrInsn` renders through
	/// `InsnNode.toString()`, which reads its body.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&FieldNode::to_jstring(&*cx.root, self.field));
		sb.append_str("(");
		sb.append(&render_constr_insn(cx, self.constr_insn));
		sb.append_str(") ");
		match self.cls {
			Some(cls) => {
				sb.append(&ClassNode::to_jstring(&*cx.root, cls));
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.build()
	}
}

/// `"" + constrInsn` (`InsnNode.toString()`) for an insn held as a `BodyRef` into the `<clinit>` body.
fn render_constr_insn(cx: &Ctx<'_>, constr_insn: BodyRef<InsnId>) -> JStr {
	// `InsnNode.toString()` reads the `<clinit>` body: a read-only view of the referenced version
	// (the current body, or the pinned body it replaced; Java keeps the insn object alive)
	cx.with_body_at_view(constr_insn.mth, constr_insn.epoch, |vcx| InsnNode::to_jstring(vcx, constr_insn.id))
}

/// `toString()` of an `EnumField` through a generic `T` (list rendering in `EnumClassAttr`).
impl JavaToString for EnumField {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

/// Java `public class EnumClassAttr implements IJadxAttribute`.
///
/// TYPES.tsv: scope `attr`, Rust type `AttrRef<EnumClassAttr>`, equality `identity`. Fields per
/// OWNERSHIP.tsv:
/// - `fields` (final) -> `Vec<EnumField>`.
/// - `staticMethod` (default null) -> `Option<MethodId>`.
pub struct EnumClassAttr {
	fields: Vec<EnumField>,
	static_method: Option<MethodId>,
}

crate::java_object!(EnumClassAttr, "jadx.core.dex.attributes.nodes.EnumClassAttr");

impl EnumClassAttr {
	/// Java `public EnumClassAttr(List<EnumField> fields)`. Single constructor, so the name is `new`.
	/// The caller-supplied list is taken by ownership (PORTING.md).
	pub fn new(fields: Vec<EnumField>) -> EnumClassAttr {
		EnumClassAttr {
			fields,
			static_method: None,
		}
	}

	/// Java `public List<EnumField> getFields()`: the internal list (live view), by reference.
	pub fn get_fields(&self) -> &[EnumField] {
		&self.fields
	}

	/// `_mut` twin of `getFields()` (PORTING.md resolved question 1): callers mutate the elements
	/// (`EnumField.setCls`).
	pub fn get_fields_mut(&mut self) -> &mut Vec<EnumField> {
		&mut self.fields
	}

	/// Java `public MethodNode getStaticMethod()` (nullable: default null until set).
	pub fn get_static_method(&self) -> Option<MethodId> {
		self.static_method
	}

	/// Java `public void setStaticMethod(MethodNode staticMethod)`.
	pub fn set_static_method(&mut self, static_method: MethodId) {
		self.static_method = Some(static_method);
	}

	/// Java `@Override public AType<EnumClassAttr> getAttrType()`: `return AType.ENUM_CLASS;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::ENUM_CLASS
	}

	/// Java `@Override public String toString()`: `"Enum fields: " + fields`.
	///
	/// The list concatenates through `AbstractCollection.toString()`: `"[" + elements joined by
	/// ", " + "]"`; each element's `EnumField.toString()` needs `cx`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("Enum fields: ");
		sb.append_char('[' as u16);
		for (i, f) in self.fields.iter().enumerate() {
			if i > 0 {
				sb.append_str(", ");
			}
			sb.append(&f.to_jstring(cx));
		}
		sb.append_char(']' as u16);
		sb.build()
	}
}

impl JavaToString for EnumClassAttr {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

impl IJadxAttribute for EnumClassAttr {
	/// Java `@Override public AType<EnumClassAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		EnumClassAttr::get_attr_type(self)
	}

	// Inherited `IJadxAttribute.toAttrString()` (`this.toString()`) lives in `impl Attr`
	// (`to_attr_string_cx`), per PORTING.md resolved question 17a: core attributes never
	// override the cx-free `to_attr_string`.
}

/// Core attribute view (`ir/context.rs` `Attr`): `toAttrString()` -> `this.toString()` with `cx`.
impl Attr for EnumClassAttr {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		#[allow(unused_imports)]
		use crate::ir::sweep::Trace;
		for f in &self.fields {
			f.trace(m);
		}
	}
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

/// PORTING.md 25 L1.
impl crate::ir::sweep::Trace for EnumField {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		self.constr_insn.trace(m);
	}
}
