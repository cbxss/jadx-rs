// Ported from jadx-core/src/main/java/jadx/core/utils/ErrorsCounter.java

use crate::core::consts;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::jadx_error::JadxError;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::i_dex_node::IDexNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::package_node::PackageNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::exceptions::jadx_overflow_exception::{self, JADX_OVERFLOW_EXCEPTION};
use crate::core::utils::utils::get_full_stack_trace;
use crate::ir::{ClassId, FieldId, MethodId, PackageId};
use crate::java::exceptions::{JavaThrowable, STACK_OVERFLOW_ERROR};
use crate::java::util::LinkedHashSet;
use crate::java::{JList, JStr, JStrBuilder};

/// `private static final boolean PRINT_MTH_SIZE = Consts.DEBUG;`
const PRINT_MTH_SIZE: bool = consts::DEBUG;

/// Java value of type `N extends IDexNode & IAttributeNode` (and the `IAttributeNode` elements of
/// `errorNodes` / `warnNodes`). Every value Java stores here comes through `error`/`warning`, whose
/// bound admits only the root arena nodes `ClassNode`, `MethodNode`, `FieldNode`, `PackageNode`
/// (`NotificationAttrNode` is abstract). Java `==`/identity hash on the node -> ID equality.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ErrorNodeRef {
	Class(ClassId),
	Method(MethodId),
	Field(FieldId),
	Pkg(PackageId),
}

impl From<ClassId> for ErrorNodeRef {
	fn from(id: ClassId) -> Self {
		ErrorNodeRef::Class(id)
	}
}

impl From<MethodId> for ErrorNodeRef {
	fn from(id: MethodId) -> Self {
		ErrorNodeRef::Method(id)
	}
}

impl From<FieldId> for ErrorNodeRef {
	fn from(id: FieldId) -> Self {
		ErrorNodeRef::Field(id)
	}
}

impl From<PackageId> for ErrorNodeRef {
	fn from(id: PackageId) -> Self {
		ErrorNodeRef::Pkg(id)
	}
}

impl ErrorNodeRef {
	/// `IDexNode.typeName()` dispatched to the implementor.
	fn type_name(self, root: &RootNode) -> JStr {
		match self {
			ErrorNodeRef::Class(id) => <ClassNode as IDexNode>::type_name(root, id),
			ErrorNodeRef::Method(id) => <MethodNode as IDexNode>::type_name(root, id),
			ErrorNodeRef::Field(id) => <FieldNode as IDexNode>::type_name(root, id),
			ErrorNodeRef::Pkg(id) => <PackageNode as IDexNode>::type_name(root, id),
		}
	}

	/// `node.toString()` of the implementor (string concatenation `"" + node`).
	fn to_jstring(self, root: &RootNode) -> JStr {
		match self {
			ErrorNodeRef::Class(id) => <ClassNode as IDexNode>::to_jstring(root, id),
			ErrorNodeRef::Method(id) => <MethodNode as IDexNode>::to_jstring(root, id),
			ErrorNodeRef::Field(id) => <FieldNode as IDexNode>::to_jstring(root, id),
			ErrorNodeRef::Pkg(id) => <PackageNode as IDexNode>::to_jstring(root, id),
		}
	}

	/// `IDexNode.getInputFileName()` dispatched to the implementor (null -> `None`).
	fn get_input_file_name(self, root: &RootNode) -> Option<JStr> {
		match self {
			ErrorNodeRef::Class(id) => <ClassNode as IDexNode>::get_input_file_name(root, id),
			ErrorNodeRef::Method(id) => <MethodNode as IDexNode>::get_input_file_name(root, id),
			ErrorNodeRef::Field(id) => <FieldNode as IDexNode>::get_input_file_name(root, id),
			ErrorNodeRef::Pkg(id) => <PackageNode as IDexNode>::get_input_file_name(root, id),
		}
	}

	/// `node.getClass().getSimpleName()` -> the literal Java simple name.
	fn simple_name(self) -> &'static str {
		match self {
			ErrorNodeRef::Class(_) => "ClassNode",
			ErrorNodeRef::Method(_) => "MethodNode",
			ErrorNodeRef::Field(_) => "FieldNode",
			ErrorNodeRef::Pkg(_) => "PackageNode",
		}
	}

	/// `node.addAttr(AType.JADX_ERROR, new JadxError(..))` on the arena node.
	fn add_jadx_error_attr(self, root: &mut RootNode, err: JadxError) {
		let type_ = &*a_type::JADX_ERROR;
		match self {
			ErrorNodeRef::Class(id) => root.arenas.classes[id].add_attr_i_jadx_attr_type_t(type_, err),
			ErrorNodeRef::Method(id) => root.arenas.methods[id].add_attr_i_jadx_attr_type_t(type_, err),
			ErrorNodeRef::Field(id) => root.arenas.fields[id].add_attr_i_jadx_attr_type_t(type_, err),
			ErrorNodeRef::Pkg(id) => root.arenas.packages[id].add_attr_i_jadx_attr_type_t(type_, err),
		}
	}
}

/// Java `public class ErrorsCounter`. Owned by `RootNode.errorsCounter` (OWNERSHIP.tsv).
#[derive(Default)]
pub struct ErrorsCounter {
	// JAVA-NONDET: Java `HashSet<IAttributeNode>` is identity-hashed (OWNERSHIP.tsv
	// HASH_KEY_IDENTITY_IDENTITY_MIXED_JAVA, ITERATED_JAVA_NONDET); Rust keeps insertion order.
	// Its only iteration into output (`printReport`) is sorted afterwards.
	error_nodes: LinkedHashSet<ErrorNodeRef>,
	errors_count: i32,
	// JAVA-NONDET: identity-hashed `HashSet<IAttributeNode>`; insertion order here.
	warn_nodes: LinkedHashSet<ErrorNodeRef>,
	warns_count: i32,
}

/// Java `public static <N extends IDexNode & IAttributeNode> String error(N node, String warnMsg,
/// Throwable th)`. `node.root()` is the `root` the caller holds (IDexNode.root contract).
pub fn error(root: &mut RootNode, node: impl Into<ErrorNodeRef>, warn_msg: JStr, th: Option<JavaThrowable>) -> JStr {
	jadx_java::jframe!("jadx.core.utils.ErrorsCounter", "error", "ErrorsCounter.java", 31; "root", "getErrorsCounter", "addError");
	ErrorsCounter::add_error(root, node.into(), warn_msg, th)
}

/// Java `public static <N extends IDexNode & IAttributeNode> void warning(N node, String warnMsg)`.
pub fn warning(root: &mut RootNode, node: impl Into<ErrorNodeRef>, warn_msg: JStr) {
	ErrorsCounter::add_warning(root, node.into(), warn_msg);
}

/// Java `public static String formatMsg(IDexNode node, String msg)`.
pub fn format_msg<I: Copy + Into<ErrorNodeRef>>(root: &RootNode, node: &I, msg: JStr) -> JStr {
	let node: ErrorNodeRef = (*node).into();
	let mut sb = JStrBuilder::new();
	sb.append(&msg);
	sb.append_str(" in ");
	sb.append(&node.type_name(root));
	sb.append_str(": ");
	sb.append(&node.to_jstring(root));
	sb.append_str(", file: ");
	// `"" + null` renders as "null"
	match node.get_input_file_name(root) {
		Some(f) => {
			sb.append(&f);
		}
		None => {
			sb.append_str("null");
		}
	}
	sb.build()
}

impl ErrorsCounter {
	/// Java `private synchronized <N extends IDexNode & IAttributeNode> String addError(N node,
	/// String error, @Nullable Throwable e)`.
	/// The counter is `root.errorsCounter` and the node lives in `root`'s arenas, so this takes
	/// `root` instead of `&mut self` (the receiver is `root.get_errors_counter_mut()`).
	// JAVA: synchronized(this)
	fn add_error(root: &mut RootNode, node: ErrorNodeRef, mut error: JStr, mut e: Option<JavaThrowable>) -> JStr {
		{
			let this = root.get_errors_counter_mut();
			this.error_nodes.insert(node);
			this.errors_count = this.errors_count.wrapping_add(1);
		}

		let mut msg = format_msg(root, &node, error.clone());
		if PRINT_MTH_SIZE {
			if let ErrorNodeRef::Method(mth) = node {
				let mut s = JStrBuilder::new();
				s.append_str("[");
				s.append_str(&MethodNode::get_insns_count(root, mth).to_string());
				s.append_str("] ");
				let mth_size = s.build();
				msg = mth_size.concat(&msg);
				error = mth_size.concat(&error);
			}
		}
		match &e {
			None => {
				tracing::error!("{}", msg);
			}
			Some(th) if th.is_instance_of(&STACK_OVERFLOW_ERROR) => {
				tracing::error!("{}, error: StackOverflowError", msg);
			}
			Some(th) if th.is_instance_of(&JADX_OVERFLOW_EXCEPTION) => {
				// don't print full stack trace
				let details: Option<JStr> = th.get_message().cloned();
				e = {
					jadx_java::jframe!("jadx.core.utils.ErrorsCounter", "addError", "ErrorsCounter.java", 59; throws);
					Some(jadx_overflow_exception::new(details.clone()))
				};
				match &details {
					Some(d) if !d.is_empty() => {
						tracing::error!("{}, details: {}", msg, d);
					}
					_ => {
						tracing::error!("{}", msg);
					}
				}
			}
			Some(th) => {
				// slf4j `LOG.error(msg, e)`: message, then the stack trace. The logger prints the full
				// trace; it does not run jadx's Utils.filter, which mutates the exception's frames
				// (the code comment printed later filters them once, as in Java).
				tracing::error!("{}\n{}", msg, get_full_stack_trace(th));
			}
		}
		node.add_jadx_error_attr(root, JadxError::new(error, e));
		msg
	}

	/// Java `private synchronized <N extends IDexNode & IAttributeNode> void addWarning(N node,
	/// String warn)`. Takes `root` for the same reason as `add_error`.
	// JAVA: synchronized(this)
	fn add_warning(root: &mut RootNode, node: ErrorNodeRef, warn: JStr) {
		{
			let this = root.get_errors_counter_mut();
			this.warn_nodes.insert(node);
			this.warns_count = this.warns_count.wrapping_add(1);
		}
		tracing::warn!("{}", format_msg(root, &node, warn));
	}

	/// Java `public void printReport()`. Takes `root` because `node.toString()` reads root data.
	pub fn print_report(&self, root: &RootNode) {
		if self.get_error_count() > 0 {
			tracing::error!("{} errors occurred in following nodes:", self.get_error_count());
			let mut errors: JList<JStr> = JList::with_capacity(self.error_nodes.len());
			for node in self.error_nodes.iter() {
				let node_name = JStr::from(node.simple_name()).replace(&JStr::from("Node"), &JStr::from(""));
				let mut sb = JStrBuilder::new();
				sb.append(&node_name);
				sb.append_str(": ");
				sb.append(&node.to_jstring(root));
				errors.add(sb.build());
			}
			// Collections.sort: stable, String.compareTo
			errors.sort_by(|a, b| a.java_cmp(b));
			for err in errors.iter() {
				tracing::error!("  {}", err);
			}
		}
		if self.get_warns_count() > 0 {
			tracing::warn!("{} warnings in {} nodes", self.get_warns_count(), self.warn_nodes.len());
		}
	}

	/// Java `public int getErrorCount()`.
	pub fn get_error_count(&self) -> i32 {
		self.errors_count
	}

	/// Java `public int getWarnsCount()`.
	pub fn get_warns_count(&self) -> i32 {
		self.warns_count
	}

	/// Java `public Set<IAttributeNode> getErrorNodes()` (live view).
	pub fn get_error_nodes(&self) -> &LinkedHashSet<ErrorNodeRef> {
		&self.error_nodes
	}

	/// Java `public Set<IAttributeNode> getWarnNodes()` (live view).
	pub fn get_warn_nodes(&self) -> &LinkedHashSet<ErrorNodeRef> {
		&self.warn_nodes
	}
}
