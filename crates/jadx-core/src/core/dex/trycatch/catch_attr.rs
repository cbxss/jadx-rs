// Ported from jadx-core/src/main/java/jadx/core/dex/trycatch/CatchAttr.java

use std::any::Any;

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::utils::utils;
use crate::ir::context::{Attr, Ctx, JavaToString};
use crate::ir::HandlerId;
use crate::java::{JStr, JStrBuilder};

/// Java `public class CatchAttr implements IJadxAttribute`.
///
/// Attribute value (TYPES.tsv scope `attr-value`, Rust type `CatchAttr`, equality `java`): stored in
/// `AttributeStorage` as an `AttrRef<dyn Attr>` handle, so it derives no `PartialEq`/`Hash`. Java
/// `equals`/`hashCode` compare the handlers with `ExceptionHandler.equals`/`hashCode`, which read IR,
/// so they are `java_equals` / `hash_code` taking `cx`.
///
/// Field per OWNERSHIP.tsv: `handlers` is `List<ExceptionHandler>` (final, `attr-value`, body scope)
/// -> `Vec<HandlerId>`.
pub struct CatchAttr {
	handlers: Vec<HandlerId>,
}

// `getClass().getName()` for the core attribute view (`Attr` supertrait). `hashCode` is overridden
// (`hash_code`), so no identity hash is tracked.
crate::java_object!(CatchAttr, "jadx.core.dex.trycatch.CatchAttr");

/// Java `public static CatchAttr build(List<ExceptionHandler> handlers)`.
///
/// Static method -> free function. Sorts the caller's list in place by handler offset (stable, as
/// `List.sort`), then stores it by reference (PORTING.md: caller-supplied list -> take ownership).
pub fn build(cx: &Ctx<'_>, mut handlers: Vec<HandlerId>) -> CatchAttr {
	handlers.sort_by(|a, b| {
		ExceptionHandler::get_handler_offset(cx, *a).cmp(&ExceptionHandler::get_handler_offset(cx, *b))
	});
	CatchAttr::new(handlers)
}

impl CatchAttr {
	/// Java `private CatchAttr(List<ExceptionHandler> handlers)`. Single constructor, so `new`.
	fn new(handlers: Vec<HandlerId>) -> CatchAttr {
		CatchAttr { handlers }
	}

	/// Java `public List<ExceptionHandler> getHandlers()`: the internal list (live view), returned by
	/// reference (PORTING.md "getter returning an internal list").
	pub fn get_handlers(&self) -> &[HandlerId] {
		&self.handlers
	}

	/// Java `public AType<CatchAttr> getAttrType()`: `return AType.EXC_CATCH;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::EXC_CATCH
	}

	/// Java `@Override public boolean equals(Object o)`.
	///
	/// `o` is an arbitrary `Object`, so it is passed as `&dyn Any`; `o instanceof CatchAttr` is the
	/// downcast. Elements are compared as Java `List.equals` does: same length and pairwise
	/// `ExceptionHandler.equals` in order.
	pub fn java_equals(&self, cx: &Ctx<'_>, o: &dyn Any) -> bool {
		let catch_attr = match o.downcast_ref::<CatchAttr>() {
			Some(c) => c,
			None => return false,
		};
		if std::ptr::eq(self, catch_attr) {
			return true;
		}
		let (a, b) = (self.get_handlers(), catch_attr.get_handlers());
		a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| ExceptionHandler::java_equals(cx, *x, *y))
	}

	/// Java `@Override public int hashCode()`: `getHandlers().hashCode()`, i.e. `List.hashCode`:
	/// `h = 1; for e: h = 31 * h + e.hashCode()` (32-bit wrapping).
	pub fn hash_code(&self, cx: &Ctx<'_>) -> i32 {
		self.get_handlers()
			.iter()
			.fold(1i32, |h, e| h.wrapping_mul(31).wrapping_add(ExceptionHandler::hash_code(cx, *e)))
	}

	/// Java `@Override public String toString()`: `"Catch: " + Utils.listToString(getHandlers())`.
	///
	/// `Utils.listToString(Iterable<?>)` joins with `", "` using `Objects::toString`; each element is
	/// an `ExceptionHandler` whose `toString()` reads the class names through `cx`, so the
	/// `Function<T, String>` overload is used with `ExceptionHandler::to_jstring(cx, id)`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("Catch: ");
		let list_str: JStr =
			utils::list_to_string_iterable_function(&self.handlers, |id: &HandlerId| ExceptionHandler::to_jstring(cx, *id));
		sb.append(&list_str);
		sb.build()
	}
}

impl IJadxAttribute for CatchAttr {
	/// Java `@Override public AType<CatchAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		CatchAttr::get_attr_type(self)
	}

	/// Inherited `IJadxAttribute.toAttrString()` default delegates to `toString()` (CatchAttr.java:
	/// `toString` needs `cx` to render the handlers' class names). The input-API trait is cx-free,
	/// so core callers must use `Attr::to_attr_string_cx` below.
	fn to_attr_string(&self) -> JStr {
		todo!(
			"IJadxAttribute.java: toAttrString() delegates to toString() (CatchAttr.java:50), which needs cx to render the ExceptionHandlers; the cx-free input-API trait method cannot run it. Core callers must use Attr::to_attr_string_cx"
		)
	}
}

/// Core attribute view (context.rs `Attr`): `toAttrString()` -> `this.toString()` with cx.
impl Attr for CatchAttr {
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

impl JavaToString for CatchAttr {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
