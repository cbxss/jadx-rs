// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/RegionMakerVisitor.java

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::abstract_visitor;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::dex::visitors::regions::clean_regions;
use crate::core::dex::visitors::regions::maker::exc_handlers_region_maker::ExcHandlersRegionMaker;
use crate::core::dex::visitors::regions::maker::region_maker::RegionMaker;
use crate::core::dex::visitors::regions::maker::synchronized_region_maker;
use crate::core::dex::visitors::regions::post_process_regions;
use crate::core::dex::visitors::regions::process_try_catch_regions;
use crate::core::dex::visitors::shrink::code_shrink_visitor;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, MethodId};
use crate::java::{JResult, JStr};

/// Java `@JadxVisitor(name = "RegionMakerVisitor", desc = "Pack blocks into regions for code generation")`
/// on `public class RegionMakerVisitor extends AbstractVisitor`.
///
/// Annotation value for this use site (see `JadxVisitor`): `name` and `desc` as written in Java.
pub fn jadx_visitor_annotation() -> JadxVisitor {
	JadxVisitor::new(
		JStr::from("RegionMakerVisitor"),
		JStr::from("Pack blocks into regions for code generation"),
	)
}

/// Java `public class RegionMakerVisitor extends AbstractVisitor`.
///
/// No fields and only the implicit constructor, so it is a unit value (TYPES.tsv scope `value`,
/// equality `identity`). Its `AbstractVisitor` superclass has only no-op defaults (`init`,
/// `visit(ClassNode)`); the impl below forwards those to `abstract_visitor`.
pub struct RegionMakerVisitor;

impl RegionMakerVisitor {
	/// Java implicit public no-arg constructor.
	pub fn new() -> RegionMakerVisitor {
		RegionMakerVisitor
	}
}

crate::java_object!(RegionMakerVisitor, "jadx.core.dex.visitors.regions.RegionMakerVisitor");

impl IDexTreeVisitor for RegionMakerVisitor {
	/// Java `public void visit(MethodNode mth) throws JadxException`.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if MethodNode::is_no_code(&*cx.root, mth)
			|| MethodNode::get_basic_blocks(cx, mth)
				.expect("NPE: RegionMakerVisitor.java:21: mth.getBasicBlocks()")
				.is_empty()
		{
			return Ok(());
		}
		let mut rm = RegionMaker::new(cx, mth);
		let region = {
			jadx_java::jframe!("jadx.core.dex.visitors.regions.RegionMakerVisitor", "visit", "RegionMakerVisitor.java", 25; "setRegion", "makeMthRegion");
			rm.make_mth_region(cx)
		};
		MethodNode::set_region(cx, mth, region);
		if !MethodNode::is_no_exception_handlers(cx, mth) {
			ExcHandlersRegionMaker::new(mth, &mut rm).process(cx);
		}
		process_force_inline_insns(cx, mth);
		process_try_catch_regions::process(cx, mth);
		{
			jadx_java::jframe!("jadx.core.dex.visitors.regions.RegionMakerVisitor", "visit", "RegionMakerVisitor.java", 31; "process");
			post_process_regions::process(cx, mth);
		}
		clean_regions::process(cx, mth);
		if MethodNode::get_access_flags(&*cx.root, mth).is_synchronized() {
			synchronized_region_maker::remove_synchronized(cx, mth);
		}
		Ok(())
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		abstract_visitor::init(root)
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		abstract_visitor::visit_class_node(cx, cls)
	}

	/// Java `public String getName()`: "RegionMakerVisitor".
	fn get_name(&self) -> JStr {
		JStr::from("RegionMakerVisitor")
	}
}

/// Java `private static void processForceInlineInsns(MethodNode mth)`.
fn process_force_inline_insns(cx: &mut Ctx<'_>, mth: MethodId) {
	let cx_ro: &Ctx<'_> = &*cx;
	// Java: stream().flatMap(block -> block.getInstructions().stream()).anyMatch(..) (lazy, short-circuit)
	let need_shrink = MethodNode::get_basic_blocks(cx_ro, mth)
		.expect("NPE: RegionMakerVisitor.java:39: mth.getBasicBlocks()")
		.iter()
		.flat_map(|&block| BlockNode::get_instructions(cx_ro, block).iter())
		.any(|&insn| cx_ro.body().insns[insn].contains_a_flag(AFlag::FORCE_ASSIGN_INLINE));
	if need_shrink {
		code_shrink_visitor::shrink_method(cx, mth);
	}
}
