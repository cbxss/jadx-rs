// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/AnonymousClassAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::ir::context::{Attr, Ctx};
use crate::ir::ClassId;
use crate::java::util::JavaEnum;
use crate::java::{JStr, JStrBuilder};

/// Java `public enum InlineType { CONSTRUCTOR, INSTANCE_FIELD }` (nested in this file).
/// Equality is Java enum identity (`==`), i.e. variant equality. Java `hashCode` is identity-based
/// (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InlineType {
	CONSTRUCTOR,
	INSTANCE_FIELD,
}

impl JavaEnum for InlineType {
	/// Java `InlineType.values()` (declaration order).
	const VALUES: &'static [Self] = &[InlineType::CONSTRUCTOR, InlineType::INSTANCE_FIELD];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl InlineType {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			InlineType::CONSTRUCTOR => "CONSTRUCTOR",
			InlineType::INSTANCE_FIELD => "INSTANCE_FIELD",
		}
	}
}

/// Java `public class AnonymousClassAttr extends PinnedAttribute`.
///
/// Stored as `AttrRef<AnonymousClassAttr>` (TYPES.tsv: equality `identity`, no `equals` /
/// `hashCode` override, so no `PartialEq` is derived).
///
/// Fields per OWNERSHIP.tsv (all `final`):
/// - `outerCls: ClassNode` (root scope) -> `ClassId`.
/// - `baseType: ArgType` (value/argtype) -> `ArgType`.
/// - `inlineType: InlineType` (value) -> `InlineType`.
pub struct AnonymousClassAttr {
	outer_cls: ClassId,
	base_type: ArgType,
	inline_type: InlineType,
}

crate::java_object!(AnonymousClassAttr, "jadx.core.dex.attributes.nodes.AnonymousClassAttr");

impl AnonymousClassAttr {
	/// Java `public AnonymousClassAttr(ClassNode outerCls, ArgType baseType, InlineType inlineType)`.
	/// Single constructor, so the name is `new`.
	pub fn new(outer_cls: ClassId, base_type: ArgType, inline_type: InlineType) -> AnonymousClassAttr {
		AnonymousClassAttr {
			outer_cls,
			base_type,
			inline_type,
		}
	}

	/// Java `public ClassNode getOuterCls()`.
	pub fn get_outer_cls(&self) -> ClassId {
		self.outer_cls
	}

	/// Java `public ArgType getBaseType()`.
	pub fn get_base_type(&self) -> &ArgType {
		&self.base_type
	}

	/// Java `public InlineType getInlineType()`.
	pub fn get_inline_type(&self) -> InlineType {
		self.inline_type
	}

	/// Java `public AType<AnonymousClassAttr> getAttrType()`: `return AType.ANONYMOUS_CLASS;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::ANONYMOUS_CLASS
	}

	/// Java `public String toString()`:
	/// `"AnonymousClass{" + outerCls + ", base: " + baseType + ", inline type: " + inlineType + '}'`.
	///
	/// `outerCls.toString()` is `ClassNode.toString()` (`clsInfo.getFullName()`), which reads the
	/// root, so the outer class is rendered through its root-scope `ClassNode::to_jstring(root, id)`.
	/// `baseType` renders cx-free; `inlineType` is the enum's `name()`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("AnonymousClass{");
		let outer: JStr = ClassNode::to_jstring(&*cx.root, self.outer_cls);
		sb.append(&outer);
		sb.append_str(", base: ");
		let base: JStr = self.base_type.to_jstring();
		sb.append(&base);
		sb.append_str(", inline type: ");
		sb.append_str(self.inline_type.name());
		sb.append_char('}' as u16);
		sb.build()
	}
}

impl IJadxAttribute for AnonymousClassAttr {
	/// Java `@Override public AType<AnonymousClassAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		AnonymousClassAttr::get_attr_type(self)
	}

	/// Inherited `public final boolean keepLoaded()` (PinnedAttribute.java:5-7): the single body
	/// lives in `PinnedAttribute::keep_loaded`.
	fn keep_loaded(&self) -> bool {
		PinnedAttribute::keep_loaded()
	}

	/// Inherited IJadxAttribute.java:17-19 (toAttrString) delegates to AnonymousClassAttr.toString()
	/// (AnonymousClassAttr.java:61-63), which needs cx to render the outer ClassNode. The input-API
	/// trait is cx-free, so core rendering goes through `Attr::to_attr_string_cx` below.
	fn to_attr_string(&self) -> JStr {
		todo!(
			"IJadxAttribute.java:17-19: toAttrString() delegates to toString() (AnonymousClassAttr.java:62), which needs cx to render the outer ClassNode; the cx-free input-API trait method cannot run it. Core callers must use Attr::to_attr_string_cx"
		)
	}
}

/// Core attribute view (context.rs `Attr`): `IJadxAttribute.toAttrString()` -> `this.toString()`
/// with cx, i.e. `to_jstring(cx)`.
impl Attr for AnonymousClassAttr {
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
