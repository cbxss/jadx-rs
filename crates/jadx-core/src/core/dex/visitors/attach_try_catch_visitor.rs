// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/AttachTryCatchVisitor.java

use jadx_input_api::api::plugins::input::data::i_try::ITry;

use crate::api::plugins::utils::utils;
use crate::core::consts;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::class_info;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::trycatch::catch_attr::{self, CatchAttr};
use crate::core::dex::trycatch::exc_handler_attr::ExcHandlerAttr;
use crate::core::dex::trycatch::exception_handler::{self, ExceptionHandler};
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::dex::visitors::process_instructions_visitor::get_next_insn_offset;
use crate::ir::context::Ctx;
use crate::ir::{AttrRef, ClassId, ClassInfoId, HandlerId, InsnId, MethodId, Shared};
use crate::java::lang::{aget, aset};
use crate::java::{JList, JResult, JStr};

/// Java annotation on the class:
/// `@JadxVisitor(name = "Attach Try/Catch Visitor", desc = "Attach try/catch info to instructions",
/// runBefore = { ProcessInstructionsVisitor.class })`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runBefore = { ProcessInstructionsVisitor.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.ProcessInstructionsVisitor"),
	];
	JadxVisitor::new(JStr::from("Attach Try/Catch Visitor"), JStr::from("Attach try/catch info to instructions"))
		.with_run_before(RUN_BEFORE)
}

/// Java `public class AttachTryCatchVisitor extends AbstractVisitor` (stateless).
/// `private static final Logger LOG` → `tracing`.
pub struct AttachTryCatchVisitor;

crate::java_object!(AttachTryCatchVisitor, "jadx.core.dex.visitors.AttachTryCatchVisitor");

impl AttachTryCatchVisitor {
	pub fn new() -> AttachTryCatchVisitor {
		AttachTryCatchVisitor
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for AttachTryCatchVisitor {
	fn default() -> Self {
		Self::new()
	}
}

impl IDexTreeVisitor for AttachTryCatchVisitor {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("AttachTryCatchVisitor")
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		Ok(true)
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if MethodNode::is_no_code(&*cx.root, mth) {
			return Ok(());
		}
		// Java: initTryCatches(mth, mth.getInstructions(), mth.getCodeReader().getTries());
		// The instruction array is `mth`'s own array (see `insns`); `getCodeReader()` null → NPE.
		let tries: Vec<Shared<dyn ITry>> = MethodNode::get_code_reader(&mut *cx.root, mth)
			.expect("NPE: mth.getCodeReader() is null")
			.get_tries();
		init_try_catches(cx, mth, &tries);
		Ok(())
	}
}

/// Java `InsnNode[] insnByOffset` = `mth.getInstructions()` (`MethodBody.instructions`). The array
/// is mutated (`insertNOP`) while other calls touch the body, so it is re-read from its owner at
/// every use instead of being held across calls. Java NPEs on a null array at first use.
fn insns<'a>(cx: &'a Ctx<'_>, mth: MethodId) -> &'a [Option<InsnId>] {
	MethodNode::get_instructions(cx, mth).expect("NPE: insnByOffset is null")
}

/// Java `private static void initTryCatches(MethodNode mth, InsnNode[] insnByOffset, List<ITry> tries)`;
/// the array is `mth`'s instruction array (see `insns`).
fn init_try_catches(cx: &mut Ctx<'_>, mth: MethodId, tries: &[Shared<dyn ITry>]) {
	if tries.is_empty() {
		return;
	}
	if consts::DEBUG_EXC_HANDLERS {
		tracing::debug!("Raw try blocks in {}", MethodNode::to_jstring(&*cx.root, mth));
		for try_data in tries {
			tracing::debug!(" - {}", try_data.get().to_jstring());
		}
	}
	for try_data in tries {
		let handlers: JList<HandlerId> = convert_to_handlers(cx, mth, try_data);
		if handlers.is_empty() {
			continue;
		}
		let catch_attr: AttrRef<CatchAttr> = Shared::new(catch_attr::build(cx, handlers.into_items()));
		mark_try_bounds(cx, mth, try_data, catch_attr);
	}
}

/// Java `private static void markTryBounds(InsnNode[] insnByOffset, ITry aTry, CatchAttr catchAttr)`.
/// The same `catchAttr` object is attached to every insn in range (shared handle, Java aliasing).
fn mark_try_bounds(cx: &mut Ctx<'_>, mth: MethodId, a_try: &Shared<dyn ITry>, catch_attr: AttrRef<CatchAttr>) {
	let mut offset: i32 = a_try.get().get_start_offset();
	let end: i32 = a_try.get().get_end_offset();

	let mut try_block_started = false;
	let mut insn: Option<InsnId> = None;
	while offset <= end {
		// JAVA: `insnByOffset[offset]` (AttachTryCatchVisitor.java:69), an `InsnNode[]` read
		let insn_at_offset: Option<InsnId> = *aget(insns(cx, mth), offset);
		if let Some(insn_at_offset) = insn_at_offset {
			insn = Some(insn_at_offset);
			attach_catch_attr(cx, mth, &catch_attr, insn_at_offset);
			if !try_block_started {
				cx.body_of_mut(mth).insns[insn_at_offset].add_a_flag(AFlag::TRY_ENTER);
				try_block_started = true;
			}
		}
		offset = get_next_insn_offset(cx, insns(cx, mth), offset);
		if offset == -1 {
			break;
		}
	}
	if try_block_started {
		let insn = insn.expect("NPE: insn is null");
		cx.body_of_mut(mth).insns[insn].add_a_flag(AFlag::TRY_LEAVE);
	} else {
		// no instructions found in range -> add nop at start offset
		let start_offset = a_try.get().get_start_offset();
		let nop: InsnId = insert_nop(cx, mth, start_offset);
		let nop_node = &mut cx.body_of_mut(mth).insns[nop];
		nop_node.add_a_flag(AFlag::TRY_ENTER);
		nop_node.add_a_flag(AFlag::TRY_LEAVE);
		nop_node.add_attr_i_jadx_attribute(catch_attr.upcast(|a| a as _));
	}
}

/// Java `private static void attachCatchAttr(CatchAttr catchAttr, InsnNode insn)`.
fn attach_catch_attr(cx: &mut Ctx<'_>, mth: MethodId, catch_attr: &AttrRef<CatchAttr>, insn: InsnId) {
	let exist_attr: Option<AttrRef<CatchAttr>> = cx.body_of(mth).insns[insn].get::<CatchAttr>(&a_type::EXC_CATCH);
	if let Some(exist_attr) = exist_attr {
		// merge handlers
		// Java: Utils.concat(existAttr.getHandlers(), catchAttr.getHandlers()); when one side is
		// empty Java returns the other list itself, which CatchAttr.build then sorts in place; it is
		// already sorted by build, so a copy is equivalent.
		let exist_handlers: JList<HandlerId> = JList::from(exist_attr.get().get_handlers().to_vec());
		let new_handlers: JList<HandlerId> = JList::from(catch_attr.get().get_handlers().to_vec());
		let handlers: JList<HandlerId> = utils::concat(&exist_handlers, &new_handlers);
		let merged: AttrRef<CatchAttr> = Shared::new(catch_attr::build(cx, handlers.into_items()));
		cx.body_of_mut(mth).insns[insn].add_attr_i_jadx_attribute(merged.upcast(|a| a as _));
	} else {
		cx.body_of_mut(mth).insns[insn].add_attr_i_jadx_attribute(catch_attr.clone().upcast(|a| a as _));
	}
}

/// Java `private static List<ExceptionHandler> convertToHandlers(MethodNode mth, ICatch catchBlock,
/// InsnNode[] insnByOffset)`; called with `tryData.getCatch()`, read here from the try handle.
fn convert_to_handlers(cx: &mut Ctx<'_>, mth: MethodId, try_data: &Shared<dyn ITry>) -> JList<HandlerId> {
	let catch_block = try_data.get().get_catch();
	// Java reads the int[] / String[] once; they are never modified, so copy them out of the guard.
	let handler_offset_arr: Vec<i32> = catch_block.get().get_handlers().to_vec();
	// Elements may be null (Java String[] entry); the NPE fires per handler, below.
	let handler_types: Vec<Option<JStr>> = catch_block.get().get_types().to_vec();

	let handlers_count = handler_offset_arr.len();
	let mut list: JList<HandlerId> = JList::with_capacity(handlers_count);
	for i in 0..handlers_count {
		// JAVA: `handlerOffsetArr[i]` / `handlerTypes[i]` (:112-113): `int[]` / `String[]` reads; `i` is
		// below the handlers' length, the types array may be shorter
		let handler_offset = *aget(&handler_offset_arr, i as i32);
		let handler_type: &JStr = aget(&handler_types, i as i32).as_ref().expect("NPE: Utils.cleanObjectName(null)");
		let type_: ClassInfoId = class_info::from_name(&mut *cx.root, handler_type);
		let handler = create_handler(cx, mth, handler_offset, Some(type_));
		utils::add_to_list_collection_t(&mut list, handler);
	}
	let all_handler_offset = catch_block.get().get_catch_all_handler();
	if all_handler_offset >= 0 {
		let handler = create_handler(cx, mth, all_handler_offset, None);
		utils::add_to_list_collection_t(&mut list, handler);
	}
	list
}

/// Java `@Nullable private static ExceptionHandler createHandler(MethodNode mth, InsnNode[] insnByOffset,
/// int handlerOffset, @Nullable ClassInfo type)`.
fn create_handler(cx: &mut Ctx<'_>, mth: MethodId, handler_offset: i32, type_: Option<ClassInfoId>) -> Option<HandlerId> {
	// JAVA: `insnByOffset[handlerOffset]` (:125), an `InsnNode[]` read
	let mut insn: Option<InsnId> = *aget(insns(cx, mth), handler_offset);
	if let Some(existing) = insn {
		let exc_handler_attr: Option<AttrRef<ExcHandlerAttr>> =
			cx.body_of(mth).insns[existing].get::<ExcHandlerAttr>(&a_type::EXC_HANDLER);
		if let Some(exc_handler_attr) = exc_handler_attr {
			let handler: HandlerId = exc_handler_attr.get().get_handler();
			if ExceptionHandler::add_catch_type(cx, handler, mth, type_) {
				// exist handler updated (assume from same try block) - don't add again
				return None;
			}
			// same handler (can be used in different try blocks)
			return Some(handler);
		}
	} else {
		insn = Some(insert_nop(cx, mth, handler_offset));
	}
	let handler: HandlerId = exception_handler::build(cx, mth, handler_offset, type_);
	MethodNode::add_exception_handler(cx, mth, handler);
	let insn = insn.expect("NPE: insn is null");
	let attr: AttrRef<ExcHandlerAttr> = Shared::new(ExcHandlerAttr::new(handler));
	cx.body_of_mut(mth).insns[insn].add_attr_i_jadx_attribute(attr.upcast(|a| a as _));
	Some(handler)
}

/// Java `private static InsnNode insertNOP(InsnNode[] insnByOffset, int offset)`.
/// `new InsnNode(..)` allocates in the current body (`cx.mth`, which is `mth` during this pass).
fn insert_nop(cx: &mut Ctx<'_>, mth: MethodId, offset: i32) -> InsnId {
	let nop: InsnId = InsnNode::new_insn_type_int(cx, InsnType::NOP, 0);
	InsnNode::set_offset(cx, nop, offset);
	cx.body_of_mut(mth).insns[nop].add_a_flag(AFlag::SYNTHETIC);
	// JAVA: `insnByOffset[offset] = nop` (:150), an `InsnNode[]` store
	aset(MethodNode::get_instructions_mut(cx, mth).expect("NPE: insnByOffset is null"), offset, Some(nop));
	nop
}
