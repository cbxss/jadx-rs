// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/DepthTraversal.java

use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, MethodId};
use crate::java::exceptions::{
	java_try, throw, JavaThrowable, BOOTSTRAP_METHOD_ERROR, CONCURRENT_MODIFICATION_EXCEPTION, EXCEPTION, STACK_OVERFLOW_ERROR,
};
use crate::java::{JStr, JStrBuilder};

// JAVA: `private DepthTraversal() {}` — the class has no instances, so no struct is ported; its
// static methods are free functions.

/// Java `public static void visit(IDexTreeVisitor visitor, ClassNode cls)`.
pub fn visit_i_dex_tree_visitor_class_node(visitor: &dyn IDexTreeVisitor, cx: &mut Ctx<'_>, cls: ClassId) {
	match java_try(|| {
		jadx_java::jframe!("jadx.core.dex.visitors.DepthTraversal", "visit", "DepthTraversal.java", 11; "visit");
		if visitor.visit_class_node(cx, cls)? {
			// JAVA: cls.getInnerClasses().forEach(inCls -> visit(visitor, inCls));
			// ArrayList.forEach: the size is read once; each step re-checks modCount and stops at the
			// first structural change, then throws ConcurrentModificationException. The owner's list is
			// a plain Vec with no modCount, so its length is the proxy: add_inner_class is the only
			// mutator and it only appends. The owner is re-read through the root on every step.
			let size = ClassNode::get_inner_classes(cx.root, cls).len();
			let mut i: usize = 0;
			while i < size && ClassNode::get_inner_classes(cx.root, cls).len() == size {
				let in_cls = ClassNode::get_inner_classes(cx.root, cls)[i];
				visit_i_dex_tree_visitor_class_node(visitor, cx, in_cls);
				i += 1;
			}
			if ClassNode::get_inner_classes(cx.root, cls).len() != size {
				throw(JavaThrowable::without_message(&CONCURRENT_MODIFICATION_EXCEPTION));
			}
			// JAVA: cls.getMethods().forEach(mth -> visit(visitor, mth));
			// getMethods() is null until set; Java's forEach would NPE, the getter panics the same way.
			let methods: Vec<MethodId> = ClassNode::get_methods(cx.root, cls).to_vec();
			for mth in methods {
				visit_i_dex_tree_visitor_method_node(visitor, cx, mth);
			}
		}
		Ok(())
	}) {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&STACK_OVERFLOW_ERROR) || e.is_instance_of(&BOOTSTRAP_METHOD_ERROR) || e.is_instance_of(&EXCEPTION) => {
			let msg = in_pass_message(e.class.simple_name(), visitor);
			jadx_java::jframe!("jadx.core.dex.visitors.DepthTraversal", "visit", "DepthTraversal.java", 16; "addError", "getClass", "getSimpleName");
			ClassNode::add_error(cx.root, cls, msg, e);
		}
		// Java: not caught by the multi-catch (an Error other than the listed ones): unchecked, propagates.
		Err(e) => throw(e),
	}
}

/// Java `public static void visit(IDexTreeVisitor visitor, MethodNode mth)`.
pub fn visit_i_dex_tree_visitor_method_node(visitor: &dyn IDexTreeVisitor, cx: &mut Ctx<'_>, mth: MethodId) {
	match java_try(|| {
		if cx.root.arenas.methods[mth].contains_i_jadx_attr_type(&a_type::JADX_ERROR) {
			return Ok(());
		}
		// `cx` focused on `mth` (the Java visitor receives `mth`; its body is `cx.body()`).
		jadx_java::jframe!("jadx.core.dex.visitors.DepthTraversal", "visit", "DepthTraversal.java", 25; "visit");
		visitor.visit_method_node(&mut cx.for_mth(mth), mth)
	}) {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&STACK_OVERFLOW_ERROR) || e.is_instance_of(&BOOTSTRAP_METHOD_ERROR) || e.is_instance_of(&EXCEPTION) => {
			let msg = in_pass_message(e.class.simple_name(), visitor);
			jadx_java::jframe!("jadx.core.dex.visitors.DepthTraversal", "visit", "DepthTraversal.java", 27; "addError", "getClass", "getSimpleName");
			MethodNode::add_error(cx.root, mth, msg, e);
		}
		// Java: not caught by the multi-catch (an Error other than the listed ones): unchecked, propagates.
		Err(e) => throw(e),
	}
}

/// Java `e.getClass().getSimpleName() + " in pass: " + visitor.getClass().getSimpleName()`.
/// The visitor's `getClass().getSimpleName()` is read through `getName()` (AbstractVisitor returns
/// `getClass().getSimpleName()`; a few visitors return a literal with the same text).
fn in_pass_message(exception_simple_name: &str, visitor: &dyn IDexTreeVisitor) -> JStr {
	let mut msg = JStrBuilder::new();
	msg.append_str(exception_simple_name);
	msg.append_str(" in pass: ");
	msg.append(&visitor.get_name());
	msg.build()
}
