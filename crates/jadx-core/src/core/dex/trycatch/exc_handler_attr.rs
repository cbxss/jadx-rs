// Ported from jadx-core/src/main/java/jadx/core/dex/trycatch/ExcHandlerAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::ir::context::{Attr, Ctx, JavaToString};
use crate::ir::{HandlerId, TryBlockId};
use crate::java::object::JavaObject;
use crate::java::{JStr, JStrBuilder};

/// Java `public class ExcHandlerAttr implements IJadxAttribute`.
///
/// Attribute value (TYPES.tsv scope `attr`, Rust type `AttrRef<ExcHandlerAttr>`, equality
/// `identity`): stored in `AttributeStorage` as an `AttrRef<dyn Attr>` handle, so it derives no
/// `PartialEq`/`Hash` and has no `equals`/`hashCode` override in Java.
///
/// Field per OWNERSHIP.tsv: `handler` is `ExceptionHandler` (final, `attr`, body scope) ->
/// `HandlerId`.
pub struct ExcHandlerAttr {
	handler: HandlerId,
}

impl ExcHandlerAttr {
	/// Java `public ExcHandlerAttr(ExceptionHandler handler)`. Single constructor, so `new`.
	pub fn new(handler: HandlerId) -> ExcHandlerAttr {
		ExcHandlerAttr { handler }
	}

	/// Java `@Override public AType<ExcHandlerAttr> getAttrType()`: `return AType.EXC_HANDLER;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::EXC_HANDLER
	}

	/// Java `public TryCatchBlockAttr getTryBlock()`: `return handler.getTryBlock();`.
	///
	/// The handler's `tryBlock` field is nullable (OWNERSHIP.tsv `ExceptionHandler.tryBlock`), so the
	/// result is `Option<TryBlockId>`. Reads the handler through `cx`.
	pub fn get_try_block(&self, cx: &Ctx<'_>) -> Option<TryBlockId> {
		ExceptionHandler::get_try_block(cx, self.handler)
	}

	/// Java `public ExceptionHandler getHandler()`: `return handler;`.
	pub fn get_handler(&self) -> HandlerId {
		self.handler
	}

	/// Java `@Override public String toString()`: `"ExcHandler: " + handler`.
	///
	/// `ExceptionHandler.toString()` reads the class names through `cx`, so it takes `cx`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("ExcHandler: ");
		sb.append(&ExceptionHandler::to_jstring(cx, self.handler));
		sb.build()
	}
}

impl IJadxAttribute for ExcHandlerAttr {
	/// Java `@Override public AType<ExcHandlerAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		ExcHandlerAttr::get_attr_type(self)
	}

	// JAVA: inherited IJadxAttribute.toAttrString() -> toString(); per PORTING rule 17a the text
	// lives in `impl Attr::to_attr_string_cx` (needs cx), so the cx-free trait default is kept.
}

/// Core attribute view (context.rs `Attr`): `toAttrString()` -> `this.toString()` with cx.
impl Attr for ExcHandlerAttr {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		#[allow(unused_imports)]
		use crate::ir::sweep::Trace;
		self.handler.trace(m);
	}
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

/// `getClass().getName()` for the core attribute view (no identity hash: `hashCode` is never
/// overridden or called on this attribute).
impl JavaObject for ExcHandlerAttr {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.trycatch.ExcHandlerAttr"
	}
}

impl JavaToString for ExcHandlerAttr {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
