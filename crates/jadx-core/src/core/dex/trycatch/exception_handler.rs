// Ported from jadx-core/src/main/java/jadx/core/dex/trycatch/ExceptionHandler.java

//! Java `public class ExceptionHandler`.
//!
//! Body-scope arena object (TYPES.tsv: scope `body`, Rust type `HandlerId`, equality `java`).
//! Instance methods are associated functions taking `cx` and the handler's ID; the object lives in
//! `cx.body().rare().handlers`. `equals`/`hashCode` read IR, so they are `java_equals(cx, ..)` /
//! `hash_code(cx, ..)`.
//!
//! `build` / `addCatchType` / `addCatchTypes` take Java's explicit `mth` and resolve the handler
//! through `cx.body_of(mth)`; every other member resolves it through `cx.body()` (the current
//! method). Callers must pass `mth == cx.mth` whenever `cx.mth` is set, so both paths name the same
//! arena slot.

use crate::core::consts::CLASS_THROWABLE;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::trycatch::try_catch_block_attr::TryCatchBlockAttr;
use crate::core::utils::insn_utils;
use crate::core::utils::utils;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::{ArgId, BlockId, ClassInfoId, HandlerId, MethodId, RegionId, TryBlockId};
use crate::java::hash;
use crate::java::{JStr, JStrBuilder};

// Java `private static final Logger LOG = LoggerFactory.getLogger(ExceptionHandler.class);`
// -> `tracing::warn!` at the call site.

/// Java `public class ExceptionHandler`. Field types per OWNERSHIP.tsv.
pub struct ExceptionHandler {
	/// Java `private final List<ClassInfo> catchTypes = new ArrayList<>(1);`
	catch_types: Vec<ClassInfoId>,
	/// Java `private final int handlerOffset;`
	handler_offset: i32,

	/// Java `private BlockNode handlerBlock;` (null until set)
	handler_block: Option<BlockId>,
	/// Java `private final List<BlockNode> blocks = new ArrayList<>();`
	blocks: Vec<BlockId>,
	/// Java `private IRegion handlerRegion;` (null until set)
	handler_region: Option<RegionId>,
	/// Java `private InsnArg arg;` (null until set)
	arg: Option<ArgId>,

	/// Java `private TryCatchBlockAttr tryBlock;` (null until set)
	try_block: Option<TryBlockId>,
	/// Java `private boolean isFinally;`
	is_finally: bool,

	/// Java `private boolean removed = false;`
	removed: bool,
}

/// Java `public static ExceptionHandler build(MethodNode mth, int addr, @Nullable ClassInfo type)`.
///
/// The handler is allocated in `mth`'s body (allocation is storage only; registration in try
/// blocks / catch attributes stays with the callers, as in Java).
pub fn build(cx: &mut Ctx<'_>, mth: MethodId, addr: i32, type_: Option<ClassInfoId>) -> HandlerId {
	let eh: HandlerId = cx.body_of_mut(mth).rare_mut().handlers.alloc(ExceptionHandler::new(addr));
	ExceptionHandler::add_catch_type(cx, eh, mth, type_);
	eh
}

impl ExceptionHandler {
	/// Java `private ExceptionHandler(int addr)` (field initializers first).
	fn new(addr: i32) -> ExceptionHandler {
		ExceptionHandler {
			catch_types: Vec::with_capacity(1),
			handler_offset: addr,
			handler_block: None,
			blocks: Vec::new(),
			handler_region: None,
			arg: None,
			try_block: None,
			is_finally: false,
			removed: false,
		}
	}

	/// Java `public boolean addCatchType(MethodNode mth, @Nullable ClassInfo type)`.
	///
	/// Add exception type to catch block
	///
	/// `type_` - null for 'all' or 'Throwable' handler
	///
	/// The handler lives in `mth`'s body, so it is read through `cx.body_of(mth)`.
	pub fn add_catch_type(cx: &mut Ctx<'_>, this: HandlerId, mth: MethodId, type_: Option<ClassInfoId>) -> bool {
		if let Some(type_) = type_ {
			// `catchTypes.contains(type)` -> `type.equals(e)` for each element
			let contains = cx.body_of(mth).rare().handlers[this]
				.catch_types
				.iter()
				.any(|&e| ClassInfo::java_equals(&*cx.root, type_, Some(e)));
			if contains {
				return false;
			}
			cx.body_of_mut(mth).rare_mut().handlers[this].catch_types.push(type_);
			return true;
		}
		if !cx.body_of(mth).rare().handlers[this].catch_types.is_empty() {
			let catch_type_str = Self::catch_type_str_in(cx, mth, this);
			let mut msg = JStrBuilder::new();
			msg.append_str("Throwable added to exception handler: '");
			msg.append(&catch_type_str);
			msg.append_str("', keep only Throwable");
			cx.root.arenas.methods[mth].notification_attr_node.add_debug_comment(msg.build());
			cx.body_of_mut(mth).rare_mut().handlers[this].catch_types.clear();
			return true;
		}
		false
	}

	/// Java `public void addCatchTypes(MethodNode mth, Collection<ClassInfo> types)`.
	pub fn add_catch_types(cx: &mut Ctx<'_>, this: HandlerId, mth: MethodId, types: &[ClassInfoId]) {
		for &type_ in types {
			Self::add_catch_type(cx, this, mth, Some(type_));
		}
	}

	/// Java `public List<ClassInfo> getCatchTypes()` (live list).
	pub fn get_catch_types<'a>(cx: &'a Ctx<'_>, this: HandlerId) -> &'a [ClassInfoId] {
		&cx.body().rare().handlers[this].catch_types
	}

	/// Java `public List<ClassInfo> getCatchTypes()` (live list, mutable view; e.g.
	/// `BlockExceptionHandler.sortHandlers` calls `handler.getCatchTypes().sort(...)`).
	pub fn get_catch_types_mut<'a>(cx: &'a mut Ctx<'_>, this: HandlerId) -> &'a mut Vec<ClassInfoId> {
		&mut cx.body_mut().rare_mut().handlers[this].catch_types
	}

	/// Java `public ArgType getArgType()`.
	pub fn get_arg_type(cx: &Ctx<'_>, this: HandlerId) -> ArgType {
		Self::arg_type_of(cx, Self::get_catch_types(cx, this))
	}

	/// Body of `getArgType()` over a `catchTypes` list (also used for a `ForeignHandler` snapshot).
	pub(crate) fn arg_type_of(cx: &Ctx<'_>, types: &[ClassInfoId]) -> ArgType {
		if Self::is_catch_all_of(cx, types) {
			return arg_type::THROWABLE.clone();
		}
		if types.len() == 1 {
			ClassInfo::get_type(&*cx.root, *types.iter().next().expect("NoSuchElementException")).clone()
		} else {
			arg_type::THROWABLE.clone()
		}
	}

	/// Java `public boolean isCatchAll()`.
	pub fn is_catch_all(cx: &Ctx<'_>, this: HandlerId) -> bool {
		Self::is_catch_all_of(cx, &cx.body().rare().handlers[this].catch_types)
	}

	/// Body of `isCatchAll()` over a `catchTypes` list.
	fn is_catch_all_of(cx: &Ctx<'_>, catch_types: &[ClassInfoId]) -> bool {
		if catch_types.is_empty() {
			return true;
		}
		let throwable = JStr::from(CLASS_THROWABLE);
		for &class_info in catch_types.iter() {
			if ClassInfo::get_full_name(&*cx.root, class_info) == throwable {
				return true;
			}
		}
		false
	}

	/// Java `public int getHandlerOffset()`.
	pub fn get_handler_offset(cx: &Ctx<'_>, this: HandlerId) -> i32 {
		cx.body().rare().handlers[this].handler_offset
	}

	/// Java `public BlockNode getHandlerBlock()` (null until set).
	pub fn get_handler_block(cx: &Ctx<'_>, this: HandlerId) -> Option<BlockId> {
		cx.body().rare().handlers[this].handler_block
	}

	/// Java `public void setHandlerBlock(BlockNode handlerBlock)`.
	pub fn set_handler_block(cx: &mut Ctx<'_>, this: HandlerId, handler_block: BlockId) {
		cx.body_mut().rare_mut().handlers[this].handler_block = Some(handler_block);
	}

	/// Java `public List<BlockNode> getBlocks()` (live list).
	pub fn get_blocks<'a>(cx: &'a Ctx<'_>, this: HandlerId) -> &'a [BlockId] {
		&cx.body().rare().handlers[this].blocks
	}

	/// Java `public void addBlock(BlockNode node)`.
	pub fn add_block(cx: &mut Ctx<'_>, this: HandlerId, node: BlockId) {
		cx.body_mut().rare_mut().handlers[this].blocks.push(node);
	}

	/// Java `public IRegion getHandlerRegion()` (null until set).
	pub fn get_handler_region(cx: &Ctx<'_>, this: HandlerId) -> Option<RegionId> {
		cx.body().rare().handlers[this].handler_region
	}

	/// Java `public void setHandlerRegion(IRegion handlerRegion)`.
	pub fn set_handler_region(cx: &mut Ctx<'_>, this: HandlerId, handler_region: RegionId) {
		cx.body_mut().rare_mut().handlers[this].handler_region = Some(handler_region);
	}

	/// Java `public InsnArg getArg()` (null until set).
	pub fn get_arg(cx: &Ctx<'_>, this: HandlerId) -> Option<ArgId> {
		cx.body().rare().handlers[this].arg
	}

	/// Java `public void setArg(InsnArg arg)`.
	pub fn set_arg(cx: &mut Ctx<'_>, this: HandlerId, arg: ArgId) {
		cx.body_mut().rare_mut().handlers[this].arg = Some(arg);
	}

	/// Java `public void setTryBlock(TryCatchBlockAttr tryBlock)`.
	pub fn set_try_block(cx: &mut Ctx<'_>, this: HandlerId, try_block: TryBlockId) {
		cx.body_mut().rare_mut().handlers[this].try_block = Some(try_block);
	}

	/// Java `public TryCatchBlockAttr getTryBlock()` (null until set).
	pub fn get_try_block(cx: &Ctx<'_>, this: HandlerId) -> Option<TryBlockId> {
		cx.body().rare().handlers[this].try_block
	}

	/// Java `public boolean isFinally()`.
	pub fn is_finally(cx: &Ctx<'_>, this: HandlerId) -> bool {
		cx.body().rare().handlers[this].is_finally
	}

	/// Java `public void setFinally(boolean isFinally)`.
	pub fn set_finally(cx: &mut Ctx<'_>, this: HandlerId, is_finally: bool) {
		cx.body_mut().rare_mut().handlers[this].is_finally = is_finally;
	}

	/// Java `public boolean isRemoved()`.
	pub fn is_removed(cx: &Ctx<'_>, this: HandlerId) -> bool {
		cx.body().rare().handlers[this].removed
	}

	/// Java `@Nullable public BlockNode getBottomSplitter()`.
	pub fn get_bottom_splitter(cx: &Ctx<'_>, this: HandlerId) -> Option<BlockId> {
		let handler_try_block: TryBlockId = Self::get_try_block(cx, this).expect("NPE: getTryBlock()");
		// TODO: Implement support for finding bottom splitter of catch with inner tries
		if TryCatchBlockAttr::get_inner_try_blocks(cx, handler_try_block).len() > 1 {
			tracing::warn!("No support yet for finding bottom block of try body with multipe inner trys");
			return None;
		}
		let search_for_try_body: Option<TryBlockId>;
		if TryCatchBlockAttr::get_inner_try_blocks(cx, handler_try_block).is_empty() {
			search_for_try_body = Some(handler_try_block);
		} else {
			search_for_try_body =
				utils::get_one_list(Some(TryCatchBlockAttr::get_inner_try_blocks(cx, handler_try_block))).copied();
		}

		let mut splitter: Option<BlockId> = None;
		let handler_block: BlockId = Self::get_handler_block(cx, this).expect("NPE: getHandlerBlock()");
		for &handler_predecessor in BlockNode::get_predecessors(cx, handler_block) {
			if !cx.body().blocks[handler_predecessor].attr_node.contains_a_flag(AFlag::EXC_BOTTOM_SPLITTER) {
				continue;
			}

			for &splitter_predecessor in BlockNode::get_predecessors(cx, handler_predecessor) {
				let try_body: Option<TryBlockId> = cx.body().blocks[splitter_predecessor]
					.attr_node
					.get::<TryBlockId>(&a_type::TRY_BLOCK)
					.map(|a| *a.get_ref());
				// Java `tryBody == searchForTryBody` (identity, null == null)
				if try_body == search_for_try_body {
					splitter = Some(handler_predecessor);
					break;
				}
			}

			if splitter.is_some() {
				break;
			}
		}
		splitter
	}

	/// Java `public void markForRemove()`.
	pub fn mark_for_remove(cx: &mut Ctx<'_>, this: HandlerId) {
		cx.body_mut().rare_mut().handlers[this].removed = true;
		// `this.blocks.forEach(b -> b.add(AFlag.REMOVE))`: adding a flag doesn't touch the list.
		let blocks: Vec<BlockId> = cx.body().rare().handlers[this].blocks.clone();
		for b in blocks {
			cx.body_mut().blocks[b].attr_node.add_a_flag(AFlag::REMOVE);
		}
	}

	/// Java `@Override public boolean equals(Object o)`.
	///
	/// Callers only pass `ExceptionHandler`s (never null), so `o` is a `HandlerId` and the
	/// `getClass()` check always passes.
	pub fn java_equals(cx: &Ctx<'_>, this: HandlerId, o: HandlerId) -> bool {
		if this == o {
			return true;
		}
		// JAVA: `o == null || getClass() != o.getClass()` unreachable — o is always an ExceptionHandler
		let a = &cx.body().rare().handlers[this];
		let that = &cx.body().rare().handlers[o];
		a.handler_offset == that.handler_offset
			&& Self::catch_types_equals(cx, &a.catch_types, &that.catch_types)
			&& Self::objects_equals_try_block(cx, a.try_block, that.try_block)
	}

	/// `List.equals` over `List<ClassInfo>`: same size, pairwise `ClassInfo.equals`.
	fn catch_types_equals(cx: &Ctx<'_>, a: &[ClassInfoId], b: &[ClassInfoId]) -> bool {
		a.len() == b.len() && a.iter().zip(b.iter()).all(|(&x, &y)| ClassInfo::java_equals(&*cx.root, x, Some(y)))
	}

	/// `Objects.equals(tryBlock, that.tryBlock)`: `a == b || (a != null && a.equals(b))`.
	fn objects_equals_try_block(cx: &Ctx<'_>, a: Option<TryBlockId>, b: Option<TryBlockId>) -> bool {
		if a == b {
			return true;
		}
		match (a, b) {
			(Some(a), Some(b)) => TryCatchBlockAttr::java_equals(cx, a, b),
			// `a.equals(null)` -> false (TryCatchBlockAttr.equals null check)
			_ => false,
		}
	}

	/// Java `@Override public int hashCode()`: `Objects.hash(catchTypes, handlerOffset /* , tryBlock */)`.
	pub fn hash_code(cx: &Ctx<'_>, this: HandlerId) -> i32 {
		let h = &cx.body().rare().handlers[this];
		let catch_types_hash: i32 = h
			.catch_types
			.iter()
			.fold(1i32, |acc, &c| acc.wrapping_mul(31).wrapping_add(ClassInfo::java_hash(&*cx.root, c)));
		// Integer.hashCode(handlerOffset) == handlerOffset
		hash::objects_hash(&[catch_types_hash, h.handler_offset])
	}

	/// Java `public String catchTypeStr()`.
	pub fn catch_type_str(cx: &Ctx<'_>, this: HandlerId) -> JStr {
		let catch_types = &cx.body().rare().handlers[this].catch_types;
		Self::catch_types_to_str(cx, catch_types)
	}

	/// `catchTypeStr()` for a handler in `mth`'s body (used by `addCatchType(mth, ..)`).
	fn catch_type_str_in(cx: &Ctx<'_>, mth: MethodId, this: HandlerId) -> JStr {
		let catch_types = &cx.body_of(mth).rare().handlers[this].catch_types;
		Self::catch_types_to_str(cx, catch_types)
	}

	/// Body of `catchTypeStr()`:
	/// `catchTypes.isEmpty() ? "all" : Utils.listToString(catchTypes, " | ", ClassInfo::getShortName)`.
	pub(crate) fn catch_types_to_str(cx: &Ctx<'_>, catch_types: &[ClassInfoId]) -> JStr {
		if catch_types.is_empty() {
			JStr::from("all")
		} else {
			utils::list_to_string_iterable_string_function(catch_types, &JStr::from(" | "), |c: &ClassInfoId| {
				ClassInfo::get_short_name(&*cx.root, *c)
			})
		}
	}

	/// Java `@Override public String toString()`:
	/// `catchTypeStr() + " -> " + InsnUtils.formatOffset(handlerOffset)`.
	pub fn to_jstring(cx: &Ctx<'_>, this: HandlerId) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&Self::catch_type_str(cx, this));
		sb.append_str(" -> ");
		sb.append(&insn_utils::format_offset(cx.body().rare().handlers[this].handler_offset));
		sb.build()
	}
}

/// Java `ExceptionHandler.toString()` reads the body -> Cx tier (PORTING.md resolved question 11).
impl JavaToString for HandlerId {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		ExceptionHandler::to_jstring(cx, *self)
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for ExceptionHandler {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.handler_block.trace(m);
		self.blocks.trace(m);
		self.handler_region.trace(m);
		self.arg.trace(m);
		self.try_block.trace(m);
	}
}
