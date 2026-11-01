// Ported from jadx-core/src/main/java/jadx/core/dex/trycatch/TryEdge.java

//! Java `public final class TryEdge`.
//!
//! Represents an edge between two blocks representing an exit out of a try body.
//! The source block will be within the try body.
//!
//! Value type (TYPES.tsv: scope `value`, equality `java`). Fields per OWNERSHIP.tsv:
//! `source`/`target` are `BlockId`, `handler` is `Option<HandlerId>`, `type` is `TryEdgeType`.
//! `BlockNode.equals`/`hashCode` (cid) and `ExceptionHandler.equals`/`hashCode`/`toString` read
//! body data, so `equals`, `hashCode` and `toString` take `cx`.

use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::trycatch::try_edge_type::TryEdgeType;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::ids::{BlockId, HandlerId};
use crate::java::hash::{identity_hash_stand_in, objects_hash, JavaHash};
use crate::java::util::JavaEnum;
use crate::java::{JStr, JStrBuilder};
use crate::jthrow;

/// Java `public final class TryEdge`.
#[derive(Clone, Copy)]
pub struct TryEdge {
	/// Java `private final BlockNode source;`.
	source: BlockId,
	/// Java `private final BlockNode target;`.
	target: BlockId,
	/// Java `private final Optional<ExceptionHandler> handler;`.
	handler: Option<HandlerId>,
	/// Java `private final TryEdgeType type;`.
	type_: TryEdgeType,
}

impl TryEdge {
	/// Java `public TryEdge(BlockNode source, BlockNode target, TryEdgeType type)`
	/// -> `this(source, target, type, Optional.empty())`.
	pub fn new_block_node_block_node_try_edge_type(source: BlockId, target: BlockId, type_: TryEdgeType) -> TryEdge {
		TryEdge::new_block_node_block_node_try_edge_type_optional(source, target, type_, None)
	}

	/// Java `public TryEdge(BlockNode source, BlockNode target, @NotNull ExceptionHandler handler)`
	/// -> `this(source, target, TryEdgeType.HANDLER, Optional.of(handler))`.
	pub fn new_block_node_block_node_exception_handler(source: BlockId, target: BlockId, handler: HandlerId) -> TryEdge {
		TryEdge::new_block_node_block_node_try_edge_type_optional(source, target, TryEdgeType::HANDLER, Some(handler))
	}

	/// Java `public TryEdge(BlockNode source, BlockNode target, TryEdgeType type, Optional<ExceptionHandler> handler)`.
	pub fn new_block_node_block_node_try_edge_type_optional(
		source: BlockId,
		target: BlockId,
		type_: TryEdgeType,
		handler: Option<HandlerId>,
	) -> TryEdge {
		let edge = TryEdge {
			source,
			target,
			handler,
			type_,
		};

		if edge.is_handler_exit() && handler.is_none() {
			jthrow!(
				JADX_RUNTIME_EXCEPTION,
				"Attempted to add a null exception handler as an edge of \"{}\" type",
				type_.to_jstring()
			);
		} else if edge.is_not_handler_exit() && handler.is_some() {
			jthrow!(
				JADX_RUNTIME_EXCEPTION,
				"Attempted to add an exception handler as an edge of \"{}\" type",
				type_.to_jstring()
			);
		}
		edge
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("TryEdge: [");
		sb.append(&self.type_.to_jstring());
		sb.append_char(b' ' as u16);
		sb.append(&BlockNode::to_jstring(cx, self.source));
		sb.append_str(" -> ");
		sb.append(&BlockNode::to_jstring(cx, self.target));
		sb.append_str("] - Handler: ");
		match self.handler {
			None => {
				sb.append_str("None");
			}
			Some(h) => {
				sb.append(&ExceptionHandler::to_jstring(cx, h));
			}
		}
		sb.build()
	}

	/// Java `@Override public boolean equals(Object obj)`.
	/// `obj` is statically a `TryEdge` (callers compare TryEdges; the `instanceof` check is a
	/// static fact). `handler.equals(other.handler)` is `Optional.equals`: both empty, or both
	/// present and `ExceptionHandler.equals`.
	pub fn java_equals(&self, cx: &Ctx<'_>, other: &TryEdge) -> bool {
		// JAVA: !(obj instanceof TryEdge) unreachable — parameter is `&TryEdge`
		BlockNode::java_equals(cx, self.source, other.source)
			&& BlockNode::java_equals(cx, self.target, other.target)
			&& optional_handler_equals(cx, self.handler, other.handler)
			&& self.type_ == other.type_
	}

	/// Java `@Override public int hashCode()`: `Objects.hash(source, target, type, handler)`.
	/// `type.hashCode()` is enum identity hash -> `identity_hash_stand_in(ordinal)`;
	/// `Optional.hashCode()` is `Objects.hashCode(value)` (0 when empty).
	pub fn hash_code(&self, cx: &Ctx<'_>) -> i32 {
		let handler_hash = match self.handler {
			None => 0,
			Some(h) => ExceptionHandler::hash_code(cx, h),
		};
		objects_hash(&[
			BlockNode::hash_code(cx, self.source),
			BlockNode::hash_code(cx, self.target),
			identity_hash_stand_in(self.type_.ordinal()),
			handler_hash,
		])
	}

	/// Java `public BlockNode getSource()`.
	pub fn get_source(&self) -> BlockId {
		self.source
	}

	/// Java `public BlockNode getTarget()`.
	pub fn get_target(&self) -> BlockId {
		self.target
	}

	/// Java `public TryEdgeType getType()`.
	pub fn get_type(&self) -> TryEdgeType {
		self.type_
	}

	/// Java `public boolean isHandlerExit()`.
	pub fn is_handler_exit(&self) -> bool {
		self.type_ == TryEdgeType::HANDLER
	}

	/// Java `public boolean isNotHandlerExit()`.
	pub fn is_not_handler_exit(&self) -> bool {
		!self.is_handler_exit()
	}

	/// Java `public ExceptionHandler getExceptionHandler()`.
	pub fn get_exception_handler(&self) -> HandlerId {
		if !self.is_handler_exit() {
			jthrow!(
				JADX_RUNTIME_EXCEPTION,
				"Attempted to get the exception handler of a non-handler edge type"
			);
		}

		match self.handler {
			None => jthrow!(
				JADX_RUNTIME_EXCEPTION,
				"Attempted to get the exception handler of a handler edge type, however none was present"
			),
			Some(h) => h,
		}
	}
}

/// Java `Optional<ExceptionHandler>.equals(Optional)`.
fn optional_handler_equals(cx: &Ctx<'_>, a: Option<HandlerId>, b: Option<HandlerId>) -> bool {
	match (a, b) {
		(None, None) => true,
		(Some(x), Some(y)) => ExceptionHandler::java_equals(cx, x, y),
		_ => false,
	}
}

/// `toString()` through a generic `T` needs `cx`.
impl JavaToString for TryEdge {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

/// Java `equals` without `cx`, so `TryEdge` can key `java::util::HashMap` (OWNERSHIP.tsv:
/// `HashMap<TryEdge, ..>` in TryCatchBlockAttr, TryEdgeScopeGroupMap, TryCatchEdgeBlockMap).
/// Matches `java_equals` within one method body:
/// - `BlockNode.equals` compares `cid`, and the body-arena index equals `cid` (see
///   `BlockNode::new`), so `BlockId` equality is `BlockNode.equals`.
/// - AttachTryCatchVisitor.createHandler builds one `ExceptionHandler` per handler offset
///   (reused via `ExcHandlerAttr`), and `ExceptionHandler.equals` compares `handlerOffset`, so two
///   distinct handlers are never equal and `HandlerId` equality is `ExceptionHandler.equals`.
/// - `TryEdgeType` is an enum: `equals` is identity.
impl PartialEq for TryEdge {
	fn eq(&self, other: &TryEdge) -> bool {
		self.source == other.source
			&& self.target == other.target
			&& self.handler == other.handler
			&& self.type_ == other.type_
	}
}

impl Eq for TryEdge {}

/// Java `hashCode()`: `Objects.hash(source, target, type, handler)` without `cx`.
/// `BlockId::java_hash` is `cid` (exact). `type.hashCode()` is the enum identity hash, so Java's
/// value already varies per JVM run (JAVA-NONDET); the `ExceptionHandler` content hash is replaced
/// by `identity_hash_stand_in(handler index)` (DIVERGENCES.md entry requested). `hash_code(cx)`
/// keeps the content-based form.
impl JavaHash for TryEdge {
	fn java_hash(&self) -> i32 {
		let handler_hash = match self.handler {
			None => 0,
			Some(h) => identity_hash_stand_in(h.0 as usize),
		};
		objects_hash(&[
			self.source.java_hash(),
			self.target.java_hash(),
			identity_hash_stand_in(self.type_.ordinal()),
			handler_hash,
		])
	}
}

/// `HashMap<TryEdge, _>` key (PORTING "XKey" rule): the edge plus its precomputed Java
/// `hashCode()` (`hash_code(cx)`, content-based). Keys are resolved through `TryEdge.equals`
/// (see `resolve`) before reaching a map, so `==` here compares the resolved edge's fields
/// directly (stands for reference identity of the key object). Shared by TryCatchBlockAttr,
/// TryEdgeScopeGroupMap and TryCatchEdgeBlockMap so the maps iterate in Java's order.
#[derive(Clone, Copy)]
pub struct TryEdgeKey {
	pub edge: TryEdge,
	pub hash: i32,
}

impl TryEdgeKey {
	/// Fresh key for `edge` (Java computes `hashCode()` on each keyed map operation).
	pub fn of(cx: &Ctx<'_>, edge: &TryEdge) -> TryEdgeKey {
		TryEdgeKey {
			edge: *edge,
			hash: edge.hash_code(cx),
		}
	}

	/// Java `HashMap` key matching: `hash == k.hash && key.equals(k)`; an existing equal key is
	/// returned (Java keeps the first-inserted key object), otherwise a fresh key.
	pub fn resolve<V>(cx: &Ctx<'_>, map: &crate::java::util::HashMap<TryEdgeKey, V>, edge: &TryEdge) -> TryEdgeKey {
		let hash: i32 = edge.hash_code(cx);
		for k in map.keys() {
			if k.hash == hash && edge.java_equals(cx, &k.edge) {
				return *k;
			}
		}
		TryEdgeKey { edge: *edge, hash }
	}

	/// The keyed edge.
	pub fn get_edge(&self) -> &TryEdge {
		&self.edge
	}
}

impl PartialEq for TryEdgeKey {
	/// Field-wise sameness (source, target, type, handler); equality was already resolved through
	/// `TryEdge.equals` in `resolve`.
	fn eq(&self, other: &TryEdgeKey) -> bool {
		self.edge.source == other.edge.source
			&& self.edge.target == other.edge.target
			&& self.edge.type_ == other.edge.type_
			&& self.edge.handler == other.edge.handler
	}
}

impl Eq for TryEdgeKey {}

impl JavaHash for TryEdgeKey {
	fn java_hash(&self) -> i32 {
		self.hash
	}
}
