// Ported from jadx-core/src/main/java/jadx/core/dex/trycatch/CatchAttr.java

use std::any::Any;

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::utils::{insn_utils, utils};
use crate::ir::context::{Attr, Ctx, JavaToString};
use crate::ir::{ClassInfoId, HandlerId};
use crate::java::hash;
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
///
/// `foreign` is set only on the attribute an `InsnTree` attaches to a stored insn materialized in
/// another method body (`ir/insn_tree.rs`): Java's copy shares the source method's `CatchAttr`,
/// whose `ExceptionHandler`s have no ID in the target body, so that attribute holds no `HandlerId`
/// (`handlers` is empty) and carries the handlers' display data instead (see `ForeignHandler`).
pub struct CatchAttr {
	handlers: Vec<HandlerId>,
	foreign: Option<Vec<ForeignHandler>>,
}

/// Display data of a source-method `ExceptionHandler` reached through a stored insn materialized in
/// another body, snapshotted at `InsnTree::copy_from`: what `ExceptionHandler.toString()`,
/// `getArgType()`, `getHandlerOffset()` and `getHandlerBlock()` (as a label, `getCId()`) return.
/// Divergence: a later change to the source handler (catch types, handler block) is not seen.
pub struct ForeignHandler {
	catch_types: Vec<ClassInfoId>,
	handler_offset: i32,
	handler_block_c_id: Option<i32>,
}

impl ForeignHandler {
	/// Snapshot of `handler` in `cx.body()` (the source method).
	pub fn snapshot(cx: &Ctx<'_>, handler: HandlerId) -> ForeignHandler {
		ForeignHandler {
			catch_types: ExceptionHandler::get_catch_types(cx, handler).to_vec(),
			handler_offset: ExceptionHandler::get_handler_offset(cx, handler),
			handler_block_c_id: ExceptionHandler::get_handler_block(cx, handler).map(|b| BlockNode::get_c_id(cx, b)),
		}
	}

	/// `ExceptionHandler.getArgType()` of the source handler.
	pub fn get_arg_type(&self, cx: &Ctx<'_>) -> ArgType {
		ExceptionHandler::arg_type_of(cx, &self.catch_types)
	}

	/// `ExceptionHandler.getHandlerOffset()` of the source handler.
	pub fn get_handler_offset(&self) -> i32 {
		self.handler_offset
	}

	/// `getHandlerBlock().getCId()` of the source handler (`None`: no handler block).
	pub fn get_handler_block_c_id(&self) -> Option<i32> {
		self.handler_block_c_id
	}

	/// `ExceptionHandler.toString()` of the source handler.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&ExceptionHandler::catch_types_to_str(cx, &self.catch_types));
		sb.append_str(" -> ");
		sb.append(&insn_utils::format_offset(self.handler_offset));
		sb.build()
	}

	/// `ExceptionHandler.equals` without the `tryBlock` part (a foreign try block has no ID here).
	fn java_equals(&self, cx: &Ctx<'_>, o: &ForeignHandler) -> bool {
		self.handler_offset == o.handler_offset
			&& self.catch_types.len() == o.catch_types.len()
			&& self
				.catch_types
				.iter()
				.zip(o.catch_types.iter())
				.all(|(&x, &y)| ClassInfo::java_equals(&*cx.root, x, Some(y)))
	}

	/// `ExceptionHandler.hashCode()`: `Objects.hash(catchTypes, handlerOffset)`.
	fn hash_code(&self, cx: &Ctx<'_>) -> i32 {
		let catch_types_hash: i32 = self.catch_types.iter().fold(1i32, |acc, &c| {
			acc.wrapping_mul(31).wrapping_add(ClassInfo::java_hash(&*cx.root, c))
		});
		hash::objects_hash(&[catch_types_hash, self.handler_offset])
	}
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
		CatchAttr { handlers, foreign: None }
	}

	/// The source method's `CatchAttr` as seen from another body (see `foreign` on the struct).
	pub fn foreign(handlers: Vec<ForeignHandler>) -> CatchAttr {
		CatchAttr { handlers: Vec::new(), foreign: Some(handlers) }
	}

	/// Handlers of a foreign attribute (`None` for an attribute of this body).
	pub fn get_foreign_handlers(&self) -> Option<&[ForeignHandler]> {
		self.foreign.as_deref()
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
		match (&self.foreign, &catch_attr.foreign) {
			(None, None) => {}
			(Some(a), Some(b)) => return a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x.java_equals(cx, y)),
			// handlers of different methods: their try blocks differ
			_ => return false,
		}
		let (a, b) = (self.get_handlers(), catch_attr.get_handlers());
		a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| ExceptionHandler::java_equals(cx, *x, *y))
	}

	/// Java `@Override public int hashCode()`: `getHandlers().hashCode()`, i.e. `List.hashCode`:
	/// `h = 1; for e: h = 31 * h + e.hashCode()` (32-bit wrapping).
	pub fn hash_code(&self, cx: &Ctx<'_>) -> i32 {
		if let Some(foreign) = &self.foreign {
			return foreign.iter().fold(1i32, |h, e| h.wrapping_mul(31).wrapping_add(e.hash_code(cx)));
		}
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
		let list_str: JStr = match &self.foreign {
			None => utils::list_to_string_iterable_function(&self.handlers, |id: &HandlerId| {
				ExceptionHandler::to_jstring(cx, *id)
			}),
			Some(foreign) => utils::list_to_string_iterable_function(foreign, |h: &ForeignHandler| h.to_jstring(cx)),
		};
		sb.append(&list_str);
		sb.build()
	}
}

impl IJadxAttribute for CatchAttr {
	/// Java `@Override public AType<CatchAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		CatchAttr::get_attr_type(self)
	}

	// `toAttrString()` (inherited default -> `toString()`) needs cx, so per PORTING.md resolved
	// question 17a core attributes do not override the cx-free `to_attr_string`; the text is in
	// `impl Attr::to_attr_string_cx` below.
}

/// Core attribute view (context.rs `Attr`): `toAttrString()` -> `this.toString()` with cx.
impl Attr for CatchAttr {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		#[allow(unused_imports)]
		use crate::ir::sweep::Trace;
		self.handlers.trace(m);
	}
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

impl JavaToString for CatchAttr {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
