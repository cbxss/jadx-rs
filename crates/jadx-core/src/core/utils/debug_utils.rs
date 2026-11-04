// Ported from jadx-core/src/main/java/jadx/core/utils/DebugUtils.java

//! Use these methods only for debug purpose.
//! CheckStyle will reject usage of this class.
//!
//! Java `public class DebugUtils` has only static members and a private constructor, so it is a
//! module of free functions (PORTING.md "Java `static` methods → free functions").
//!
//! - `Predicate<MethodNode>` → `dyn Fn(&RootNode, MethodId) -> bool` (`MethodNode.getName()` is a
//!   root-scope read).
//! - The anonymous `AbstractVisitor` subclasses are private structs implementing `IDexTreeVisitor`,
//!   each with its javac binary name (`DebugUtils$1`, `$2`, `$4`; `$3` is the anonymous
//!   `TracedRegionVisitor` in `printRegionsWithBlock`). The factories return
//!   `Shared<dyn IDexTreeVisitor>` (PORTING.md rule 9: identity interface, empty Rust column).
//! - `private static Map<String, Long> execTimes` is static mutable state with no `RootNode` in
//!   reach of its static methods; it is a process-wide `Mutex` here (see `EXEC_TIMES`).

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

use crate::api::i_code_info::ICodeInfo;
use crate::api::i_code_writer::ICodeWriter;
use crate::api::impl_::simple_code_writer::SimpleCodeWriter;
use crate::core::codegen::condition_gen::ConditionGen;
use crate::core::codegen::insn_gen::InsnGen;
use crate::core::codegen::method_gen;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::method_override_attr::MethodOverrideAttr;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::clsp::clsp_method::ClspMethod;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::i_method_details::MethodDetails;
use crate::core::dex::nodes::i_region;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::regions::abstract_region::AbstractRegionKind;
use crate::core::dex::regions::conditions::condition_region::ConditionRegion;
use crate::core::dex::regions::conditions::if_condition::IfCondition;
use crate::core::dex::visitors::abstract_visitor;
use crate::core::dex::visitors::dot_graph_visitor::DotGraphVisitor;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::regions::depth_region_traversal;
use crate::core::dex::visitors::regions::i_region_visitor::IRegionVisitor;
use crate::core::utils::exceptions::codegen_exception::CODEGEN_EXCEPTION;
use crate::core::utils::string_utils;
use crate::core::utils::utils;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::{AttrRef, BlockId, ClassId, MethodId, RegionId, Shared};
use crate::java::exceptions::{java_try, throw, EXCEPTION, NO_SUCH_ELEMENT_EXCEPTION, NULL_POINTER_EXCEPTION};
use crate::java::util::{ConcurrentHashMap, LinkedHashSet};
use crate::java::io::File;
use crate::java::{JResult, JStr, JStrBuilder, JavaThrowable};
use crate::java::lang::System;

/// Java `public static final Predicate<MethodNode> TEST_MTH_FILTER = mth -> mth.getName().equals("test");`
pub static TEST_MTH_FILTER: fn(&RootNode, MethodId) -> bool = |root, mth| MethodNode::get_name(root, mth) == "test";

/// Java `public static void dump(MethodNode mth)` (OVERLOADS.tsv: `dump_method_node`).
pub fn dump_method_node(cx: &mut Ctx<'_>, mth: MethodId) {
	dump_method_node_string(cx, mth, &JStr::from("dump"));
}

/// Java `public static void dumpRaw(MethodNode mth, String desc, Predicate<MethodNode> dumpCondition)`
/// (OVERLOADS.tsv: `dump_raw_method_node_string_predicate`).
pub fn dump_raw_method_node_string_predicate(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	desc: &JStr,
	dump_condition: &dyn Fn(&RootNode, MethodId) -> bool,
) {
	if dump_condition(cx.root, mth) {
		dump_raw_method_node_string(cx, mth, desc);
	}
}

/// Java `public static void dumpRawTest(MethodNode mth, String desc)`.
pub fn dump_raw_test(cx: &mut Ctx<'_>, mth: MethodId, desc: &JStr) {
	dump_raw_method_node_string_predicate(cx, mth, desc, &TEST_MTH_FILTER);
}

/// Java `public static void dumpRaw(MethodNode mth, String desc)`
/// (OVERLOADS.tsv: `dump_raw_method_node_string`).
pub fn dump_raw_method_node_string(cx: &mut Ctx<'_>, mth: MethodId, desc: &JStr) {
	let out = graph_out_file(desc);
	DotGraphVisitor::dump_raw().save(cx, &out, mth);
}

/// Java `new File("test-graph-" + desc + "-tmp")`.
fn graph_out_file(desc: &JStr) -> File {
	let mut sb = JStrBuilder::new();
	sb.append_str("test-graph-").append(desc).append_str("-tmp");
	File::new(&sb.build())
}

/// Java `public static IDexTreeVisitor dumpRawVisitor(String desc)`
/// (OVERLOADS.tsv: `dump_raw_visitor_string`).
pub fn dump_raw_visitor_string(desc: JStr) -> Shared<dyn IDexTreeVisitor> {
	Shared::new(DumpRawVisitor { desc }).upcast(|a| a as _)
}

/// Java anonymous `new AbstractVisitor() { ... }` in `dumpRawVisitor(String desc)`.
struct DumpRawVisitor {
	desc: JStr,
}

crate::java_object!(DumpRawVisitor, "jadx.core.utils.DebugUtils$1");

impl IDexTreeVisitor for DumpRawVisitor {
	/// Inherited `AbstractVisitor.getName()`.
	fn get_name(&self) -> JStr {
		// JAVA: getClass().getSimpleName() of an anonymous class is "".
		JStr::from("")
	}

	/// Inherited `AbstractVisitor.init(RootNode)`.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		abstract_visitor::init(root)
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		abstract_visitor::visit_class_node(cx, cls)
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		dump_raw_method_node_string(cx, mth, &self.desc);
		Ok(())
	}
}

/// Java `public static IDexTreeVisitor dumpRawVisitor(String desc, Predicate<MethodNode> filter)`
/// (OVERLOADS.tsv: `dump_raw_visitor_string_predicate`).
pub fn dump_raw_visitor_string_predicate(
	desc: JStr,
	filter: Box<dyn Fn(&RootNode, MethodId) -> bool>,
) -> Shared<dyn IDexTreeVisitor> {
	Shared::new(DumpRawFilterVisitor { desc, filter }).upcast(|a| a as _)
}

/// Java anonymous `new AbstractVisitor() { ... }` in `dumpRawVisitor(String desc, Predicate<MethodNode> filter)`.
struct DumpRawFilterVisitor {
	desc: JStr,
	filter: Box<dyn Fn(&RootNode, MethodId) -> bool>,
}

crate::java_object!(DumpRawFilterVisitor, "jadx.core.utils.DebugUtils$2");

impl IDexTreeVisitor for DumpRawFilterVisitor {
	/// Inherited `AbstractVisitor.getName()`.
	fn get_name(&self) -> JStr {
		// JAVA: getClass().getSimpleName() of an anonymous class is "".
		JStr::from("")
	}

	/// Inherited `AbstractVisitor.init(RootNode)`.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		abstract_visitor::init(root)
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		abstract_visitor::visit_class_node(cx, cls)
	}

	/// Java `@Override public void visit(MethodNode mth)` (no `throws`; the trait wraps it).
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if (self.filter)(cx.root, mth) {
			dump_raw_method_node_string(cx, mth, &self.desc);
		}
		Ok(())
	}
}

/// Java `public static IDexTreeVisitor dumpRawTestVisitor(String desc)`.
pub fn dump_raw_test_visitor(desc: JStr) -> Shared<dyn IDexTreeVisitor> {
	dump_raw_visitor_string_predicate(desc, Box::new(TEST_MTH_FILTER))
}

/// Java `public static void dump(MethodNode mth, String desc)` (OVERLOADS.tsv: `dump_method_node_string`).
pub fn dump_method_node_string(cx: &mut Ctx<'_>, mth: MethodId, desc: &JStr) {
	let out = graph_out_file(desc);
	DotGraphVisitor::dump().save(cx, &out, mth);
	DotGraphVisitor::dump_raw().save(cx, &out, mth);
	DotGraphVisitor::dump_regions().save(cx, &out, mth);
}

/// Java `public static void printRegionsWithBlock(MethodNode mth, BlockNode block)`.
pub fn print_regions_with_block(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId) {
	// Set<IRegion> regions = new LinkedHashSet<>();
	let mut visitor = BlockRegionsTracedVisitor {
		region_stack: VecDeque::new(),
		block,
		regions: LinkedHashSet::default(),
	};
	depth_region_traversal::traverse_method_node_i_region_visitor(cx, mth, &mut visitor);
	// AbstractCollection.toString(): "[a, b]"
	let mut sb = JStrBuilder::new();
	sb.append_char('[' as u16);
	for (i, r) in visitor.regions.iter().enumerate() {
		if i != 0 {
			sb.append_str(", ");
		}
		sb.append(&Container::AbstractRegion(*r).java_to_string(cx));
	}
	sb.append_char(']' as u16);
	let regions_str = sb.build();
	tracing::debug!(" Found block: {} in regions: {}", BlockNode::to_jstring(cx, block), regions_str);
}

/// Java anonymous `new TracedRegionVisitor() { ... }` in `printRegionsWithBlock` (`DebugUtils$3`).
///
/// JAVA: the closed `TracedRegionVisitorKind` enum has no variant for this local anonymous
/// subclass (it captures `block` and the local `regions` set), so the inherited
/// `TracedRegionVisitor` base behavior (`regionStack` push on enter, pop on leave, `peek` in
/// `processBlock`) is reproduced here verbatim and the `processBlockTraced` override is inlined.
struct BlockRegionsTracedVisitor {
	/// Inherited `TracedRegionVisitor.regionStack` (head/top = front).
	region_stack: VecDeque<RegionId>,
	/// Captured `block`.
	block: BlockId,
	/// Captured local `regions`.
	regions: LinkedHashSet<RegionId>,
}

impl BlockRegionsTracedVisitor {
	/// Java `@Override public void processBlockTraced(MethodNode mth, IBlock container, IRegion currentRegion)`.
	fn process_block_traced(&mut self, container: BlockRef, current_region: RegionId) {
		if BlockRef::BlockNode(self.block) == container {
			self.regions.insert(current_region);
		}
	}
}

impl IRegionVisitor for BlockRegionsTracedVisitor {
	/// Inherited `TracedRegionVisitor.processBlock(MethodNode, IBlock)`.
	fn process_block(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId, container: BlockRef) {
		// Objects.requireNonNull(regionStack.peek())
		let cur_region = match self.region_stack.front() {
			Some(r) => *r,
			None => throw(JavaThrowable::without_message(&NULL_POINTER_EXCEPTION)),
		};
		self.process_block_traced(container, cur_region);
	}

	/// Inherited `TracedRegionVisitor.enterRegion(MethodNode, IRegion)`.
	fn enter_region(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId, region: RegionId) -> bool {
		self.region_stack.push_front(region);
		true
	}

	/// Inherited `TracedRegionVisitor.leaveRegion(MethodNode, IRegion)`: `regionStack.pop()`.
	fn leave_region(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId, _region: RegionId) {
		if self.region_stack.pop_front().is_none() {
			throw(JavaThrowable::without_message(&NO_SUCH_ELEMENT_EXCEPTION));
		}
	}
}

/// Java `public static IDexTreeVisitor printRegionsVisitor()`.
pub fn print_regions_visitor() -> Shared<dyn IDexTreeVisitor> {
	Shared::new(PrintRegionsVisitor).upcast(|a| a as _)
}

/// Java anonymous `new AbstractVisitor() { ... }` in `printRegionsVisitor()`.
struct PrintRegionsVisitor;

crate::java_object!(PrintRegionsVisitor, "jadx.core.utils.DebugUtils$4");

impl IDexTreeVisitor for PrintRegionsVisitor {
	/// Inherited `AbstractVisitor.getName()`.
	fn get_name(&self) -> JStr {
		// JAVA: getClass().getSimpleName() of an anonymous class is "".
		JStr::from("")
	}

	/// Inherited `AbstractVisitor.init(RootNode)`.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		abstract_visitor::init(root)
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		abstract_visitor::visit_class_node(cx, cls)
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		print_regions_method_node_boolean(cx, mth, true);
		Ok(())
	}
}

/// Java `public static void printRegions(MethodNode mth)` (OVERLOADS.tsv: `print_regions_method_node`).
pub fn print_regions_method_node(cx: &mut Ctx<'_>, mth: MethodId) {
	print_regions_method_node_boolean(cx, mth, false);
}

/// Java `public static void printRegions(MethodNode mth, boolean printInsns)`
/// (OVERLOADS.tsv: `print_regions_method_node_boolean`).
pub fn print_regions_method_node_boolean(cx: &mut Ctx<'_>, mth: MethodId, print_insns: bool) {
	let mth_region = match MethodNode::get_region(cx, mth) {
		None => return,
		Some(r) => r,
	};
	print_region_method_node_i_region_boolean(cx, mth, mth_region, print_insns);
}

/// Java `public static void printRegion(MethodNode mth, IRegion region, boolean printInsns)`
/// (OVERLOADS.tsv: `print_region_method_node_i_region_boolean`).
pub fn print_region_method_node_i_region_boolean(cx: &mut Ctx<'_>, mth: MethodId, region: RegionId, print_insns: bool) {
	#[allow(deprecated)]
	let cw: Shared<dyn ICodeWriter> = Shared::new(SimpleCodeWriter::new()).upcast(|a| a as _);
	let mth_str = MethodNode::to_jstring(cx.root, mth);
	cw.get().start_line_char('|' as u16).add_string(&mth_str);
	print_region_method_node_i_region_i_code_writer_string_boolean(cx, mth, region, &cw, &JStr::from("|  "), print_insns);
	let code_info = cw.get().finish();
	let code_str = code_info.get_ref().get_code_str();
	tracing::debug!("{}{}", '\n', code_str);
}

/// Java `private static void printRegion(MethodNode mth, IRegion region, ICodeWriter cw, String indent, boolean printInsns)`
/// (OVERLOADS.tsv: `print_region_method_node_i_region_i_code_writer_string_boolean`).
fn print_region_method_node_i_region_i_code_writer_string_boolean(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	region: RegionId,
	cw: &Shared<dyn ICodeWriter>,
	indent: &JStr,
	print_insns: bool,
) {
	let region_str = Container::AbstractRegion(region).java_to_string(cx);
	print_container_with_attributes(cx, cw, indent, &region_str, Container::AbstractRegion(region));
	let indent = indent.concat(&JStr::from("|  "));
	print_region_specific_info(cx, cw, &indent, mth, region, print_insns);
	let sub_blocks = i_region::get_sub_blocks(cx, region);
	for container in sub_blocks.iter() {
		let container = *container;
		if let Container::AbstractRegion(sub_region) = container {
			print_region_method_node_i_region_i_code_writer_string_boolean(cx, mth, sub_region, cw, &indent, print_insns);
		} else {
			let container_str = container.java_to_string(cx);
			print_container_with_attributes(cx, cw, &indent, &container_str, container);
			// container instanceof IBlock
			let block = match container {
				Container::BlockNode(b) => Some(BlockRef::BlockNode(b)),
				Container::InsnContainer(c) => Some(BlockRef::InsnContainer(c)),
				Container::AbstractRegion(_) => None,
			};
			if print_insns {
				if let Some(block) = block {
					print_insns_(cx, mth, cw, &indent, block);
				}
			}
		}
	}
}

/// Java `private static void printRegionSpecificInfo(ICodeWriter cw, String indent, MethodNode mth, IRegion region, boolean printInsns)`.
fn print_region_specific_info(
	cx: &mut Ctx<'_>,
	cw: &Shared<dyn ICodeWriter>,
	indent: &JStr,
	mth: MethodId,
	region: RegionId,
	print_insns: bool,
) {
	if matches!(cx.body().regions[region].kind, AbstractRegionKind::LoopRegion(..)) {
		let condition = ConditionRegion::get_condition(cx, region);
		if print_insns {
			if let Some(condition) = condition {
				let mg = method_gen::get_fallback_method_gen(cx.root, mth);
				let ig = InsnGen::new(&mg, true);
				let condition_gen = ConditionGen::new(&ig);
				cw.get().start_line_string(indent).add_string(&JStr::from("|> "));
				match java_try(|| ConditionGen::add_i_code_writer_if_condition(&condition_gen, cx, cw, condition)) {
					Ok(()) => {}
					Err(e) if e.is_instance_of(&EXCEPTION) => {
						let cond_str = IfCondition::to_jstring(cx, condition);
						cw.get().start_line_string(indent).add_string(&JStr::from(">!! ")).add_string(&cond_str);
					}
					Err(e) => throw(e),
				}
			}
		}
	}
}

/// Java `private static void printInsns(MethodNode mth, ICodeWriter cw, String indent, IBlock block)`.
/// (Trailing `_` avoids clashing with the `print_insns` parameter name used by callers.)
fn print_insns_(cx: &mut Ctx<'_>, mth: MethodId, cw: &Shared<dyn ICodeWriter>, indent: &JStr, block: BlockRef) {
	// JAVA: for-each over block.getInstructions(); codegen does not modify the block's list.
	let insns: Vec<_> = BlockRef::get_instructions(cx, block).to_vec();
	for insn in insns {
		let r = java_try(|| {
			let mg = method_gen::get_fallback_method_gen(cx.root, mth);
			let ig = InsnGen::new(&mg, true);
			#[allow(deprecated)]
			let code: Shared<dyn ICodeWriter> = Shared::new(SimpleCodeWriter::new()).upcast(|a| a as _);
			ig.make_insn_insn_node_i_code_writer(cx, insn, &code)?;
			let code_str = code.get_ref().get_code_str();

			let insn_strings: Vec<JStr> = split_line_breaks(&code_str)
				.into_iter()
				.filter(|s| string_utils::not_blank(Some(s)))
				.map(|s| JStr::from("|> ").concat(&s))
				.collect();
			let mut it = insn_strings.into_iter().peekable();
			loop {
				let insn_str = match it.next() {
					Some(s) => s,
					None => throw(JavaThrowable::without_message(&NO_SUCH_ELEMENT_EXCEPTION)),
				};
				if it.peek().is_some() {
					cw.get().start_line_string(indent).add_string(&insn_str);
				} else {
					let cx_ref: &Ctx<'_> = cx;
					print_with_attributes(cx_ref, cw, indent, &insn_str, &cx_ref.body().insns[insn]);
					break;
				}
			}
			Ok(())
		});
		match r {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&CODEGEN_EXCEPTION) => {
				let insn_str = crate::core::dex::nodes::insn_node::InsnNode::to_jstring(cx, insn);
				cw.get().start_line_string(indent).add_string(&JStr::from(">!! ")).add_string(&insn_str);
			}
			Err(e) => throw(e),
		}
	}
}

/// Java `printWithAttributes(cw, indent, str, container)` where `container` is an `IContainer`
/// (an `IAttributeNode`): dispatches to the container's attribute node.
fn print_container_with_attributes(
	cx: &Ctx<'_>,
	cw: &Shared<dyn ICodeWriter>,
	indent: &JStr,
	code_str: &JStr,
	container: Container,
) {
	match container {
		Container::BlockNode(b) => print_with_attributes(cx, cw, indent, code_str, &cx.body().blocks[b]),
		Container::InsnContainer(c) => print_with_attributes(cx, cw, indent, code_str, &cx.body().rare().insn_containers[c]),
		Container::AbstractRegion(r) => print_with_attributes(cx, cw, indent, code_str, &cx.body().regions[r]),
	}
}

/// Java `str.split("\\R")` (limit 0). `JStr::split` only supports literal regexes, so the `\R`
/// linebreak matcher is spelled out: `\u000D\u000A|[\u000A\u000B\u000C\u000D\u0085\u2028\u2029]`
/// (CRLF tried first). No match -> `[str]`; otherwise the pieces between matches with trailing
/// empty strings removed. `\R` never matches zero-width, so no leading-empty special case applies.
fn split_line_breaks(str: &JStr) -> Vec<JStr> {
	let units = str.as_utf16();
	let len = units.len();
	let mut result: Vec<JStr> = Vec::new();
	let mut index = 0usize;
	let mut i = 0usize;
	let mut matched = false;
	while i < len {
		let c = units[i];
		let match_len = if c == 0x000D && i + 1 < len && units[i + 1] == 0x000A {
			2
		} else if matches!(c, 0x000A | 0x000B | 0x000C | 0x000D | 0x0085 | 0x2028 | 0x2029) {
			1
		} else {
			0
		};
		if match_len > 0 {
			matched = true;
			result.push(JStr::from_utf16(&units[index..i]));
			i += match_len;
			index = i;
		} else {
			i += 1;
		}
	}
	if !matched {
		return vec![str.clone()];
	}
	result.push(JStr::from_utf16(&units[index..len]));
	while result.last().is_some_and(|s| s.is_empty()) {
		result.pop();
	}
	result
}

/// Java `private static void printWithAttributes(ICodeWriter cw, String indent, String codeStr, IAttributeNode attrNode)`.
fn print_with_attributes<N: IAttributeNode>(
	cx: &Ctx<'_>,
	cw: &Shared<dyn ICodeWriter>,
	indent: &JStr,
	code_str: &JStr,
	attr_node: &N,
) {
	let str = if attr_node.is_attr_storage_empty() {
		code_str.clone()
	} else {
		let mut sb = JStrBuilder::new();
		sb.append(code_str).append_char(' ' as u16).append(&attr_node.get_attributes_string(cx));
		sb.build()
	};
	let attr_strings: Vec<JStr> =
		split_line_breaks(&str).into_iter().filter(|s| string_utils::not_blank(Some(s))).collect();
	let mut it = attr_strings.into_iter();
	let first = match it.next() {
		None => return,
		Some(s) => s,
	};
	cw.get().start_line_string(indent).add_string(&first);
	for s in it {
		cw.get().start_line_string(indent).add_string(&JStr::from("|+  ")).add_string(&s);
	}
}

/// Java `public static void printMap(Map<?, ?> map, String desc)`.
/// Takes the map's entries in its iteration order (`map.entrySet()`).
pub fn print_map<'m, K: JavaToString + 'm, V: JavaToString + 'm>(
	cx: &Ctx<'_>,
	map: impl IntoIterator<Item = (&'m K, &'m V)>,
	desc: &JStr,
) {
	let entries: Vec<(&K, &V)> = map.into_iter().collect();
	tracing::debug!("Map {} (size = {}):", desc, entries.len() as i32);
	for (key, value) in entries {
		tracing::debug!("  {}: {}", key.java_to_string(cx), value.java_to_string(cx));
	}
}

/// Java `public static void printStackTrace(String label)`.
pub fn print_stack_trace(label: &JStr) {
	tracing::debug!(
		"StackTrace: {}\n{}",
		label,
		utils::get_full_stack_trace(&JavaThrowable::without_message(&EXCEPTION))
	);
}

/// Java `public static void printMethodOverrideTop(RootNode root)`.
/// Takes `cx` (not just `root`): `Utils.last(o.getOverrideList())` is an `IMethodDetails` whose
/// `toString()` renders through `JavaToString` with `cx`.
pub fn print_method_override_top(cx: &Ctx<'_>) {
	tracing::debug!("Methods override top 10:");
	let root: &RootNode = cx.root;
	let mut distinct_size = distinct_by_key(|o: &AttrRef<MethodOverrideAttr>| o.get().get_related_mth_nodes().get_ref().len() as i32);
	let mut distinct_nodes = distinct_by_key(|o: &AttrRef<MethodOverrideAttr>| o.get().get_related_mth_nodes().get_ref().clone());
	let mut list: Vec<AttrRef<MethodOverrideAttr>> = root
		.get_classes()
		.iter()
		.flat_map(|c| ClassNode::get_methods(root, *c).iter().copied())
		.filter(|m| root.arenas.methods[*m].contains_i_jadx_attr_type(&a_type::METHOD_OVERRIDE))
		.map(|m| {
			root.arenas.methods[m]
				.get::<MethodOverrideAttr>(&a_type::METHOD_OVERRIDE)
				.expect("NPE: METHOD_OVERRIDE attribute")
		})
		.filter(|o| !o.get().get_override_list().is_empty())
		.filter(|o| distinct_size(o))
		.filter(|o| distinct_nodes(o))
		.collect();
	// Comparator.comparingInt(o -> -o.getRelatedMthNodes().size()), stable sort
	list.sort_by_key(|o| (o.get().get_related_mth_nodes().get_ref().len() as i32).wrapping_neg());
	for o in list.into_iter().take(10) {
		let size = o.get().get_related_mth_nodes().get_ref().len() as i32;
		let last_str = {
			let guard = o.get();
			match utils::last_list(guard.get_override_list()) {
				Some(d) => method_details_to_jstring(cx, d),
				None => JStr::from("null"),
			}
		};
		tracing::debug!("  {} : {}", size, last_str);
	}
}

/// Java `toString()` on an `IMethodDetails` (`"" + obj` in the log call): dispatch to the
/// implementor's `toString()`. `MethodDetails` has no `JavaToString` impl in `i_method_details.rs`.
fn method_details_to_jstring(cx: &Ctx<'_>, d: &MethodDetails) -> JStr {
	match d {
		MethodDetails::Mth(id) => MethodNode::to_jstring(&*cx.root, *id),
		MethodDetails::Clsp(id) => ClspMethod::to_jstring(cx, *id),
		MethodDetails::Simple(attr) => attr.get().to_jstring(&*cx.root),
		MethodDetails::Mutable(attr) => attr.get().to_jstring(),
	}
}

/// Java `private static <T> Predicate<T> distinctByKey(Function<? super T, ?> keyExtractor)`.
/// `ConcurrentHashMap.newKeySet()` is used only for `add` (membership by `equals`), so a list of
/// seen keys compared with `PartialEq` gives the same results.
fn distinct_by_key<T, K: PartialEq>(key_extractor: impl Fn(&T) -> K) -> impl FnMut(&T) -> bool {
	let mut seen: Vec<K> = Vec::new();
	move |t| {
		let key = key_extractor(t);
		if seen.contains(&key) {
			false
		} else {
			seen.push(key);
			true
		}
	}
}

/// Java `private static Map<String, Long> execTimes;` (null until `initExecTimes()`).
/// JAVA: static mutable state reached from static methods without a RootNode; kept process-wide.
/// The NPE for an uninitialized map is raised with the guard released, so the mutex is never
/// poisoned (Java: a later `initExecTimes()` works normally); `lock()` also tolerates poisoning.
static EXEC_TIMES: Mutex<Option<ConcurrentHashMap<JStr, i64>>> = Mutex::new(None);

/// Java `public static void initExecTimes()`.
pub fn init_exec_times() {
	*EXEC_TIMES.lock().unwrap_or_else(PoisonError::into_inner) = Some(ConcurrentHashMap::new());
}

/// Java `public static void mergeExecTimeFromStart(String tag, long startTimeMillis)`.
pub fn merge_exec_time_from_start(tag: JStr, start_time_millis: i64) {
	let now: i64 = System::current_time_millis();
	merge_exec_time(tag, now.wrapping_sub(start_time_millis));
}

/// Java `public static void mergeExecTime(String tag, long execTimeMillis)`.
pub fn merge_exec_time(tag: JStr, exec_time_millis: i64) {
	let mut guard = EXEC_TIMES.lock().unwrap_or_else(PoisonError::into_inner);
	if guard.is_none() {
		drop(guard);
		panic!("NPE: DebugUtils.java:267: execTimes not initialized");
	}
	let exec_times = guard.as_mut().expect("NPE: execTimes");
	// execTimes.merge(tag, execTimeMillis, Long::sum)
	match exec_times.get_mut(&tag) {
		Some(old) => *old = old.wrapping_add(exec_time_millis),
		None => {
			exec_times.insert(tag, exec_time_millis);
		}
	}
}

/// Java `public static void printExecTimes()`.
pub fn print_exec_times() {
	println!("Exec times:");
	let guard = EXEC_TIMES.lock().unwrap_or_else(PoisonError::into_inner);
	if guard.is_none() {
		drop(guard);
		panic!("NPE: DebugUtils.java:272: execTimes not initialized");
	}
	let exec_times = guard.as_ref().expect("NPE: execTimes");
	// JAVA-NONDET: ConcurrentHashMap iteration order (debug-only stdout).
	for (tag, time) in exec_times.iter() {
		println!(" {}: {}ms", tag, time);
	}
}

/// Java `public static void printExecTimesWithTotal(long totalMillis)`.
pub fn print_exec_times_with_total(total_millis: i64) {
	println!("Exec times: total {}ms", total_millis);
	let guard = EXEC_TIMES.lock().unwrap_or_else(PoisonError::into_inner);
	if guard.is_none() {
		drop(guard);
		panic!("NPE: DebugUtils.java:277: execTimes not initialized");
	}
	let exec_times = guard.as_ref().expect("NPE: execTimes");
	// JAVA-NONDET: ConcurrentHashMap iteration order (debug-only stdout).
	for (tag, time) in exec_times.iter() {
		// String.format(" (%.2f%%)", time * 100. / (double) totalMillis)
		// JAVA: Formatter rounds HALF_UP on the decimal form; Rust rounds the exact binary value.
		let pct = (*time as f64) * 100.0 / (total_millis as f64);
		// Java's %.2f prints infinities as "Infinity" / "-Infinity" (NaN is "NaN" in both).
		let pct_str = if pct == f64::INFINITY {
			String::from("Infinity")
		} else if pct == f64::NEG_INFINITY {
			String::from("-Infinity")
		} else {
			format!("{:.2}", pct)
		};
		println!(" {}: {}ms{}", tag, time, format!(" ({}%)", pct_str));
	}
}
