// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/RenameReasonAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::attr_node::AttrNode;
use crate::ir::context::{Attr, Ctx};
use crate::ir::{AttrRef, Shared};
use crate::java::{JStr, JStrBuilder};

/// Java `public class RenameReasonAttr implements IJadxAttribute`.
///
/// Attribute object (TYPES.tsv scope `attr`, Rust `AttrRef<RenameReasonAttr>`, identity equality):
/// stored in `AttributeStorage` as an `AttrRef` handle, so no `PartialEq` is derived.
///
/// Field per OWNERSHIP.tsv: `RenameReasonAttr.description` is `String` -> `Option<JStr>`. Java
/// `null` is represented by `None`; every Java operation that reads it on `null` (`isEmpty()` in
/// `append`) panics like the NPE it would throw.
pub struct RenameReasonAttr {
	description: Option<JStr>,
}

crate::java_object!(RenameReasonAttr, "jadx.core.dex.attributes.nodes.RenameReasonAttr");

impl RenameReasonAttr {
	/// Java `public static RenameReasonAttr forNode(AttrNode node)`.
	pub fn for_node(node: &mut AttrNode) -> AttrRef<RenameReasonAttr> {
		let rename_reason_attr: Option<AttrRef<RenameReasonAttr>> =
			node.get::<RenameReasonAttr>(&a_type::RENAME_REASON);
		if let Some(rename_reason_attr) = rename_reason_attr {
			return rename_reason_attr;
		}
		let new_attr: AttrRef<RenameReasonAttr> = Shared::new(RenameReasonAttr::new());
		let attr: AttrRef<dyn Attr> = new_attr.clone().upcast(|a| a as _);
		node.add_attr_i_jadx_attribute(attr);
		new_attr
	}

	/// Java `public RenameReasonAttr()`: `this.description = "";`.
	pub fn new() -> RenameReasonAttr {
		RenameReasonAttr {
			description: Some(JStr::new()),
		}
	}

	/// Java `public RenameReasonAttr(String description)`.
	pub fn new_string(description: JStr) -> RenameReasonAttr {
		RenameReasonAttr {
			description: Some(description),
		}
	}

	/// Java `public RenameReasonAttr(AttrNode node)`.
	pub fn new_attr_node(node: &AttrNode) -> RenameReasonAttr {
		let rename_reason_attr: Option<AttrRef<RenameReasonAttr>> =
			node.get::<RenameReasonAttr>(&a_type::RENAME_REASON);
		let description = match rename_reason_attr {
			Some(rename_reason_attr) => rename_reason_attr.get().description.clone(),
			None => Some(JStr::new()),
		};
		RenameReasonAttr { description }
	}

	/// Java `public RenameReasonAttr(AttrNode node, boolean notValid, boolean notPrintable)`:
	/// `this(node);` then the optional `notValid()` / `notPrintable()` calls.
	pub fn new_attr_node_boolean_boolean(
		node: &AttrNode,
		not_valid: bool,
		not_printable: bool,
	) -> RenameReasonAttr {
		let mut this = RenameReasonAttr::new_attr_node(node);
		if not_valid {
			this.not_valid();
		}
		if not_printable {
			this.not_printable();
		}
		this
	}

	/// Java `public RenameReasonAttr notValid()`: `return append("not valid java name");`.
	pub fn not_valid(&mut self) -> &mut RenameReasonAttr {
		self.append(&JStr::from("not valid java name"))
	}

	/// Java `public RenameReasonAttr notPrintable()`:
	/// `return append("contains not printable characters");`.
	pub fn not_printable(&mut self) -> &mut RenameReasonAttr {
		self.append(&JStr::from("contains not printable characters"))
	}

	/// Java `public RenameReasonAttr append(String reason)`: mutates in place and returns `this`.
	pub fn append(&mut self, reason: &JStr) -> &mut RenameReasonAttr {
		let new_description: JStr = {
			let description: &JStr = self
				.description
				.as_ref()
				.expect("NullPointerException: RenameReasonAttr.description is null");
			if description.is_empty() {
				// Java: description += reason;
				description.concat(reason)
			} else {
				// Java: description += " and " + reason;
				let mut sb = JStrBuilder::new();
				sb.append(description);
				sb.append_str(" and ");
				sb.append(reason);
				sb.build()
			}
		};
		self.description = Some(new_description);
		self
	}

	/// Java `public String getDescription()`.
	pub fn get_description(&self) -> Option<&JStr> {
		self.description.as_ref()
	}

	/// Java `@Override public AType<RenameReasonAttr> getAttrType()`: `return AType.RENAME_REASON;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::RENAME_REASON
	}

	/// Java `@Override public String toString()`: `"RENAME_REASON:" + description`.
	/// A `null` description concatenates as `"null"`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("RENAME_REASON:");
		match &self.description {
			Some(description) => {
				sb.append(description);
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.build()
	}
}

impl IJadxAttribute for RenameReasonAttr {
	/// Java `@Override public AType<RenameReasonAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		RenameReasonAttr::get_attr_type(self)
	}

	/// Inherited IJadxAttribute.java:17-19 (toAttrString) delegates to `this.toString()`, which
	/// `RenameReasonAttr` overrides (`to_jstring`). That override reads no cx, so the cx-free trait
	/// method can return it directly.
	fn to_attr_string(&self) -> JStr {
		self.to_jstring()
	}
}

/// Core attribute view (`ir/context.rs` `Attr`): `toAttrString()` -> `this.toString()`, which reads
/// no cx, so it delegates to the cx-free `to_attr_string`.
impl Attr for RenameReasonAttr {
	fn trace(&self, _m: &mut crate::ir::sweep::Marker) {}
	fn to_attr_string_cx(&self, _cx: &Ctx<'_>) -> JStr {
		IJadxAttribute::to_attr_string(self)
	}
}

crate::java_to_string_no_cx!(RenameReasonAttr);
