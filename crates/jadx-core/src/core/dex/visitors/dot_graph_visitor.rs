// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/DotGraphVisitor.java

use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::utils::dot_graph_utils::DotGraphUtils;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, MethodId, RegionId};
use crate::java::io::File;
use crate::java::{JResult, JStr};

/// Java `private static final String NL = "\\l";`
#[allow(dead_code)]
const NL: &str = "\\l";
/// Java `private static final String NLQR = Matcher.quoteReplacement(NL);`
/// (`quoteReplacement` escapes the backslash: `\l` -> `\\l`).
#[allow(dead_code)]
const NLQR: &str = "\\\\l";
/// Java `private static final boolean PRINT_DOMINATORS = false;`
#[allow(dead_code)]
const PRINT_DOMINATORS: bool = false;
/// Java `private static final boolean PRINT_DOMINATORS_INFO = false;`
#[allow(dead_code)]
const PRINT_DOMINATORS_INFO: bool = false;

/// Java `public class DotGraphVisitor extends AbstractVisitor`.
///
/// TYPES.tsv: scope `value`, identity equality (no `PartialEq`).
pub struct DotGraphVisitor {
	use_regions: bool,
	raw_insn: bool,

	// if present, this region and it's children will still be drawn when not in regions mode.
	/// OWNERSHIP.tsv `DotGraphVisitor.highlightRegion`: `Optional<IRegion>` -> `Option<RegionId>`.
	highlight_region: Option<RegionId>,
}

crate::java_object!(DotGraphVisitor, "jadx.core.dex.visitors.DotGraphVisitor");

impl DotGraphVisitor {
	/// Java `public static DotGraphVisitor dump()`.
	pub fn dump() -> DotGraphVisitor {
		DotGraphVisitor::new_boolean_boolean(false, false)
	}

	/// Java `public static DotGraphVisitor dumpRaw()`.
	pub fn dump_raw() -> DotGraphVisitor {
		DotGraphVisitor::new_boolean_boolean(false, true)
	}

	/// Java `public static DotGraphVisitor dumpRegions()`.
	pub fn dump_regions() -> DotGraphVisitor {
		DotGraphVisitor::new_boolean_boolean(true, false)
	}

	/// Java `public static DotGraphVisitor dumpRawRegions()`.
	pub fn dump_raw_regions() -> DotGraphVisitor {
		DotGraphVisitor::new_boolean_boolean(true, true)
	}

	/// Helper function to generate a cfg at a given point showing only one of the regions in the graph.
	/// Intended to be called during a debugging session to produce a CFG with only a region of interest,
	/// with DotGraphVisitor.debugDumpWithRegionHiglight(region).visit(mth);
	///
	/// @param region the region to show
	/// @return the visitor, to be invoked with `.visit(mth);`
	pub fn debug_dump_with_region_highlight(region: RegionId) -> DotGraphVisitor {
		DotGraphVisitor::new_boolean_boolean_optional(false, false, Some(region))
	}

	/// Java `private DotGraphVisitor(boolean useRegions, boolean rawInsn)`
	/// (OVERLOADS.tsv: `new_boolean_boolean`).
	fn new_boolean_boolean(use_regions: bool, raw_insn: bool) -> DotGraphVisitor {
		DotGraphVisitor::new_boolean_boolean_optional(use_regions, raw_insn, None)
	}

	/// Java `private DotGraphVisitor(boolean useRegions, boolean rawInsn, Optional<IRegion> highlightRegion)`
	/// (OVERLOADS.tsv: `new_boolean_boolean_optional`).
	fn new_boolean_boolean_optional(use_regions: bool, raw_insn: bool, highlight_region: Option<RegionId>) -> DotGraphVisitor {
		DotGraphVisitor { use_regions, raw_insn, highlight_region }
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}

	/// Java `@Override public void visit(MethodNode mth)` (OVERLOADS.tsv: `visit_method_node`).
	/// Java declares no `throws`, so no `JResult` here; the trait impl wraps it.
	pub fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) {
		if MethodNode::is_no_code(cx.root, mth) {
			return;
		}
		DotGraphUtils::new_boolean_boolean_optional(self.use_regions, self.raw_insn, self.highlight_region)
			.dump_to_file_method_node(cx, mth);
	}

	/// Java `public void save(File dir, MethodNode mth)`.
	pub fn save(&self, cx: &mut Ctx<'_>, dir: &File, mth: MethodId) {
		if MethodNode::is_no_code(cx.root, mth) {
			return;
		}
		DotGraphUtils::new_boolean_boolean_optional(self.use_regions, self.raw_insn, self.highlight_region)
			.dump_to_file_method_node_file(cx, mth, dir);
	}
}

impl IDexTreeVisitor for DotGraphVisitor {
	/// Java `@Override public String getName()`.
	fn get_name(&self) -> JStr {
		JStr::from("DotGraphVisitor")
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		// no op implementation
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation, `return true`.
	fn visit_class_node(&mut self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		// no op implementation
		Ok(true)
	}

	/// Java `visit(MethodNode)`: delegates to the inherent override above.
	fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		DotGraphVisitor::visit_method_node(self, cx, mth);
		Ok(())
	}
}
