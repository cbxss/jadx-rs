// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/blocks/BlockFinisher.java

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, MethodId};
use crate::java::{JResult, JStr};

/// Java:
/// ```java
/// public class BlockFinisher extends AbstractVisitor
/// ```
///
/// Value class (TYPES.tsv scope `value`, identity equality): no fields, no `PartialEq`.
/// The `AbstractVisitor` defaults (`init`, `visit(ClassNode)`, `getName`, `toString`) are spelled
/// out in the `IDexTreeVisitor` impl below with AbstractVisitor's exact bodies.
pub struct BlockFinisher;

crate::java_object!(BlockFinisher, "jadx.core.dex.visitors.blocks.BlockFinisher");

impl BlockFinisher {
	/// Implicit default constructor.
	pub fn new() -> BlockFinisher {
		BlockFinisher
	}

	/// Java `@Override public void visit(MethodNode mth)` (OVERLOADS.tsv: `visit_method_node`).
	/// The Java override declares no checked exception; the trait impl wraps it in `Ok`.
	pub fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) {
		if MethodNode::is_no_code(&cx.root, mth)
			|| MethodNode::get_basic_blocks(cx, mth)
				.expect("NPE: MethodNode.getBasicBlocks() is null")
				.is_empty()
		{
			return;
		}
		if !cx.root.arenas.methods[mth].contains_a_flag(AFlag::DISABLE_BLOCKS_LOCK) {
			MethodNode::finish_basic_blocks(cx, mth);
		}
	}

	/// Java `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	pub fn get_name(&self) -> JStr {
		JStr::from("BlockFinisher")
	}

	/// Java `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for BlockFinisher {
	fn default() -> Self {
		BlockFinisher::new()
	}
}

impl IDexTreeVisitor for BlockFinisher {
	fn get_name(&self) -> JStr {
		BlockFinisher::get_name(self)
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		// no op implementation
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&mut self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		// no op implementation
		Ok(true)
	}

	/// Java `visit(MethodNode)`: delegates to the inherent override above.
	fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		BlockFinisher::visit_method_node(self, cx, mth);
		Ok(())
	}
}
