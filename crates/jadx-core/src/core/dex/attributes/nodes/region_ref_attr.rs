// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/RegionRefAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::nodes::i_container;
use crate::core::dex::nodes::i_container::Container;
use crate::ir::context::{Attr, Ctx};
use crate::ir::RegionId;
use crate::java::object::JavaObject;
use crate::java::{JStr, JStrBuilder};

/// Java `public class RegionRefAttr implements IJadxAttribute`.
/// Region created based on parent instruction.
///
/// Attribute object (TYPES.tsv scope `attr`, Rust `AttrRef<RegionRefAttr>`, identity equality):
/// stored in `AttributeStorage` as an `AttrRef` handle, so no `PartialEq` is derived.
///
/// Field per OWNERSHIP.tsv: `RegionRefAttr.region` is `IRegion` (final, body scope) -> `RegionId`.
pub struct RegionRefAttr {
	region: RegionId,
}

impl RegionRefAttr {
	/// Java `public RegionRefAttr(IRegion region)`.
	pub fn new(region: RegionId) -> Self {
		Self { region }
	}

	/// Java `public IRegion getRegion()`.
	pub fn get_region(&self) -> RegionId {
		self.region
	}

	/// Java `public AType<RegionRefAttr> getAttrType()`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		a_type::REGION_REF.clone()
	}

	/// Java `@Override public String toString()`: `"RegionRef:" + region.baseString()`.
	///
	/// `IRegion.baseString()` is `IContainer.baseString()`, which dispatches on the region's kind
	/// and therefore needs `cx`. The region is an arena object addressed by `RegionId`, so it is
	/// upcast to the `Container` ref-enum (TYPES.tsv `IContainer`) for the dispatch.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("RegionRef:");
		let base: JStr = i_container::base_string(cx, Container::AbstractRegion(self.region));
		sb.append(&base);
		sb.build()
	}
}

impl IJadxAttribute for RegionRefAttr {
	/// Java `@Override public AType<RegionRefAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		RegionRefAttr::get_attr_type(self)
	}

	/// Inherited `default boolean keepLoaded()` (IJadxAttribute.java): not overridden by
	/// `RegionRefAttr`, so the trait default `false` applies.
	///
	/// Inherited IJadxAttribute.java:17-19 (toAttrString) delegates to `RegionRefAttr.toString()`,
	/// which needs `cx` to render the region's `baseString()`. The input-API trait is cx-free, so
	/// core rendering goes through `Attr::to_attr_string_cx` below (context.rs v2.2 contract).
	fn to_attr_string(&self) -> JStr {
		todo!(
			"IJadxAttribute.java:17-19: toAttrString() delegates to toString() (RegionRefAttr.java:34), which needs cx to render region.baseString(); the cx-free input-API trait method cannot run it. Core callers must use Attr::to_attr_string_cx"
		)
	}
}

/// Core attribute view (context.rs `Attr`): `IJadxAttribute.toAttrString()` -> `this.toString()`
/// with cx, i.e. `to_jstring(cx)`.
impl Attr for RegionRefAttr {
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

/// `getClass().getName()` for the core attribute view (no identity hash: `hashCode` is never
/// called on this attribute).
impl JavaObject for RegionRefAttr {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.attributes.nodes.RegionRefAttr"
	}
}
