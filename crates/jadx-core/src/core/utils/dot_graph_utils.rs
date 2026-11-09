// Ported from jadx-core/src/main/java/jadx/core/utils/DotGraphUtils.java

//! Java `public class DotGraphUtils`.
//!
//! Value class (TYPES.tsv): instance methods take `&self` / `&mut self` plus `cx` (they read the
//! method body) or `root` (root data only). Java statics are free functions in this module.
//!
//! - `IContainer` is the ref-enum `Container`, `IBlock` is `BlockRef`, `IRegion` is `RegionId`
//!   (TYPES.tsv). `instanceof` on them is a variant check / `AbstractRegionKind` check.
//! - `Set<IBlock>` is `std::collections::HashSet<BlockRef>` (as `RegionUtils.getAllRegionBlocks`
//!   takes it); only `contains`/`add`/`isEmpty` are used, never iterated.
//! - `Optional<IRegion> highlightRegion` is `Option<RegionId>` (as in `DotGraphVisitor`).
//! - `dot` / `conn` (OWNERSHIP.tsv: `ICodeWriter`, concrete `SimpleCodeWriter`, owned, final) are
//!   always `new SimpleCodeWriter()` and never escape this object, so they are held as the concrete
//!   `SimpleCodeWriter`; calls go through the `ICodeWriter` trait.
//! - Body reads go through `cx.body()`: callers set `cx.mth` to the `mth` passed here.

use crate::api::i_code_writer::ICodeWriter;
use crate::api::impl_::simple_code_writer::SimpleCodeWriter;
use crate::api::java_method::JavaMethod;
use crate::core::codegen::method_gen::{self, FallbackOption};
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::class_info::{self, ClassInfo};
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::if_node::IfNode;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::i_region;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::regions::abstract_region::AbstractRegionKind;
use crate::core::dex::regions::conditions::if_region::IfRegion;
use crate::core::dex::regions::loops::loop_region::LoopRegion;
use crate::core::dex::regions::region::Region;
use crate::core::dex::regions::switch_region::SwitchRegion;
use crate::core::dex::regions::synchronized_region::SynchronizedRegion;
use crate::core::dex::regions::try_catch_region::TryCatchRegion;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::visitors::save_code;
use crate::core::utils::block_utils;
use crate::core::utils::files::file_utils;
use crate::core::utils::insn_utils;
use crate::core::utils::region_utils;
use crate::core::utils::string_utils;
use crate::core::utils::utils;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::{BlockId, ClassId, ClassInfoId, InsnId, MethodId, MethodInfoId, RegionId, Shared};
use crate::java::hash::identity_hash_stand_in;
use crate::java::io::File;
use crate::java::nio::file::JPath;
use std::collections::HashSet;
use crate::java::{JStr, JStrBuilder};

/// Java `private static final String NL = "\\l";`
const NL: &str = "\\l";
/// Java `private static final String NLQR = Matcher.quoteReplacement(NL);` (const-evaluable:
/// `quoteReplacement` prefixes each `\` and `$` with `\`, so `\l` becomes `\\l`).
const NLQR: &str = "\\\\l";
const PRINT_DOMINATORS: bool = false;
const PRINT_DOMINATORS_INFO: bool = false;
const MAX_REGION_NAME_LENGTH: i32 = 2000;

/// Java `public class DotGraphUtils`.
pub struct DotGraphUtils {
	dot: SimpleCodeWriter,
	conn: SimpleCodeWriter,

	use_regions: bool,
	raw_insn: bool,

	// if present, this region and it's children will still be drawn when not in regions mode.
	highlight_region: Option<RegionId>,

	// flag set when the highlighted region has been processed once, to avoid processing it's children
	// more than once
	processed_highlight_region: bool,
}

impl DotGraphUtils {
	/// Java `public DotGraphUtils(boolean useRegions, boolean rawInsn)`.
	pub fn new_boolean_boolean(use_regions: bool, raw_insn: bool) -> DotGraphUtils {
		DotGraphUtils::new_boolean_boolean_optional(use_regions, raw_insn, None)
	}

	/// Java `public DotGraphUtils(boolean useRegions, boolean rawInsn, Optional<IRegion> highlightRegion)`.
	#[allow(deprecated)] // Java calls the @Deprecated `new SimpleCodeWriter()`
	pub fn new_boolean_boolean_optional(
		use_regions: bool,
		raw_insn: bool,
		highlight_region: Option<RegionId>,
	) -> DotGraphUtils {
		DotGraphUtils {
			dot: SimpleCodeWriter::new(),
			conn: SimpleCodeWriter::new(),
			use_regions,
			raw_insn,
			highlight_region,
			processed_highlight_region: false,
		}
	}
}

// The default out directory for the method
/// Java `public static File getOutDir(MethodNode mth)`.
/// `JadxArgs.getOutDir()` may be null (`Option`).
pub fn get_out_dir(root: &RootNode, mth: MethodId) -> Option<File> {
	MethodNode::root(root, mth).get_args().get_out_dir().cloned()
}

impl DotGraphUtils {
	// The filename the method cfg would be stored in under the default out directory
	/// Java `public File getFullFile(MethodNode mth)`.
	pub fn get_full_file_method_node(&self, root: &RootNode, mth: MethodId) -> File {
		let out_dir = get_out_dir(root, mth);
		// JAVA: `outDir.toPath()` NPEs when JadxArgs.outDir is null.
		self.get_full_file_method_node_file(root, mth, &out_dir.expect("NPE: outDir.toPath()"))
	}

	// The filename the method cfg would be stored in under the given out directory
	/// Java `public File getFullFile(MethodNode mth, File outDir)`.
	pub fn get_full_file_method_node_file(&self, root: &RootNode, mth: MethodId, out_dir: &File) -> File {
		let mut file_name = JStrBuilder::new();
		file_name.append(&string_utils::escape(&MethodInfo::get_short_id(root, MethodNode::get_method_info(root, mth))));
		file_name.append_str(if self.use_regions { ".regions" } else { "" });
		file_name.append_str(if self.raw_insn { ".raw" } else { "" });
		file_name.append_str(".dot");
		let file_name = file_name.build();
		let parent_cls_info: ClassInfoId = ClassNode::get_class_info(root, MethodNode::get_parent_class(root, mth));
		let graphs_dir = ClassInfo::get_alias_full_path(root, parent_cls_info).concat(&JStr::from("_graphs"));
		let file = out_dir.to_path().resolve(&graphs_dir).resolve(&file_name).to_file();
		file_utils::cut_file_name(&file)
	}

	/// Java `public void dumpToFile(MethodNode mth)`.
	pub fn dump_to_file_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) {
		let dir = get_out_dir(cx.root, mth);
		// JAVA: a null outDir NPEs later in getFullFile (`outDir.toPath()`), after dumpToString.
		self.dump_to_file_method_node_file_opt(cx, mth, dir.as_ref());
	}

	/// Java `public void dumpToFile(MethodNode mth, File dir)`.
	pub fn dump_to_file_method_node_file(&mut self, cx: &mut Ctx<'_>, mth: MethodId, dir: &File) {
		self.dump_to_file_method_node_file_opt(cx, mth, Some(dir));
	}

	/// Body of Java `dumpToFile(MethodNode mth, File dir)`; `dir` is null only when reached from
	/// `dumpToFile(MethodNode)` with a null `JadxArgs.outDir`.
	fn dump_to_file_method_node_file_opt(&mut self, cx: &mut Ctx<'_>, mth: MethodId, dir: Option<&File>) {
		let graph = self.dump_to_string(cx, mth);
		let Some(graph) = graph else {
			return;
		};
		let file = self.get_full_file_method_node_file(cx.root, mth, dir.expect("NPE: outDir.toPath()"));
		save_code::save_string_file(&graph, &file);
	}

	/// Java `public @Nullable String dumpToString(MethodNode mth)`.
	pub fn dump_to_string(&mut self, cx: &mut Ctx<'_>, mth: MethodId) -> Option<JStr> {
		self.dot.start_line_string(&JStr::from("digraph \"CFG for"));
		let full_id = MethodInfo::get_full_id(cx.root, MethodNode::get_method_info(cx.root, mth));
		self.dot.add_string(&escape_string(&full_id));
		self.dot.add_string(&JStr::from("\" {"));

		let mut enter_block: Option<BlockId> = MethodNode::get_enter_block(cx, mth);
		if self.use_regions {
			if MethodNode::get_region(cx, mth).is_none() {
				return None;
			}
			self.process_method_region(cx, mth);
		} else {
			let mut blocks: Option<Vec<BlockId>> = MethodNode::get_basic_blocks(cx, mth).map(|b| b.to_vec());
			if blocks.is_none() {
				let insn_arr: Option<Vec<Option<InsnId>>> = MethodNode::get_instructions(cx, mth).map(|a| a.to_vec());
				let Some(insn_arr) = insn_arr else {
					return None;
				};
				let block: BlockId = BlockNode::new(cx, 0, 0, 0);
				for insn in insn_arr {
					if let Some(insn) = insn {
						BlockNode::get_instructions_mut(cx, block).add(insn);
					}
				}
				enter_block = Some(block);
				// Java: Collections.singletonList(block) (only iterated here)
				blocks = Some(vec![block]);
			}
			for block in blocks.expect("checked above") {
				if self.processed_highlight_region
					&& self.highlight_region.is_some()
					&& region_utils::is_region_contains_block(
						cx,
						Container::AbstractRegion(self.highlight_region.expect("isPresent")),
						block,
					) {
					// Don't process blocks in the highlight region if it's already been processed, since processing the
					// region will already process all it's containing blocks.
					continue;
				}
				self.process_block_method_node_block_node(cx, mth, block);
			}
		}

		self.dot.start_line_string(&JStr::from("MethodNode[shape=record,label=\"{"));
		let acc = MethodNode::get_access_flags(cx.root, mth).make_string(true);
		self.dot.add_string(&escape_string(&acc));
		let mut sig = JStrBuilder::new();
		sig.append(&MethodNode::get_return_type(cx.root, mth).to_jstring());
		sig.append_str(" ");
		sig.append(&ClassNode::to_jstring(cx.root, MethodNode::get_parent_class(cx.root, mth)));
		sig.append_char('.' as u16);
		sig.append(&MethodNode::get_name(cx.root, mth));
		sig.append_char('(' as u16);
		let all_arg_regs = MethodNode::get_all_arg_regs(cx, mth);
		sig.append(&utils::list_to_string_iterable(cx, all_arg_regs.iter()));
		sig.append_str(") ");
		self.dot.add_string(&escape_string(&sig.build()));

		let attrs = self.attributes_string(cx, &cx.root.arenas.methods[mth]);
		if !attrs.is_empty() {
			self.dot.add_string(&JStr::from(" | ")).add_string(&attrs);
		}
		self.dot.add_string(&JStr::from("}\"];"));

		// JAVA: makeName(null) NPEs (`c.getClass()`) when the method has no enter block.
		let enter_name = self.make_name(cx, Container::BlockNode(enter_block.expect("NPE: makeName(enterBlock)")));
		self.dot.start_line_string(&JStr::from("MethodNode -> ")).add_string(&enter_name).add_char(';' as u16);

		let conn_str = self.conn.to_jstring();
		self.dot.add_string(&conn_str);

		self.dot.start_line_char('}' as u16);
		self.dot.start_line();

		Some(self.dot.finish().get().get_code_str())
	}

	/// Java `private void processMethodRegion(MethodNode mth)`.
	fn process_method_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId) {
		let blocks_size = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").len();
		let mut regions_blocks: HashSet<BlockRef> = HashSet::with_capacity(blocks_size);
		let mth_region = MethodNode::get_region(cx, mth).expect("NPE: mth.getRegion()");
		region_utils::get_all_region_blocks(cx, Container::AbstractRegion(mth_region), &mut regions_blocks);
		let handlers = MethodNode::get_exception_handlers(cx, mth).to_vec();
		for handler in handlers {
			let handler_region: Option<RegionId> = ExceptionHandler::get_handler_region(cx, handler);
			if let Some(handler_region) = handler_region {
				region_utils::get_all_region_blocks(cx, Container::AbstractRegion(handler_region), &mut regions_blocks);
			}
		}

		let mth_region = MethodNode::get_region(cx, mth).expect("NPE: mth.getRegion()");
		self.process_region(cx, mth, Container::AbstractRegion(mth_region), Some(&mut regions_blocks));
		let handlers = MethodNode::get_exception_handlers(cx, mth).to_vec();
		for h in handlers {
			if ExceptionHandler::get_handler_region(cx, h).is_some() {
				let hr = ExceptionHandler::get_handler_region(cx, h).expect("checked above");
				self.process_region(cx, mth, Container::AbstractRegion(hr), Some(&mut regions_blocks));
			}
		}

		let blocks = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
		for block in blocks {
			if !regions_blocks.contains(&BlockRef::BlockNode(block)) {
				self.process_block_method_node_block_node_boolean_boolean(cx, mth, block, true, false);
			}
		}
	}

	/// Java `private void processRegion(MethodNode mth, IContainer region, Set<IBlock> regionsBlocks)`.
	/// `regionsBlocks` is null when called for the highlight region from `processBlock`.
	fn process_region(
		&mut self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		region: Container,
		mut regions_blocks: Option<&mut HashSet<BlockRef>>,
	) {
		if let Container::AbstractRegion(r) = region {
			let mut line = JStrBuilder::new();
			line.append_str("subgraph ");
			line.append(&self.make_name(cx, region));
			line.append_str(" {");
			self.dot.start_line_string(&line.build());
			let mut line = JStrBuilder::new();
			line.append_str("color = ");
			line.append(&self.get_color_for_region(cx, r));
			self.dot.start_line_string(&line.build());
			let name = self.truncate_region_name(cx, r);
			self.dot.start_line_string(&JStr::from("label = \"")).add_string(&name);
			self.dot.add_string(&JStr::from("\";"));
			self.dot.start_line_string(&JStr::from("node [shape=record,color=blue];"));

			let sub_blocks: Vec<Container> = i_region::get_sub_blocks(cx, r).to_vec();
			for c in sub_blocks {
				self.process_region(cx, mth, c, regions_blocks.as_deref_mut());
			}

			self.dot.start_line_char('}' as u16);
		} else if let Container::BlockNode(b) = region {
			self.check_and_fix_floating_blocks(cx, mth, b, regions_blocks);
			self.process_block_method_node_block_node(cx, mth, b);
		} else if let Container::InsnContainer(c) = region {
			self.process_i_block_method_node_i_block(cx, mth, BlockRef::InsnContainer(c));
		}
	}

	/// Java `private String getColorForRegion(IRegion region)`.
	fn get_color_for_region(&self, cx: &Ctx<'_>, region: RegionId) -> JStr {
		let kind = &cx.body().regions[region].kind;
		if matches!(kind, AbstractRegionKind::IfRegion(..)) {
			return JStr::from("lightgoldenrod3");
		} else if matches!(kind, AbstractRegionKind::LoopRegion(..)) {
			return JStr::from("lightpink2");
		} else if matches!(kind, AbstractRegionKind::SwitchRegion(..)) {
			return JStr::from("lightsteelblue3");
		} else if matches!(kind, AbstractRegionKind::SynchronizedRegion(..)) {
			return JStr::from("mediumpurple3");
		} else if matches!(kind, AbstractRegionKind::TryCatchRegion(..)) {
			return JStr::from("olivedrab4");
		} else if cx.body().regions[region].contains_i_jadx_attr_type(&a_type::EXC_HANDLER) {
			return JStr::from("orangered4");
		}
		JStr::from("gray")
	}

	/// Java `private String truncateRegionName(IRegion r)`.
	fn truncate_region_name(&self, cx: &Ctx<'_>, r: RegionId) -> JStr {
		let mut region_name = region_to_jstring(cx, r);
		let attrs = self.attributes_string(cx, &cx.body().regions[r]);
		if !attrs.is_empty() {
			region_name = region_name.concat(&JStr::from(" | ")).concat(&attrs);
		}
		if region_name.len_utf16() as i32 > MAX_REGION_NAME_LENGTH {
			region_name = region_name.substring(0, MAX_REGION_NAME_LENGTH);
			region_name = region_name.concat(&JStr::from("..."));
		}
		region_name
	}

	/// A block is floating if it exists in no regions at all. These are placed in a region that makes
	/// sense for generation of this graph only, because otherwise the generated graph is unreadable.
	/// Java `private void checkAndFixFloatingBlocks(MethodNode mth, BlockNode block, Set<IBlock> regionBlocks)`.
	fn check_and_fix_floating_blocks(
		&mut self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		block: BlockId,
		region_blocks: Option<&mut HashSet<BlockRef>>,
	) {
		let Some(region_blocks) = region_blocks else {
			return;
		};
		if region_blocks.is_empty() {
			return;
		}

		// Heuristic: place the floating block in the same region as either it's predecessor or successor,
		// depending on which it has less of. This results in a more readable graph as a block with a single
		// predecessor will be placed near it.
		// JAVA: for-each over block.getSuccessors(); the body only appends to the writers and the set.
		let successors: Vec<BlockId> = BlockNode::get_successors(cx, block).to_vec();
		for floating in successors {
			if !region_blocks.contains(&BlockRef::BlockNode(floating))
				&& BlockNode::get_predecessors(cx, floating).len() <= BlockNode::get_successors(cx, floating).len()
			{
				// Set true on the pseudoInRegion to draw the block with a dotted outline and apply a marker to it
				// to notify that it isn't actually in this region.
				self.process_block_method_node_block_node_boolean_boolean(cx, mth, floating, true, true);
				region_blocks.insert(BlockRef::BlockNode(floating));
			}
		}

		let predecessors: Vec<BlockId> = BlockNode::get_predecessors(cx, block).to_vec();
		for floating in predecessors {
			if !region_blocks.contains(&BlockRef::BlockNode(floating))
				&& BlockNode::get_predecessors(cx, floating).len() > BlockNode::get_successors(cx, floating).len()
			{
				self.process_block_method_node_block_node_boolean_boolean(cx, mth, floating, true, true);
				region_blocks.insert(BlockRef::BlockNode(floating));
			}
		}
	}

	/// Java `private void processBlock(MethodNode mth, BlockNode block)`.
	fn process_block_method_node_block_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId, block: BlockId) {
		self.process_block_method_node_block_node_boolean_boolean(cx, mth, block, false, false);
	}

	/// Java `private void processBlock(MethodNode mth, BlockNode block, boolean error, boolean pseudoInRegion)`.
	fn process_block_method_node_block_node_boolean_boolean(
		&mut self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		block: BlockId,
		error: bool,
		pseudo_in_region: bool,
	) {
		if !self.processed_highlight_region
			&& self.highlight_region.is_some()
			&& region_utils::is_region_contains_block(
				cx,
				Container::AbstractRegion(self.highlight_region.expect("isPresent")),
				block,
			) {
			self.processed_highlight_region = true;
			let hr = self.highlight_region.expect("isPresent");
			self.process_region(cx, mth, Container::AbstractRegion(hr), None);
			return;
		}

		let is_mth_start = cx.body().blocks[block].contains_a_flag(AFlag::MTH_ENTER_BLOCK);
		let is_mth_end = cx.body().blocks[block].contains_a_flag(AFlag::MTH_EXIT_BLOCK);

		if is_mth_end {
			self.dot.start_line_string(&JStr::from("subgraph { rank = sink; "));
		}

		let name = self.make_name(cx, Container::BlockNode(block));
		self.dot.start_line_string(&name);
		self.dot.add_string(&JStr::from(" [shape=record,"));
		if error {
			self.dot.add_string(&JStr::from("color=red,"));
		}
		if pseudo_in_region {
			self.dot.add_string(&JStr::from("style = \"filled,dashed\""));
		} else {
			self.dot.add_string(&JStr::from("style = filled,"));
		}
		if is_mth_start || is_mth_end {
			self.dot.add_string(&JStr::from("fillcolor = \"#def3fd\","));
		} else {
			self.dot.add_string(&JStr::from("fillcolor = \"#f8fafb\","));
		}
		self.dot.add_string(&JStr::from("label=\"{"));
		let c_id = BlockNode::get_c_id(cx, block);
		self.dot.add_string(&JStr::from(c_id.to_string())).add_string(&JStr::from("\\:\\ "));
		self.dot.add_string(&insn_utils::format_offset(BlockNode::get_start_offset(cx, block)));
		if pseudo_in_region {
			self.dot.add_string(&JStr::from("\\nNOT IN ANY REGION"));
		}

		let attrs = self.attributes_string(cx, &cx.body().blocks[block]);
		if !attrs.is_empty() {
			self.dot.add_char('|' as u16).add_string(&attrs);
		}

		if PRINT_DOMINATORS_INFO {
			// JAVA: dot.add('|');
			// JAVA: dot.startLine("doms: ").add(escape(block.getDoms()));
			// JAVA: dot.startLine("\\lidom: ").add(escape(block.getIDom()));
			// JAVA: dot.startLine("\\lpost-doms: ").add(escape(block.getPostDoms()));
			// JAVA: dot.startLine("\\lpost-idom: ").add(escape(block.getIPostDom()));
			// JAVA: dot.startLine("\\ldom-f: ").add(escape(block.getDomFrontier()));
			// JAVA: dot.startLine("\\ldoms-on: ").add(escape(Utils.listToString(block.getDominatesOn())));
			// JAVA: dot.startLine("\\l");
			unreachable!("DEBUG-only (PRINT_DOMINATORS_INFO = false): DotGraphUtils.java:323");
		}
		let insns = self.insert_insns(cx, mth, BlockRef::BlockNode(block));
		if !insns.is_empty() {
			self.dot.add_char('|' as u16).add_string(&insns);
		}
		self.dot.add_string(&JStr::from("}\"];"));

		if is_mth_end {
			self.dot.add_string(&JStr::from("};"));
		}

		let mut false_path: Option<BlockId> = None;
		let last_insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(block)));
		if let Some(last_insn) = last_insn {
			if InsnNode::get_type(cx, last_insn) == InsnType::IF {
				false_path = IfNode::get_else_block(cx, last_insn);
			}
		}
		let successors: Vec<BlockId> = BlockNode::get_successors(cx, block).to_vec();
		for next in successors {
			let style = if Some(next) == false_path { "[style=dashed]" } else { "" };
			self.add_edge(cx, block, next, &JStr::from(style));
		}

		if PRINT_DOMINATORS {
			// JAVA: for (BlockNode c : block.getDominatesOn()) {
			// JAVA: 	conn.startLine(block.getCId() + " -> " + c.getCId() + "[color=green];");
			// JAVA: }
			// JAVA: for (BlockNode dom : BlockUtils.bitSetToBlocks(mth, block.getDomFrontier())) {
			// JAVA: 	conn.startLine("f_" + block.getCId() + " -> f_" + dom.getCId() + "[color=blue];");
			// JAVA: }
			unreachable!("DEBUG-only (PRINT_DOMINATORS = false): DotGraphUtils.java:353");
		}
	}

	/// Java `private void processIBlock(MethodNode mth, IBlock block)`.
	fn process_i_block_method_node_i_block(&mut self, cx: &mut Ctx<'_>, mth: MethodId, block: BlockRef) {
		self.process_i_block_method_node_i_block_boolean(cx, mth, block, false);
	}

	/// Java `private void processIBlock(MethodNode mth, IBlock block, boolean error)`.
	fn process_i_block_method_node_i_block_boolean(
		&mut self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		block: BlockRef,
		error: bool,
	) {
		let attrs = match block {
			BlockRef::BlockNode(b) => self.attributes_string(cx, &cx.body().blocks[b]),
			BlockRef::InsnContainer(c) => self.attributes_string(cx, &cx.body().rare().insn_containers[c]),
		};
		let name = self.make_name(cx, block_ref_to_container(block.clone()));
		self.dot.start_line_string(&name);
		self.dot.add_string(&JStr::from(" [shape=record,"));
		if error {
			self.dot.add_string(&JStr::from("color=red,"));
		}
		self.dot.add_string(&JStr::from("label=\"{"));
		if !attrs.is_empty() {
			self.dot.add_string(&attrs);
		}
		let insns = self.insert_insns(cx, mth, block);
		if !insns.is_empty() {
			self.dot.add_char('|' as u16).add_string(&insns);
		}
		self.dot.add_string(&JStr::from("}\"];"));
	}

	/// Java `private void addEdge(BlockNode from, BlockNode to, String style)`.
	fn add_edge(&mut self, cx: &Ctx<'_>, from: BlockId, to: BlockId, style: &JStr) {
		let from_name = self.make_name(cx, Container::BlockNode(from));
		let to_name = self.make_name(cx, Container::BlockNode(to));
		self.conn.start_line_string(&from_name).add_string(&JStr::from(" -> ")).add_string(&to_name);
		self.conn.add_string(style);
		self.conn.add_char(';' as u16);
	}

	/// Java `private String attributesString(IAttributeNode block)`.
	/// JAVA-NONDET: `getAttributesStringsList` iterates the attribute `IdentityHashMap`
	/// (OWNERSHIP.tsv `AttributeStorage.attributes`); Rust iterates in insertion order.
	fn attributes_string<N: IAttributeNode + ?Sized>(&self, cx: &Ctx<'_>, block: &N) -> JStr {
		let mut attrs = JStrBuilder::new();
		for attr in block.get_attributes_strings_list(cx).iter() {
			attrs.append(&escape_string(attr)).append_str(NL);
		}
		attrs.build()
	}

	/// Java `private String makeName(IContainer c)`.
	/// JAVA-NONDET: for `InsnContainer` and regions Java appends `c.hashCode()`, the identity hash
	/// (neither class overrides `hashCode`), which varies per JVM run; the stand-in is the arena index.
	fn make_name(&self, cx: &Ctx<'_>, c: Container) -> JStr {
		let name: JStr;
		if let Container::BlockNode(b) = c {
			name = JStr::from(format!("Node_{}", BlockNode::get_c_id(cx, b)));
		} else if let Container::InsnContainer(ic) = c {
			// Java: c.getClass().getSimpleName()
			let hash = identity_hash_stand_in(ic.0 as usize);
			name = JStr::from(format!("Node_{}_{}", "InsnContainer", hash));
		} else {
			let Container::AbstractRegion(r) = c else { unreachable!() };
			let hash = identity_hash_stand_in(r.0 as usize);
			let mut sb = JStrBuilder::new();
			sb.append_str("cluster_");
			// Java: c.getClass().getSimpleName()
			sb.append_str(region_simple_name(&cx.body().regions[r].kind));
			sb.append_char('_' as u16);
			sb.append_str(&hash.to_string());
			name = sb.build();
		}
		name
	}

	/// Java `private String insertInsns(MethodNode mth, IBlock block)`.
	#[allow(deprecated)] // Java calls the @Deprecated `new SimpleCodeWriter()`
	fn insert_insns(&self, cx: &mut Ctx<'_>, mth: MethodId, block: BlockRef) -> JStr {
		if self.raw_insn {
			let mut sb = JStrBuilder::new();
			let insns: Vec<InsnId> = BlockRef::get_instructions(cx, block).to_vec();
			for insn in insns {
				sb.append(&escape_object(cx, Some(&insn))).append_str(NL);
			}
			sb.build()
		} else {
			let code: Shared<dyn ICodeWriter> = Shared::new(SimpleCodeWriter::new()).upcast(|a| a as _);
			// Java: instructions.toArray(new InsnNode[0]) (no null slots)
			let instructions: Vec<Option<InsnId>> =
				BlockRef::get_instructions(cx, block).iter().map(|i| Some(*i)).collect();
			method_gen::add_fallback_insns(cx, &code, mth, &instructions, FallbackOption::BLOCK_DUMP);
			// For some reason, instructions here get put through an additional step of unescaping
			code.get().new_line();
			// Java: SimpleCodeWriter.toString() = getCodeStr()
			let code_str = code.get_ref().get_code_str();
			let mut str = escape_string(&code_str);
			let nl = JStr::from(NL);
			if str.starts_with(&nl) {
				str = str.substring_from(nl.len_utf16() as i32);
			}
			str
		}
	}
}

/// Java `public static String escape(Object obj)`.
pub fn escape_object<T: JavaToString + ?Sized>(cx: &Ctx<'_>, obj: Option<&T>) -> JStr {
	let Some(obj) = obj else {
		return JStr::from("null");
	};
	escape_string(&obj.java_to_string(cx))
}

/// Java `public static String escape(String string)`.
pub fn escape_string(string: &JStr) -> JStr {
	escape_string_string(string, &JStr::from(NLQR))
}

/// Java `public static String escape(String string, String newline)`.
/// `newline` is a `Matcher.replaceAll` replacement string (`\` escapes, `$n` group references).
pub fn escape_string_string(string: &JStr, newline: &JStr) -> JStr {
	let s = string
		.replace(&JStr::from("\\"), &JStr::from("")) // TODO replace \"
		.replace(&JStr::from("/"), &JStr::from("\\/"))
		.replace(&JStr::from(">"), &JStr::from("\\>"))
		.replace(&JStr::from("<"), &JStr::from("\\<"))
		.replace(&JStr::from("{"), &JStr::from("\\{"))
		.replace(&JStr::from("}"), &JStr::from("\\}"))
		.replace(&JStr::from("\""), &JStr::from("\\\""))
		.replace(&JStr::from("-"), &JStr::from("\\-"))
		.replace(&JStr::from("|"), &JStr::from("\\|"));
	// JAVA: .replaceAll("\\R", newline);
	replace_all_linebreaks(&s, newline)
}

/// Java `string.replaceAll("\\R", replacement)`: `\R` matches `\r\n` or any single
/// linebreak char `[\n\u000B\f\r\u0085\u2028\u2029]`; `replacement` follows
/// `Matcher.appendReplacement` rules (`\x` -> literal `x`, `$n` group reference; the
/// pattern has no capturing groups, so only `$0` is valid).
fn replace_all_linebreaks(string: &JStr, replacement: &JStr) -> JStr {
	let src = string.as_utf16();
	let mut out: Vec<u16> = Vec::with_capacity(src.len());
	let mut i = 0;
	while i < src.len() {
		let c = src[i];
		let match_len = if c == 0x0D && i + 1 < src.len() && src[i + 1] == 0x0A {
			2
		} else if matches!(c, 0x0A | 0x0B | 0x0C | 0x0D | 0x85 | 0x2028 | 0x2029) {
			1
		} else {
			0
		};
		if match_len == 0 {
			out.push(c);
			i += 1;
			continue;
		}
		append_replacement(&mut out, &replacement.as_utf16(), &src[i..i + match_len]);
		i += match_len;
	}
	JStr::from_utf16(&out)
}

/// `Matcher.appendReplacement` replacement processing for a pattern with group count 0.
fn append_replacement(out: &mut Vec<u16>, repl: &[u16], group0: &[u16]) {
	let mut cursor = 0;
	while cursor < repl.len() {
		let ch = repl[cursor];
		if ch == u16::from(b'\\') {
			cursor += 1;
			if cursor == repl.len() {
				// JAVA: throw new IllegalArgumentException("character to be escaped is missing");
				panic!("IllegalArgumentException: character to be escaped is missing");
			}
			out.push(repl[cursor]);
			cursor += 1;
		} else if ch == u16::from(b'$') {
			cursor += 1;
			if cursor == repl.len() {
				// JAVA: throw new IllegalArgumentException("Illegal group reference: group index is missing");
				panic!("IllegalArgumentException: Illegal group reference: group index is missing");
			}
			let next = repl[cursor];
			if next == u16::from(b'{') {
				// JAVA: named group; the \\R pattern has no named groups
				// -> IllegalArgumentException("No group with name {...}") (or a syntax error).
				panic!("IllegalArgumentException: No group with name");
			}
			let ref_num = i32::from(next) - i32::from(b'0');
			if !(0..=9).contains(&ref_num) {
				// JAVA: throw new IllegalArgumentException("Illegal group reference");
				panic!("IllegalArgumentException: Illegal group reference");
			}
			cursor += 1;
			// Further digits are only consumed while the number stays <= groupCount (0),
			// so a single digit is the whole reference.
			if ref_num != 0 {
				// JAVA: throw new IndexOutOfBoundsException("No group " + refNum);
				panic!("IndexOutOfBoundsException: No group {}", ref_num);
			}
			out.extend_from_slice(group0);
		} else {
			out.push(ch);
			cursor += 1;
		}
	}
}

// Consistently format names for graphs

/// Java `public static String classFormatName(ClassNode cls, boolean longName)`.
pub fn class_format_name_class_node_boolean(root: &RootNode, cls: ClassId, long_name: bool) -> JStr {
	class_format_name_class_info_boolean(root, ClassNode::get_class_info(root, cls), long_name)
}

/// Java `public static String classFormatName(ClassInfo cls, boolean longName)`.
pub fn class_format_name_class_info_boolean(root: &RootNode, cls: ClassInfoId, long_name: bool) -> JStr {
	if long_name {
		ClassInfo::get_alias_full_name(root, cls)
	} else {
		ClassInfo::get_alias_short_name(root, cls)
	}
}

/// Java `public static String methodFormatName(JavaMethod javaMethod, boolean longName)`.
pub fn method_format_name_java_method_boolean(root: &mut RootNode, java_method: &JavaMethod, long_name: bool) -> JStr {
	method_format_name_method_node_boolean(root, java_method.get_method_node(), long_name)
}

/// Java `public static String methodFormatName(MethodNode methodNode, boolean longName)`.
/// `argTypeFormatName` may intern a `ClassInfo`, so `root` is `&mut`.
pub fn method_format_name_method_node_boolean(root: &mut RootNode, method_node: MethodId, long_name: bool) -> JStr {
	if long_name {
		let parent_class: ClassId = MethodNode::get_parent_class(root, method_node);
		// Copied out of root: the closure below needs `&mut root` (Java never mutates the list here).
		let arg_types: Vec<ArgType> = MethodNode::get_arg_types(root, method_node).to_vec();
		let ret_type: ArgType = MethodNode::get_return_type(root, method_node);
		let mut sb = JStrBuilder::new();
		sb.append(&class_format_name_class_node_boolean(root, parent_class, true));
		sb.append_str(".");
		sb.append(&method_format_name_method_node_boolean(root, method_node, false));
		sb.append_char('(' as u16);
		sb.append(&utils::list_to_string_iterable_string_function(arg_types.iter(), &JStr::from(", "), |e: &ArgType| {
			arg_type_format_name(root, e, parent_class, true)
		}));
		sb.append_str("):");
		sb.append(&arg_type_format_name(root, &ret_type, parent_class, true));
		return sb.build();
	}
	MethodNode::get_alias(root, method_node)
}

/// Java `public static String unresolvedMethodFormatName(MethodInfo mthInfo, boolean longName)`.
pub fn unresolved_method_format_name(root: &RootNode, mth_info: MethodInfoId, long_name: bool) -> JStr {
	let name = MethodInfo::get_name(root, mth_info);
	if long_name {
		let class_name = ClassInfo::get_full_name(root, MethodInfo::get_decl_class(root, mth_info));
		let return_name = MethodInfo::get_return_type(root, mth_info).to_jstring();
		let arg_str = utils::list_to_string_iterable_function(
			MethodInfo::get_arguments_types(root, mth_info).iter(),
			|t: &ArgType| t.to_jstring(),
		);
		// Java: String.format("%s.%s(%s):%s", className, name, argStr, returnName)
		let mut sb = JStrBuilder::new();
		sb.append(&class_name);
		sb.append_char('.' as u16);
		sb.append(&name);
		sb.append_char('(' as u16);
		sb.append(&arg_str);
		sb.append_str("):");
		sb.append(&return_name);
		return sb.build();
	}
	name
}

/// Java `public static String interfaceFormatName(ArgType iface, ClassNode cls, boolean longName)`.
/// `ClassInfo.fromType` may intern a new `ClassInfo`, so `root` is `&mut`.
pub fn interface_format_name(root: &mut RootNode, iface: &ArgType, cls: ClassId, long_name: bool) -> JStr {
	// Java: cls.root() is the single RootNode, passed here as `root`.
	let _ = cls;
	let iface_info: ClassInfoId = class_info::from_type(root, iface);
	if long_name {
		ClassInfo::get_alias_full_name(root, iface_info)
	} else {
		ClassInfo::get_alias_short_name(root, iface_info)
	}
}

/// Java `public static String argTypeFormatName(ArgType arg, ClassNode cls, boolean longName)`.
/// `RootNode.resolveClassArgType` may intern a `ClassInfo`, so `root` is `&mut`.
pub fn arg_type_format_name(root: &mut RootNode, arg: &ArgType, cls: ClassId, long_name: bool) -> JStr {
	if arg.is_object() && !arg.is_generic_type() {
		// Java: cls.root() is the single RootNode, passed here as `root`.
		let _ = cls;
		let super_cls: Option<ClassId> = root.resolve_class_arg_type(arg);
		if let Some(super_cls) = super_cls {
			return class_format_name_class_node_boolean(root, super_cls, long_name);
		}
	}
	arg.to_jstring()
}

/// Java `public static String formatColor(Color color)`.
/// The shared core has no `java.awt.Color`; the parameter is its `(getRed(), getGreen(), getBlue())`
/// components (each 0..=255 in `java.awt.Color`).
pub fn format_color(color: (i32, i32, i32)) -> JStr {
	let (red, green, blue) = color;
	// Java: String.format("\"#%02x%02x%02x\"", ...)
	JStr::from(format!("\"#{:02x}{:02x}{:02x}\"", red, green, blue))
}

/// Java `public static String toDotNodeName(String fullName)`.
pub fn to_dot_node_name(full_name: &JStr) -> JStr {
	full_name.replace(&JStr::from("<"), &JStr::from("\\<")).replace(&JStr::from(">"), &JStr::from("\\>"))
}

// ---------------------------------------------------------------------------------------------
// Private helpers (no Java counterpart beyond the noted expression).
// ---------------------------------------------------------------------------------------------

/// `(IContainer) iblock`.
/// Java `c.getClass().getSimpleName()` on a concrete region.
fn region_simple_name(kind: &AbstractRegionKind) -> &'static str {
	match kind {
		AbstractRegionKind::Region(..) => "Region",
		AbstractRegionKind::SwitchRegion(..) => "SwitchRegion",
		AbstractRegionKind::SynchronizedRegion(..) => "SynchronizedRegion",
		AbstractRegionKind::TryCatchRegion(..) => "TryCatchRegion",
		AbstractRegionKind::IfRegion(..) => "IfRegion",
		AbstractRegionKind::LoopRegion(..) => "LoopRegion",
	}
}

/// Java `IRegion.toString()`: virtual `toString()` dispatched on the concrete region kind.
fn region_to_jstring(cx: &Ctx<'_>, region: RegionId) -> JStr {
	match &cx.body().regions[region].kind {
		AbstractRegionKind::Region(..) => Region::to_jstring(cx, region),
		AbstractRegionKind::SwitchRegion(..) => SwitchRegion::to_jstring(cx, region),
		AbstractRegionKind::SynchronizedRegion(..) => SynchronizedRegion::to_jstring(cx, region),
		AbstractRegionKind::TryCatchRegion(..) => TryCatchRegion::to_jstring(cx, region),
		AbstractRegionKind::IfRegion(..) => IfRegion::to_jstring(cx, region),
		AbstractRegionKind::LoopRegion(..) => LoopRegion::to_jstring(cx, region),
	}
}

fn block_ref_to_container(block: BlockRef) -> Container {
	match block {
		BlockRef::BlockNode(b) => Container::BlockNode(b),
		BlockRef::InsnContainer(c) => Container::InsnContainer(c),
	}
}
