// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/MethodNode.java

//! Java `public class MethodNode extends NotificationAttrNode implements IMethodDetails, ILoadable,
//! ICodeNode, Comparable<MethodNode>`.
//!
//! TYPES.tsv: scope `root`, Rust type `MethodId` (arena node in `root.arenas.methods`).
//!
//! Field split (OWNERSHIP.tsv `owner_scope`):
//! - root-scope fields (`mthInfo`, `parentClass`, `accFlags`, `codeReader`, `insnsCount`, `noCode`,
//!   `regsCount`, `argsStartReg`, `loaded`, `retType`, `argTypes`, `typeParameters`, `useIn`,
//!   `unresolvedUsed`, `methodsUsed`, `callsSelf`, `javaNode`) live in this struct;
//! - `body(MethodBody)` fields (`thisArg`, `argsList`, `instructions`, `blocks`, `blocksMaxCId`,
//!   `enterBlock`, `exitBlock`, `sVars`, `exceptionHandlers`, `loops`, `region`) live in the
//!   method's `MethodBody` (`ir/context.rs`), which exists between `load()` and `unload()`
//!   (`cx.unit`'s body slot for `this` holds `None` while unloaded).
//!
//! Java's unloaded state of the body fields is read from an absent body: `thisArg`, `argsList`,
//! `instructions`, `blocks`, `enterBlock`, `exitBlock`, `region` are null, `sVars`,
//! `exceptionHandlers`, `loops` are `Collections.emptyList()`, `blocksMaxCId` is 0.
//!
//! Field names assumed in `MethodBody` (completed in phase 4; `blocks` and `loops` are already
//! taken by the body arenas, so the two Java lists get distinct names):
//! `this_arg: OptId<ArgId>`, `args_list: Option<JList<ArgId>>` (Java null until `initArguments`
//! assigns it, also inside a loaded body when `initArguments` throws),
//! `instructions: Option<Box<[Option<InsnId>]>>`, `basic_blocks: Option<JList<BlockId>>`,
//! `blocks_max_c_id: i32`, `enter_block: OptId<BlockId>`, `exit_block: OptId<BlockId>`,
//! `s_vars: JList<SsaVarId>`, `region: OptId<RegionId>`, and `exceptionHandlers` / `loops` in the
//! rare arenas (`exception_handlers()` / `loops_list()` and their `_mut` / `set_` twins,
//! PORTING.md 26 B5), built by `MethodBody::new(epoch)` with the Java `unload()` values.
//!
//! Calling convention: members reading only root data take `root` + `this: MethodId`; members
//! touching the body take `cx` + `this`. Delegated body-scope calls into other files read
//! `cx.body()` (the current method), so mutating paths reborrow with `cx.for_mth(this)`; read-only
//! members (`&Ctx`) read `cx.body_of(this)` directly.
//!
//! Java setters that also run on an unloaded node (`updateArgTypes` from the pre-decompile
//! `OverrideMethodVisitor`) write into a fresh `MethodBody` holding Java's unloaded values
//! (`body_mut_or_create`); the next `load()` replaces it, as Java's `initArguments` overwrites.

use std::any::Any;
use std::borrow::Cow;
use std::cmp::Ordering;

use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;
use jadx_input_api::api::plugins::input::data::attributes::types::exceptions_attr::ExceptionsAttr;
use jadx_input_api::api::plugins::input::data::i_code_reader::ICodeReader;
use jadx_input_api::api::plugins::input::data::i_debug_info::IDebugInfo;
use jadx_input_api::api::plugins::input::data::i_method_data::IMethodData;

use crate::api::comments_level::CommentsLevel;
use crate::api::data::comment_style::CommentStyle;
use crate::api::data::i_rename_node::IRenameNode;
use crate::api::i_code_info::ICodeInfo;
use crate::api::java_method::JavaMethod;
use crate::api::metadata::annotations::node_declare_ref::NodeDeclareRef;
use crate::api::metadata::annotations::var_node::VarNodeRef;
use crate::api::metadata::i_code_annotation::{AnnType, ICodeAnnotation};
use crate::api::metadata::impl_::code_metadata_storage::CodeMetadataStorage;
use crate::api::metadata::i_code_metadata::ICodeMetadata;
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::api::utils::code_utils;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::attr_node::forward_attribute_node;
use crate::core::dex::attributes::attribute_storage;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use crate::core::dex::attributes::nodes::loop_info::LoopInfo;
use crate::core::dex::attributes::nodes::method_override_attr::MethodOverrideAttr;
use crate::core::dex::attributes::nodes::method_throws_attr::MethodThrowsAttr;
use crate::core::dex::attributes::nodes::notification_attr_node::NotificationAttrNode;
use crate::core::dex::info::access_info::{AFType, AccessInfo};
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::{self, MethodInfo};
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::insn_arg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::insn_decoder::InsnDecoder;
use crate::core::dex::nodes::block_node::{self, BlockNode};
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::i_code_node::ICodeNode;
use crate::core::dex::nodes::i_dex_node::IDexNode;
use crate::core::dex::nodes::i_loadable::ILoadable;
use crate::core::dex::nodes::i_method_details::{self, MethodDetails};
use crate::core::dex::nodes::i_usage_info_node::IUsageInfoNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::nodes::utils::type_utils::TypeUtils;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::visitors::init_code_variables;
use crate::core::utils::exceptions::decode_exception::{self, DECODE_EXCEPTION};
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::utils;
use crate::ir::context::{Attr, Ctx, JavaToStringNoCx, MethodBody, OptId};
use crate::ir::{ArgId, AttrRef, BlockId, ClassId, Epoch, HandlerId, InsnId, LoopId, MethodId, MethodInfoId, RegionId, Shared, SsaVarId};
use crate::java::exceptions::{java_try, throw, EXCEPTION};
use crate::java::thin_vec::ThinVec;
use crate::java::util::HashSet;
use crate::java::fmt;
use crate::java::{JList, JResult, JStr, JStrBuilder, JavaHash, JavaThrowable};

// Java `private static final Logger LOG`: tracing backend, no per-class state.

/// Java `private static final InsnNode[] EMPTY_INSN_ARRAY = new InsnNode[0];` (each use is a fresh
/// empty array; Java never writes into it).
fn empty_insn_array() -> Box<[Option<InsnId>]> {
	Box::new([])
}

/// Element of Java `Set<MethodNode> methodsUsed` (a `HashSet` keyed by `MethodNode.equals` /
/// `hashCode`, PORTING.md "XKey"). Java's `equals`: same node, else `mthInfo.equals(other.mthInfo)`
/// = same `MethodInfo`, else `shortId` and `declClass` (`ClassInfo.type`) equal; `hashCode` is
/// `mthInfo.hashCode()`. All of these are final, so the key never changes while held.
///
/// PORTING.md 25 L4: the key holds no copy of `shortId` / `declClass.type`. Every `MethodInfo`
/// is allocated through `InfoStorage.uniqueMethods` (`method_info::from_ref` / `from_details`,
/// the only `alloc`), keyed by exactly that pair (`MethodInfoKey`), and the storage is never
/// cleared. So two different `MethodInfoId`s never have an equal pair, and "same `MethodInfo`,
/// else equal pair" is "same `MethodInfoId`". 12 B instead of 40 B.
#[derive(Clone)]
pub struct MethodNodeKey {
	pub id: MethodId,
	mth_info: MethodInfoId,
	hash: i32,
}

const _: () = assert!(std::mem::size_of::<MethodNodeKey>() == 12);

/// Not a Java type (PORTING.md §32 D4): Java's `Set<MethodNode> methodsUsed` stored as the
/// sequence of operations that built it. A Java `HashMap`'s table size, bucket chains and tree
/// bins (so its iteration order) are a deterministic function of the constructor capacity and the
/// sequence of `add` / `removeIf` calls, so replaying the log into a fresh
/// `java::util::HashSet` gives the set Java holds, entry for entry and in the same order. The
/// keys are rebuilt on replay with `MethodNodeKey::of`, which reads only the method's final
/// `mthInfo` and that info's immutable hash. The CLI never reads the set (`JavaMethod.getUsed`
/// is API only); it is written once per method by `UsageInfo.apply`.
///
/// Layout: empty (no allocation) is Java's initial `new HashSet<>()` with nothing added.
/// Otherwise element 0 is the constructor (`0` = `new HashSet<>()`, else the
/// `HashMap(initialCapacity)` argument), followed by `add`s (a method id) and `removeIf` batches
/// (each removed id with `REMOVED` set; consecutive batches are split by `BATCH_END`).
pub struct MethodsUsedLog(ThinVec<u32>);

const _: () = assert!(std::mem::size_of::<MethodsUsedLog>() == 8);

impl MethodsUsedLog {
	const REMOVED: u32 = 1 << 31;
	const BATCH_END: u32 = u32::MAX;

	pub const fn new() -> Self {
		MethodsUsedLog(ThinVec::new())
	}

	/// `new HashSet<>(initialCapacity)` followed by `add` of each item, exact size.
	fn with_capacity_adds(cap: usize, items: &[MethodId]) -> Self {
		assert!(cap > 0 && cap < Self::REMOVED as usize);
		let mut v = ThinVec::with_capacity(1 + items.len());
		v.push(cap as u32);
		for m in items {
			v.push(Self::id(*m));
		}
		MethodsUsedLog(v)
	}

	fn id(m: MethodId) -> u32 {
		assert!(m.0 < Self::REMOVED, "MethodsUsedLog: method id {} too large", m.0);
		m.0
	}

	fn add(&mut self, m: MethodId) {
		if self.0.is_empty() {
			self.0.push(0);
		}
		self.0.push(Self::id(m));
	}

	/// One `removeIf` that removed `removed` (non-empty).
	fn retain_batch(&mut self, removed: &[MethodId]) {
		if self.0.is_empty() {
			self.0.push(0);
		}
		if self.0.last().is_some_and(|&last| last != Self::BATCH_END && last & Self::REMOVED != 0) {
			self.0.push(Self::BATCH_END);
		}
		for m in removed {
			self.0.push(Self::id(*m) | Self::REMOVED);
		}
	}

	/// The Java set this log describes.
	fn replay(&self, root: &RootNode) -> HashSet<MethodNodeKey> {
		let ops: &[u32] = &self.0;
		let Some((&ctor, mut rest)) = ops.split_first() else {
			return HashSet::new();
		};
		let mut set: HashSet<MethodNodeKey> = if ctor == 0 { HashSet::new() } else { HashSet::with_capacity(ctor as usize) };
		while let Some((&op, tail)) = rest.split_first() {
			if op == Self::BATCH_END {
				rest = tail;
			} else if op & Self::REMOVED == 0 {
				set.add(MethodNodeKey::of(root, MethodId(op)));
				rest = tail;
			} else {
				let n = rest.iter().take_while(|&&o| o != Self::BATCH_END && o & Self::REMOVED != 0).count();
				let batch: Vec<MethodId> = rest[..n].iter().map(|&o| MethodId(o & !Self::REMOVED)).collect();
				set.retain(|k| !batch.contains(&k.id));
				rest = &rest[n..];
			}
		}
		set
	}

	/// The raw log (tests).
	#[cfg(test)]
	pub(crate) fn ops(&self) -> &[u32] {
		&self.0
	}
}

impl MethodNodeKey {
	pub fn of(root: &RootNode, id: MethodId) -> MethodNodeKey {
		let mth_info = root.arenas.methods[id].mth_info;
		MethodNodeKey { id, mth_info, hash: MethodInfo::java_hash(root, mth_info) }
	}
}

impl PartialEq for MethodNodeKey {
	fn eq(&self, other: &MethodNodeKey) -> bool {
		if self.id == other.id {
			return true;
		}
		// `mthInfo.equals(other.mthInfo)`: identity or equal (shortId, declClass type), which is
		// MethodInfoId equality (type docs).
		self.mth_info == other.mth_info
	}
}

impl Eq for MethodNodeKey {}

impl JavaHash for MethodNodeKey {
	fn java_hash(&self) -> i32 {
		self.hash
	}
}

/// Java `public class MethodNode extends NotificationAttrNode ...`.
pub struct MethodNode {
	/// Java `extends NotificationAttrNode` (embedded base).
	pub notification_attr_node: NotificationAttrNode,

	/// Java `private final MethodInfo mthInfo;`
	pub(crate) mth_info: MethodInfoId,
	/// Java `private final ClassNode parentClass;`
	pub(crate) parent_class: ClassId,
	/// Java `private AccessInfo accFlags;`
	pub(crate) acc_flags: AccessInfo,

	/// Java `private final ICodeReader codeReader;` (null for methods without code).
	pub(crate) code_reader: Option<Box<dyn ICodeReader>>,
	/// Java `private final int insnsCount;`
	pub(crate) insns_count: i32,

	/// Java `private boolean noCode;`
	pub(crate) no_code: bool,
	/// Java `private int regsCount;`
	pub(crate) regs_count: i32,
	/// Java `private int argsStartReg;`
	pub(crate) args_start_reg: i32,

	/// Java `private boolean loaded;`
	pub(crate) loaded: bool,

	// additional info available after load, keep on unload
	/// Java `private ArgType retType;`
	pub(crate) ret_type: ArgType,
	/// Java `private List<ArgType> argTypes;`. The constructor shares `mthInfo`'s list object
	/// (`this.argTypes = mthInfo.getArgumentsTypes()`) until `updateTypes` / `updateArgTypes`
	/// replace it: `None` is that shared list, read from the `MethodInfo` (PORTING.md 25 L4).
	pub(crate) arg_types: Option<Box<[ArgType]>>,
	/// Java `private List<ArgType> typeParameters;` (only read as a slice; empty for almost
	/// every method, so 8 B inline, PORTING.md 25 L4).
	pub(crate) type_parameters: ThinVec<ArgType>,

	// decompilation data, reset on unload: in `MethodBody` (module docs).

	/// Methods that use this method.
	/// Java `private List<MethodNode> useIn = Collections.emptyList();` (OWNERSHIP.tsv `Vec<MethodId>`;
	/// held as `JList` like FieldNode/ClassNode, since `IUsageInfoNode::get_use_in_mut` hands it out).
	pub(crate) use_in: JList<MethodId>,
	/// Unresolved methods that use this method.
	/// Java `private List<MethodInfo> unresolvedUsed = Collections.emptyList();` (only read as a
	/// slice; 8 B inline, PORTING.md 25 L4).
	pub(crate) unresolved_used: ThinVec<MethodInfoId>,
	/// Methods that this method uses.
	/// Java `private Set<MethodNode> methodsUsed = new HashSet<>();`, held as the log of the
	/// operations that built it (PORTING.md §32 D4: 4 B per element instead of a Java-order hash
	/// table of at least 16 buckets per method; see `MethodsUsedLog`).
	pub(crate) methods_used: MethodsUsedLog,
	/// True if this method contains a self call.
	/// Java `private boolean callsSelf = false;`
	pub(crate) calls_self: bool,

	/// Java `private JavaMethod javaNode;` (null until `setJavaNode`; boxed, only API users set
	/// it, PORTING.md 25 L4).
	pub(crate) java_node: Option<Box<JavaMethod>>,

	/// Not a Java field: the `MethodBody` epoch (PORTING.md "MethodBody ... has an epoch bumped on
	/// unload/reload"). The body is dropped on unload, so the counter is kept on the node; `load`
	/// builds the new body with it.
	pub(crate) body_epoch: Epoch,
}

const _: () = assert!(std::mem::size_of::<MethodNode>() == 160);

/// Java `public static MethodNode build(ClassNode classNode, IMethodData methodData)`.
/// The new node is allocated in `root.arenas.methods` (Java `new`).
pub fn build(root: &mut RootNode, class_node: ClassId, method_data: &dyn IMethodData) -> MethodId {
	let method_node = MethodNode::new(root, class_node, method_data);
	let method_node = root.arenas.methods.alloc(method_node);
	// JAVA: methodNode.addAttrs(methodData.getAttributes()) — input-API attrs re-viewed as core `Attr`.
	let attrs: Vec<AttrRef<dyn Attr>> =
		method_data.get_attributes().iter().cloned().map(attribute_storage::from_input_attr).collect();
	root.arenas.methods[method_node].add_attrs(&attrs);
	method_node
}

/// The body of `this` if loaded (Java: the non-reset decompilation fields), `None` while unloaded.
fn body_opt<'a>(cx: &'a Ctx<'_>, this: MethodId) -> Option<&'a MethodBody> {
	cx.unit.body(cx.root, this)
}

/// The body of `this` for a write; an unloaded node gets a fresh body (Java's unloaded field values)
/// so the write lands where Java's would, on the unloaded node.
fn body_mut_or_create<'a>(cx: &'a mut Ctx<'_>, this: MethodId) -> &'a mut MethodBody {
	if body_opt(cx, this).is_none() {
		let epoch = cx.root.arenas.methods[this].body_epoch;
		cx.unit.put_body(&mut cx.root.arenas.method_body_slot, this, Some(Box::new(MethodBody::new(epoch))));
	}
	cx.body_of_mut(this)
}

impl MethodNode {
	/// Java `private MethodNode(ClassNode classNode, IMethodData mthData)`.
	fn new(root: &mut RootNode, class_node: ClassId, mth_data: &dyn IMethodData) -> MethodNode {
		// Java: MethodInfo.fromRef(classNode.root(), mthData.getMethodRef())
		let method_ref = mth_data.get_method_ref();
		let mth_info = {
			let mut method_ref_guard = method_ref.get();
			method_info::from_ref(root, &mut *method_ref_guard)
		};
		let parent_class = class_node;
		let acc_flags = AccessInfo::new(mth_data.get_access_flags(), AFType::METHOD);
		let code_reader_opt = mth_data.get_code_reader();
		let no_code: bool;
		let code_reader: Option<Box<dyn ICodeReader>>;
		let insns_count: i32;
		match code_reader_opt {
			None => {
				no_code = true;
				code_reader = None;
				insns_count = 0;
			}
			Some(cr) => {
				no_code = false;
				code_reader = Some(cr.get().copy());
				insns_count = cr.get().get_units_count();
			}
		}

		let ret_type = MethodInfo::get_return_type(root, mth_info);
		// JAVA: this.argTypes = mthInfo.getArgumentsTypes(); — the shared list (`None`, field docs).
		let arg_types: Option<Box<[ArgType]>> = None;
		// JAVA: this.typeParameters = Collections.emptyList();
		let type_parameters: ThinVec<ArgType> = ThinVec::new();
		let mut node = MethodNode {
			notification_attr_node: NotificationAttrNode::new(),
			mth_info,
			parent_class,
			acc_flags,
			code_reader,
			insns_count,
			no_code,
			regs_count: 0,
			args_start_reg: 0,
			loaded: false,
			ret_type,
			arg_types,
			type_parameters,
			use_in: JList::empty_list(),
			unresolved_used: ThinVec::new(),
			methods_used: MethodsUsedLog::new(),
			calls_self: false,
			java_node: None,
			body_epoch: Epoch::default(),
		};
		// JAVA: unload(); — a new method has no MethodBody yet (no Unit.bodies entry), so the
		// body-field resets are its initial state; the root part runs here.
		node.loaded = false;
		node.notification_attr_node.line_attr_node.attr_node.unload_attributes();
		node
	}

	/// Java `@Override public void unload()`.
	pub fn unload(cx: &mut Ctx<'_>, this: MethodId) {
		cx.root.arenas.methods[this].loaded = false;
		// don't unload retType, argTypes, typeParameters
		// JAVA: thisArg = null; argsList = null; sVars = emptyList(); instructions = null;
		// blocks = null; blocksMaxCId = 0; enterBlock = null; exitBlock = null; region = null;
		// exceptionHandlers = emptyList(); loops = emptyList(); — the MethodBody is dropped (kept
		// only if pinned: objects of it are still referenced from outside, see `BodyPins`).
		cx.unit.replace_body(&mut cx.root.arenas.method_body_slot, this, None);
		// Not Java (PORTING.md 23 M3): the unit's CodeVars go with its last body.
		cx.unit.reset_code_vars_if_no_body();
		let m = &mut cx.root.arenas.methods[this];
		m.body_epoch = Epoch(m.body_epoch.0.wrapping_add(1));
		m.notification_attr_node.line_attr_node.attr_node.unload_attributes();
	}

	/// Java `public void updateTypes(List<ArgType> argTypes, ArgType retType)`.
	pub fn update_types(root: &mut RootNode, this: MethodId, arg_types: JList<ArgType>, ret_type: ArgType) {
		let m = &mut root.arenas.methods[this];
		m.arg_types = Some(arg_types.into_items().into_boxed_slice());
		m.ret_type = ret_type;
	}

	/// Java `public void updateTypeParameters(List<ArgType> typeParameters)`.
	pub fn update_type_parameters(root: &mut RootNode, this: MethodId, type_parameters: JList<ArgType>) {
		root.arenas.methods[this].type_parameters = ThinVec::from(type_parameters.into_items());
	}

	/// Java `@Override public void load() throws DecodeException`.
	pub fn load(cx: &mut Ctx<'_>, this: MethodId) -> JResult<()> {
		if cx.root.arenas.methods[this].loaded {
			// method already loaded
			return Ok(());
		}
		let r = java_try(|| {
			let cx: &mut Ctx<'_> = &mut cx.for_mth(this);
			cx.root.arenas.methods[this].loaded = true;
			// The decompilation fields (Java: reset by the last unload) live in a fresh MethodBody.
			// A body written while unloaded (`body_mut_or_create`) is replaced: IDs into it go stale.
			if body_opt(cx, this).is_some() {
				let m = &mut cx.root.arenas.methods[this];
				m.body_epoch = Epoch(m.body_epoch.0.wrapping_add(1));
			}
			let epoch = cx.root.arenas.methods[this].body_epoch;
			cx.unit.replace_body(&mut cx.root.arenas.method_body_slot, this, Some(Box::new(MethodBody::new(epoch))));
			if cx.root.arenas.methods[this].no_code {
				cx.root.arenas.methods[this].regs_count = 0;
				// TODO: registers not needed without code
				let arg_types: Vec<ArgType> = MethodNode::get_arg_types(&*cx.root, this).to_vec();
				MethodNode::init_arguments(cx, this, &arg_types);
				return Ok(());
			}

			{
				let m = &mut cx.root.arenas.methods[this];
				let regs_count = m.code_reader.as_mut().expect("NPE: codeReader").get_registers_count();
				m.regs_count = regs_count;
				let args_start_reg = m.code_reader.as_mut().expect("NPE: codeReader").get_args_start_reg();
				m.args_start_reg = args_start_reg;
			}
			let arg_types: Vec<ArgType> = MethodNode::get_arg_types(&*cx.root, this).to_vec();
			MethodNode::init_arguments(cx, this, &arg_types);

			if cx.root.arenas.methods[this].contains_i_jadx_attr_type(&a_type::JADX_ERROR) {
				// don't load instructions for method with errors
				cx.body_of_mut(this).instructions = Some(empty_insn_array());
			} else {
				let decoder = InsnDecoder::new(this);
				// The stored reader is moved out for the call (the decoder writes through `cx`) and
				// put back before any exception propagates.
				let mut code_reader: Box<dyn ICodeReader> =
					cx.root.arenas.methods[this].code_reader.take().expect("NPE: codeReader");
				let r = java_try(|| Ok(decoder.process(cx, &mut *code_reader)));
				cx.root.arenas.methods[this].code_reader = Some(code_reader);
				let instructions = match r {
					Ok(instructions) => instructions,
					Err(e) => return e.rethrow(),
				};
				cx.body_of_mut(this).instructions = Some(instructions);
			}
			Ok(())
		});
		match r {
			Ok(()) => Ok(()),
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				if !cx.root.arenas.methods[this].no_code {
					MethodNode::unload(cx, this);
					cx.root.arenas.methods[this].no_code = true;
					// load without code
					MethodNode::load(cx, this)?;
					cx.root.arenas.methods[this].no_code = false;
				}
				let mut msg = JStrBuilder::new();
				msg.append_str("Load method exception: ");
				msg.append_str(e.class.simple_name());
				msg.append_str(": ");
				match e.get_message() {
					Some(m) => msg.append(m),
					None => msg.append_str("null"),
				};
				Err(decode_exception::new_method_node_string_throwable(&*cx.root, this, msg.build(), Some(e)))
			}
			Err(e) => e.rethrow(),
		}
	}

	/// Java `public void reload()`.
	pub fn reload(cx: &mut Ctx<'_>, this: MethodId) {
		MethodNode::unload(cx, this);
		match MethodNode::load(cx, this) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&DECODE_EXCEPTION) => {
				let mut msg = JStrBuilder::new();
				msg.append_str("Failed to reload method ");
				msg.append_str("jadx.core.dex.nodes.MethodNode");
				msg.append_char('.' as u16);
				msg.append(&MethodNode::get_name(&*cx.root, this));
				throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
			}
			// load() declares only DecodeException.
			Err(e) => throw(e),
		}
	}

	/// Java `private void initArguments(List<ArgType> args)`. Also runs on an unloaded node
	/// (`updateArgTypes` from the pre-decompile stage): the fields are written into a fresh body.
	fn init_arguments(cx: &mut Ctx<'_>, this: MethodId, args: &[ArgType]) {
		let cx: &mut Ctx<'_> = &mut cx.for_mth(this);
		body_mut_or_create(cx, this);
		let mut pos = MethodNode::get_args_start_pos(&*cx.root, this, args);
		// JAVA: TypeUtils typeUtils = root().getTypeUtils(); (fetched at each use below)
		if cx.root.arenas.methods[this].acc_flags.is_static() {
			cx.body_of_mut(this).this_arg = OptId::NONE;
		} else {
			let parent_class = cx.root.arenas.methods[this].parent_class;
			let parent_type = ClassNode::get_type(&*cx.root, parent_class);
			let type_utils: TypeUtils = *cx.root.get_type_utils(); // Copy value: frees the root borrow
			let this_cls_type = type_utils.expand_type_variables_method_node_arg_type(cx.root, this, parent_type);
			let arg = insn_arg::reg_int_arg_type(cx, pos, Some(this_cls_type));
			pos = pos.wrapping_add(1);
			cx.body_of_mut(this).args[arg].add_a_flag(AFlag::THIS);
			cx.body_of_mut(this).args[arg].add_a_flag(AFlag::IMMUTABLE_TYPE);
			cx.body_of_mut(this).this_arg = OptId::some(arg);
		}
		if args.is_empty() {
			cx.body_of_mut(this).args_list = Some(JList::empty_list());
			return;
		}
		cx.body_of_mut(this).args_list = Some(JList::with_capacity(args.len()));
		for arg_type in args {
			let type_utils: TypeUtils = *cx.root.get_type_utils(); // Copy value: frees the root borrow
			let expanded_type = type_utils.expand_type_variables_method_node_arg_type(cx.root, this, arg_type.clone());
			let reg_arg = insn_arg::reg_int_arg_type(cx, pos, Some(expanded_type));
			cx.body_of_mut(this).args[reg_arg].add_a_flag(AFlag::METHOD_ARGUMENT);
			cx.body_of_mut(this).args[reg_arg].add_a_flag(AFlag::IMMUTABLE_TYPE);
			cx.body_of_mut(this).args_list.as_mut().expect("NPE: argsList").add(reg_arg);
			pos = pos.wrapping_add(arg_type.get_reg_count());
		}
	}

	/// Java `private int getArgsStartPos(List<ArgType> args)`.
	fn get_args_start_pos(root: &RootNode, this: MethodId, args: &[ArgType]) -> i32 {
		let m = &root.arenas.methods[this];
		if m.no_code {
			return 0;
		}
		if m.args_start_reg != -1 {
			return m.args_start_reg;
		}
		let mut pos = m.regs_count;
		for arg in args {
			pos = pos.wrapping_sub(arg.get_reg_count());
		}
		if !m.acc_flags.is_static() {
			pos = pos.wrapping_sub(1);
		}
		pos
	}

	/// Java `@Override @NotNull public List<ArgType> getArgTypes()`.
	pub fn get_arg_types(root: &RootNode, this: MethodId) -> &[ArgType] {
		// JAVA: `argTypes == null` -> throw new JadxRuntimeException("Method generic types not
		// initialized: " + this) unreachable — OWNERSHIP.tsv MethodNode.argTypes non-null (set in
		// constructor; null check is defensive).
		let m = &root.arenas.methods[this];
		match &m.arg_types {
			Some(arg_types) => arg_types,
			None => MethodInfo::get_arguments_types(root, m.mth_info),
		}
	}

	/// Java `public void updateArgTypes(List<ArgType> newArgTypes, String comment)`.
	pub fn update_arg_types(cx: &mut Ctx<'_>, this: MethodId, new_arg_types: JList<ArgType>, comment: &JStr) {
		let mut sb = JStrBuilder::new();
		sb.append(comment);
		sb.append_str(", original types: ");
		sb.append(&fmt::collection_to_string(MethodNode::get_arg_types(&*cx.root, this), |t: &ArgType| {
			t.java_to_string_no_cx()
		}));
		cx.root.arenas.methods[this].notification_attr_node.add_debug_comment(sb.build());
		let new_arg_types: Vec<ArgType> = new_arg_types.into_items();
		// JAVA: Collections.unmodifiableList(newArgTypes) — only read as a slice.
		cx.root.arenas.methods[this].arg_types = Some(new_arg_types.clone().into_boxed_slice());
		MethodNode::init_arguments(cx, this, &new_arg_types);
	}

	/// Java `public boolean containsGenericArgs()`.
	pub fn contains_generic_args(root: &RootNode, this: MethodId) -> bool {
		let mth_info = root.arenas.methods[this].mth_info;
		// Objects.equals(List, List) -> List.equals (element-wise ArgType.equals)
		MethodInfo::get_arguments_types(root, mth_info) != MethodNode::get_arg_types(root, this)
	}

	/// Java `@Override @NotNull public ArgType getReturnType()`.
	pub fn get_return_type(root: &RootNode, this: MethodId) -> ArgType {
		root.arenas.methods[this].ret_type.clone()
	}

	/// Java `public void updateReturnType(ArgType type)`.
	pub fn update_return_type(root: &mut RootNode, this: MethodId, type_: ArgType) {
		root.arenas.methods[this].ret_type = type_;
	}

	/// Java `public boolean isVoidReturn()`.
	pub fn is_void_return(root: &RootNode, this: MethodId) -> bool {
		let mth_info = root.arenas.methods[this].mth_info;
		MethodInfo::get_return_type(root, mth_info) == *arg_type::VOID
	}

	/// Java `public List<VarNode> collectArgNodes()`.
	pub fn collect_arg_nodes(cx: &mut Ctx<'_>, this: MethodId) -> JList<VarNodeRef> {
		let top_parent_class = MethodNode::get_top_parent_class(&*cx.root, this);
		let code_info: Shared<dyn ICodeInfo> = ClassNode::get_code(cx, top_parent_class);
		let root: &RootNode = &*cx.root;
		let mth_def_pos = root.arenas.methods[this].get_def_position();
		let code_info = code_info.get();
		let line_end_pos = code_utils::get_line_end_for_pos(&code_info.get_code_str(), mth_def_pos);
		let args_count = MethodInfo::get_args_count(root, root.arenas.methods[this].mth_info);
		let mut args: JList<VarNodeRef> = JList::with_capacity(args_count as usize);
		let metadata: Shared<dyn ICodeMetadata> = code_info.get_code_metadata();
		// `searchDown` is generic (`where Self: Sized`); CodeMetadataStorage is the only
		// ICodeMetadata implementor, so dispatch statically on it.
		let storage: Shared<CodeMetadataStorage> = metadata
			.downcast::<CodeMetadataStorage>(metadata_as_any)
			.expect("ClassCastException: ICodeMetadata is not a CodeMetadataStorage");
		storage.get().search_down(mth_def_pos, |pos: i32, ann: Shared<dyn ICodeAnnotation>| -> Option<bool> {
			if pos > line_end_pos {
				// Stop at line end
				return Some(true);
			}
			if let Some(decl) = ann.downcast::<NodeDeclareRef>(|a| a as &dyn Any) {
				let decl: Shared<NodeDeclareRef> = decl;
				let decl_ref: CodeNodeRef = decl.get().get_node().clone();
				if let CodeNodeRef::Var(var_node) = decl_ref {
					if !MethodNode::java_equals(root, var_node.get_mth(), this) {
						// Stop if we've gone too far and have entered a different method
						return Some(true);
					}
					args.add(var_node);
				}
			}
			None
		});
		if args.len() as i32 != args_count {
			tracing::warn!("Incorrect args count, expected: {}, got: {}", args_count, args.len());
		}
		args
	}

	/// Java `public List<RegisterArg> getArgRegs()`.
	pub fn get_arg_regs<'a>(cx: &'a Ctx<'_>, this: MethodId) -> &'a [ArgId] {
		Self::get_arg_regs_list(cx, this)
	}

	/// Java `public List<RegisterArg> getArgRegs()` as the list object itself, for a caller whose
	/// `get(i)` message depends on the list class (`Collections.emptyList()` for a method without
	/// arguments, else an `ArrayList`): `JList::java_get`.
	pub fn get_arg_regs_list<'a>(cx: &'a Ctx<'_>, this: MethodId) -> &'a JList<ArgId> {
		match body_opt(cx, this).and_then(|b| b.args_list.as_ref()) {
			Some(args_list) => args_list,
			None => {
				let root: &RootNode = &*cx.root;
				let parent_class = root.arenas.methods[this].parent_class;
				let top = ClassNode::get_top_parent_class(root, parent_class);
				let mut msg = JStrBuilder::new();
				msg.append_str("Method arg registers not loaded: ");
				msg.append(&MethodNode::to_jstring(root, this));
				msg.append_str(", class status: ");
				msg.append_str(ClassNode::get_state(root, top).name());
				throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
			}
		}
	}

	/// Java `public List<RegisterArg> getAllArgRegs()`: a new list with `thisArg` first, else the
	/// internal list itself (borrowed).
	pub fn get_all_arg_regs<'a>(cx: &'a Ctx<'_>, this: MethodId) -> Cow<'a, [ArgId]> {
		let arg_regs: &'a [ArgId] = MethodNode::get_arg_regs(cx, this);
		let this_arg = MethodNode::get_this_arg(cx, this);
		if let Some(this_arg) = this_arg {
			let mut list: Vec<ArgId> = Vec::with_capacity(arg_regs.len() + 1);
			list.push(this_arg);
			list.extend(arg_regs.iter().copied());
			return Cow::Owned(list);
		}
		Cow::Borrowed(arg_regs)
	}

	/// Java `@Nullable public RegisterArg getThisArg()`.
	pub fn get_this_arg(cx: &Ctx<'_>, this: MethodId) -> Option<ArgId> {
		body_opt(cx, this).and_then(|b| b.this_arg.get())
	}

	/// Java `public void skipFirstArgument()`.
	pub fn skip_first_argument(root: &mut RootNode, this: MethodId) {
		root.arenas.methods[this].add_a_flag(AFlag::SKIP_FIRST_ARG);
	}

	/// Java `@Override public List<ArgType> getTypeParameters()`.
	pub fn get_type_parameters(root: &RootNode, this: MethodId) -> &[ArgType] {
		&root.arenas.methods[this].type_parameters
	}

	/// Java `public String getName()`.
	pub fn get_name(root: &RootNode, this: MethodId) -> JStr {
		MethodInfo::get_name(root, root.arenas.methods[this].mth_info)
	}

	/// Java `public String getAlias()`.
	pub fn get_alias(root: &RootNode, this: MethodId) -> JStr {
		MethodInfo::get_alias(root, root.arenas.methods[this].mth_info)
	}

	/// Java `getAlias()`, nullable (see `MethodInfo::get_alias_nullable`).
	pub fn get_alias_nullable(root: &RootNode, this: MethodId) -> Option<JStr> {
		MethodInfo::get_alias_nullable(root, root.arenas.methods[this].mth_info)
	}

	/// Java `@Override public ClassNode getDeclaringClass()`.
	pub fn get_declaring_class(root: &RootNode, this: MethodId) -> ClassId {
		root.arenas.methods[this].parent_class
	}

	/// Java `public ClassNode getParentClass()`.
	pub fn get_parent_class(root: &RootNode, this: MethodId) -> ClassId {
		root.arenas.methods[this].parent_class
	}

	/// Java `public ClassNode getTopParentClass()`.
	pub fn get_top_parent_class(root: &RootNode, this: MethodId) -> ClassId {
		ClassNode::get_top_parent_class(root, root.arenas.methods[this].parent_class)
	}

	/// Java `public boolean isNoCode()`.
	pub fn is_no_code(root: &RootNode, this: MethodId) -> bool {
		root.arenas.methods[this].no_code
	}

	/// Java `public InsnNode[] getInstructions()` (indexed by offset, with gaps).
	pub fn get_instructions<'a>(cx: &'a Ctx<'_>, this: MethodId) -> Option<&'a [Option<InsnId>]> {
		body_opt(cx, this).and_then(|b| b.instructions.as_deref())
	}

	/// Mutable twin of `get_instructions` (Java callers write into the returned array).
	pub fn get_instructions_mut<'a>(cx: &'a mut Ctx<'_>, this: MethodId) -> Option<&'a mut [Option<InsnId>]> {
		cx.body_of_mut(this).instructions.as_deref_mut()
	}

	/// Java `public void unloadInsnArr()`.
	pub fn unload_insn_arr(cx: &mut Ctx<'_>, this: MethodId) {
		cx.body_of_mut(this).instructions = None;
	}

	/// Java `public void initBasicBlocks()`.
	pub fn init_basic_blocks(cx: &mut Ctx<'_>, this: MethodId) {
		cx.body_of_mut(this).basic_blocks = Some(JList::new());
	}

	/// Java `public void finishBasicBlocks()`.
	pub fn finish_basic_blocks(cx: &mut Ctx<'_>, this: MethodId) {
		let cx: &mut Ctx<'_> = &mut cx.for_mth(this);
		let body = cx.body_of_mut(this);
		let blocks = body.basic_blocks.take().expect("NPE: blocks");
		body.basic_blocks = Some(utils::lock_list(blocks));
		let loops = body.take_loops_list();
		body.set_loops_list(utils::lock_list(loops));
		// JAVA: blocks.forEach(BlockNode::lock); lock() does not change the block list.
		let blocks: Vec<BlockId> = body.basic_blocks.as_ref().expect("NPE: blocks").to_vec();
		for block in blocks {
			BlockNode::lock(cx, block);
		}
	}

	/// Java `public List<BlockNode> getBasicBlocks()`.
	pub fn get_basic_blocks<'a>(cx: &'a Ctx<'_>, this: MethodId) -> Option<&'a [BlockId]> {
		body_opt(cx, this).and_then(|b| b.basic_blocks.as_deref())
	}

	/// Mutable twin of `get_basic_blocks` (Java callers `add` / `removeIf` on the returned list).
	pub fn get_basic_blocks_mut<'a>(cx: &'a mut Ctx<'_>, this: MethodId) -> Option<&'a mut JList<BlockId>> {
		cx.body_of_mut(this).basic_blocks.as_mut()
	}

	/// Java `public void setBasicBlocks(List<BlockNode> blocks)`.
	pub fn set_basic_blocks(cx: &mut Ctx<'_>, this: MethodId, blocks: JList<BlockId>) {
		cx.body_of_mut(this).basic_blocks = Some(blocks);
		MethodNode::update_block_positions(cx, this);
	}

	/// Java `public void updateBlockPositions()`.
	pub fn update_block_positions(cx: &mut Ctx<'_>, this: MethodId) {
		let cx: &mut Ctx<'_> = &mut cx.for_mth(this);
		// JAVA: BlockNode.updateBlockPositions(blocks) — passes the list; it is only read there.
		let blocks: Option<Vec<BlockId>> = cx.body_of(this).basic_blocks.as_ref().map(|b| b.to_vec());
		block_node::update_block_positions(cx, blocks.as_deref().expect("NPE: blocks"));
	}

	/// Java `public int getNextBlockCId()`.
	pub fn get_next_block_c_id(cx: &mut Ctx<'_>, this: MethodId) -> i32 {
		let body = cx.body_of_mut(this);
		let id = body.blocks_max_c_id;
		body.blocks_max_c_id = body.blocks_max_c_id.wrapping_add(1);
		id
	}

	/// Java `public BlockNode getEnterBlock()`.
	pub fn get_enter_block(cx: &Ctx<'_>, this: MethodId) -> Option<BlockId> {
		body_opt(cx, this).and_then(|b| b.enter_block.get())
	}

	/// Java `public void setEnterBlock(BlockNode enterBlock)`.
	pub fn set_enter_block(cx: &mut Ctx<'_>, this: MethodId, enter_block: BlockId) {
		cx.body_of_mut(this).enter_block = OptId::some(enter_block);
	}

	/// Java `public BlockNode getExitBlock()`.
	pub fn get_exit_block(cx: &Ctx<'_>, this: MethodId) -> Option<BlockId> {
		body_opt(cx, this).and_then(|b| b.exit_block.get())
	}

	/// Java `public void setExitBlock(BlockNode exitBlock)`.
	pub fn set_exit_block(cx: &mut Ctx<'_>, this: MethodId, exit_block: BlockId) {
		cx.body_of_mut(this).exit_block = OptId::some(exit_block);
	}

	/// Java `public List<BlockNode> getPreExitBlocks()` (`exitBlock.getPredecessors()`, read from
	/// this method's body).
	pub fn get_pre_exit_blocks<'a>(cx: &'a Ctx<'_>, this: MethodId) -> &'a [BlockId] {
		let exit_block = MethodNode::get_exit_block(cx, this).expect("NPE: exitBlock");
		// JAVA: exitBlock.getPredecessors() — the exit block belongs to this method's body.
		&cx.body_of(this).blocks[exit_block].predecessors
	}

	/// Java `public boolean isPreExitBlock(BlockNode block)` (blocks read from this method's body).
	pub fn is_pre_exit_block(cx: &Ctx<'_>, this: MethodId, block: BlockId) -> bool {
		let exit_block = MethodNode::get_exit_block(cx, this);
		// BlockNode accessors read `body()`: view this method's body so they index its arena.
		cx.with_body_view(this, |cx| {
			// JAVA: BlockNode.equals: same node or same `cid`.
			let block_equals = |a: BlockId, b: BlockId| BlockNode::java_equals(cx, a, b);
			let successors: &[BlockId] = BlockNode::get_successors(cx, block);
			if successors.len() == 1 {
				// JAVA: successors.get(0).equals(exitBlock) — equals(null) is false.
				return match exit_block {
					Some(exit_block) => block_equals(successors[0], exit_block),
					None => false,
				};
			}
			let exit_block = exit_block.expect("NPE: exitBlock");
			// List.contains(block): block.equals(e)
			BlockNode::get_predecessors(cx, exit_block).iter().any(|&p| block_equals(block, p))
		})
	}

	/// Java `public void resetLoops()`.
	pub fn reset_loops(cx: &mut Ctx<'_>, this: MethodId) {
		cx.body_of_mut(this).set_loops_list(JList::new());
	}

	/// Java `public void registerLoop(LoopInfo loop)`.
	pub fn register_loop(cx: &mut Ctx<'_>, this: MethodId, loop_: LoopId) {
		let cx: &mut Ctx<'_> = &mut cx.for_mth(this);
		if body_mut_or_create(cx, this).loops_list().is_empty() {
			*cx.body_of_mut(this).loops_list_mut() = JList::with_capacity(5);
		}
		let size = cx.body_of(this).loops_list().len() as i32;
		LoopInfo::set_id(cx, loop_, size);
		cx.body_of_mut(this).loops_list_mut().add(loop_);
	}

	/// Java `@Nullable public LoopInfo getLoopForBlock(BlockNode block)` (loops read from this
	/// method's body).
	pub fn get_loop_for_block(cx: &Ctx<'_>, this: MethodId, block: BlockId) -> Option<LoopId> {
		let loops: &[LoopId] = MethodNode::get_loops(cx, this);
		if loops.is_empty() {
			return None;
		}
		// LoopInfo accessors read `body()`: view this method's body so they index its arena.
		cx.with_body_view(this, |cx| {
			for &loop_ in loops {
				// JAVA: loop.getLoopBlocks().contains(block)
				if LoopInfo::get_loop_blocks(cx, loop_).contains(&block) {
					return Some(loop_);
				}
			}
			None
		})
	}

	/// Java `public List<LoopInfo> getAllLoopsForBlock(BlockNode block)` (loops read from this
	/// method's body).
	pub fn get_all_loops_for_block(cx: &Ctx<'_>, this: MethodId, block: BlockId) -> JList<LoopId> {
		let loops: &[LoopId] = MethodNode::get_loops(cx, this);
		if loops.is_empty() {
			return JList::empty_list();
		}
		let mut list: JList<LoopId> = JList::with_capacity(loops.len());
		// LoopInfo accessors read `body()`: view this method's body so they index its arena.
		cx.with_body_view(this, |cx| {
			for &loop_ in loops {
				// JAVA: loop.getLoopBlocks().contains(block)
				if LoopInfo::get_loop_blocks(cx, loop_).contains(&block) {
					list.add(loop_);
				}
			}
		});
		list
	}

	/// Java `public int getLoopsCount()`.
	pub fn get_loops_count(cx: &Ctx<'_>, this: MethodId) -> i32 {
		MethodNode::get_loops(cx, this).len() as i32
	}

	/// Java `public Iterable<LoopInfo> getLoops()`.
	pub fn get_loops<'a>(cx: &'a Ctx<'_>, this: MethodId) -> &'a [LoopId] {
		match body_opt(cx, this) {
			Some(b) => b.loops_list(),
			None => &[],
		}
	}

	/// Java `public ExceptionHandler addExceptionHandler(ExceptionHandler handler)`.
	pub fn add_exception_handler(cx: &mut Ctx<'_>, this: MethodId, handler: HandlerId) -> HandlerId {
		let body = body_mut_or_create(cx, this);
		if body.exception_handlers().is_empty() {
			*body.exception_handlers_mut() = JList::with_capacity(2);
		}
		body.exception_handlers_mut().add(handler);
		handler
	}

	/// Java `public boolean clearExceptionHandlers()`.
	pub fn clear_exception_handlers(cx: &mut Ctx<'_>, this: MethodId) -> bool {
		let cx: &mut Ctx<'_> = &mut cx.for_mth(this);
		if body_opt(cx, this).is_none() {
			// JAVA: Collections.emptyList().removeIf(..) -> false (unloaded node)
			return false;
		}
		// removeIf(ExceptionHandler::isRemoved): the predicate only reads, so it is evaluated
		// first, in list order, then applied in the same order.
		if cx.body_of(this).exception_handlers().is_empty() {
			// JAVA: removeIf on an empty list -> false (`exception_handlers_mut` would create the
			// rare arenas, PORTING.md 26 B5).
			return false;
		}
		let removed: Vec<bool> = cx
			.body_of(this)
			.exception_handlers()
			.iter()
			.map(|&h| ExceptionHandler::is_removed(cx, h))
			.collect();
		let mut i = 0;
		cx.body_of_mut(this).exception_handlers_mut().remove_if(|_| {
			let r = removed[i];
			i += 1;
			r
		})
	}

	/// Java `public Iterable<ExceptionHandler> getExceptionHandlers()`.
	pub fn get_exception_handlers<'a>(cx: &'a Ctx<'_>, this: MethodId) -> &'a [HandlerId] {
		match body_opt(cx, this) {
			Some(b) => b.exception_handlers(),
			None => &[],
		}
	}

	/// Java `public boolean isNoExceptionHandlers()`.
	pub fn is_no_exception_handlers(cx: &Ctx<'_>, this: MethodId) -> bool {
		MethodNode::get_exception_handlers(cx, this).is_empty()
	}

	/// Java `public int getExceptionHandlersCount()`.
	pub fn get_exception_handlers_count(cx: &Ctx<'_>, this: MethodId) -> i32 {
		MethodNode::get_exception_handlers(cx, this).len() as i32
	}

	/// Java `@Override public List<ArgType> getThrows()`.
	pub fn get_throws(root: &RootNode, this: MethodId) -> JList<ArgType> {
		let m = &root.arenas.methods[this];
		let throws_attr = m.get::<MethodThrowsAttr>(&a_type::METHOD_THROWS);
		if let Some(throws_attr) = throws_attr {
			// Utils.collectionMap over the HashSet, in its iteration order
			let list: Vec<JStr> = throws_attr.get().get_list().iter().cloned().collect();
			return utils::collection_map(&list, |s| arg_type::object(s));
		}
		let exceptions_attr = m.get::<ExceptionsAttr>(&jadx_attr_type::EXCEPTIONS);
		if let Some(exceptions_attr) = exceptions_attr {
			// JAVA: ArgType.object(null) throws in Utils.cleanObjectName (`obj.charAt(0)`)
			return utils::collection_map(exceptions_attr.get().get_list(), |s| {
				arg_type::object(s.as_ref().expect("NullPointerException: Cannot invoke \"String.charAt(int)\" because \"obj\" is null"))
			});
		}
		JList::empty_list()
	}

	/// Return true if exists method with same name and arguments count
	/// Java `public boolean isArgsOverloaded()`.
	pub fn is_args_overloaded(root: &mut RootNode, this: MethodId) -> bool {
		let this_mth_info = root.arenas.methods[this].mth_info;
		let parent_class = root.arenas.methods[this].parent_class;
		// quick check in current class
		for &method in ClassNode::get_methods(root, parent_class) {
			if method == this {
				continue;
			}
			if MethodInfo::is_overloaded_by(root, MethodNode::get_method_info(root, method), this_mth_info) {
				return true;
			}
		}
		let cls_type = ClassInfo::get_type(root, ClassNode::get_class_info(root, parent_class)).clone();
		let method_utils = root.get_method_utils().clone();
		method_utils.is_method_args_overloaded(root, &cls_type, this_mth_info)
	}

	/// Java `public boolean isConstructor()`.
	pub fn is_constructor(root: &RootNode, this: MethodId) -> bool {
		let m = &root.arenas.methods[this];
		m.acc_flags.is_constructor() && MethodInfo::is_constructor(root, m.mth_info)
	}

	/// Java `public boolean isDefaultConstructor()`.
	pub fn is_default_constructor(cx: &Ctx<'_>, this: MethodId) -> bool {
		let root: &RootNode = &*cx.root;
		if MethodNode::is_constructor(root, this) {
			let mut default_arg_count: usize = 0;
			let parent_class = root.arenas.methods[this].parent_class;
			let args_list: Option<&JList<ArgId>> = body_opt(cx, this).and_then(|b| b.args_list.as_ref());
			// workaround for non-static inner class constructor, that has synthetic argument
			if ClassInfo::is_inner(root, ClassNode::get_class_info(root, parent_class))
				&& !ClassNode::get_access_flags(root, parent_class).is_static()
			{
				let outer_cls = ClassNode::get_parent_class(root, parent_class);
				if let Some(args_list) = args_list {
					if !args_list.is_empty()
						// JAVA: argsList.get(0).getInitType() — the arg lives in this method's body.
						&& cx.body_of(this).args[args_list[0]].typed.type_.clone().expect("NPE: getInitType()")
							== *ClassInfo::get_type(root, ClassNode::get_class_info(root, outer_cls))
					{
						default_arg_count = 1;
					}
				}
			}
			return match args_list {
				None => true,
				Some(args_list) => args_list.len() == default_arg_count,
			};
		}
		false
	}

	/// Java `public int getRegsCount()`.
	pub fn get_regs_count(root: &RootNode, this: MethodId) -> i32 {
		root.arenas.methods[this].regs_count
	}

	/// Java `public int getArgsStartReg()`.
	pub fn get_args_start_reg(root: &RootNode, this: MethodId) -> i32 {
		root.arenas.methods[this].args_start_reg
	}

	/// Create new fake register arg.
	/// Java `public RegisterArg makeSyntheticRegArg(ArgType type)`.
	pub fn make_synthetic_reg_arg_arg_type(cx: &mut Ctx<'_>, this: MethodId, type_: ArgType) -> ArgId {
		let cx: &mut Ctx<'_> = &mut cx.for_mth(this);
		let arg = insn_arg::reg_int_arg_type(cx, 0, Some(type_.clone()));
		cx.body_of_mut(this).args[arg].add_a_flag(AFlag::SYNTHETIC);
		let ssa_var = MethodNode::make_new_s_var_register_arg(cx, this, arg);
		init_code_variables::init_code_var_ssa_var(cx, ssa_var);
		SSAVar::set_type(cx, ssa_var, type_);
		arg
	}

	/// Java `public RegisterArg makeSyntheticRegArg(ArgType type, String name)`.
	pub fn make_synthetic_reg_arg_arg_type_string(cx: &mut Ctx<'_>, this: MethodId, type_: ArgType, name: JStr) -> ArgId {
		let arg = MethodNode::make_synthetic_reg_arg_arg_type(cx, this, type_);
		let cx: &mut Ctx<'_> = &mut cx.for_mth(this);
		RegisterArg::set_name(cx, arg, Some(name));
		arg
	}

	/// Java `public SSAVar makeNewSVar(@NotNull RegisterArg assignArg)`.
	pub fn make_new_s_var_register_arg(cx: &mut Ctx<'_>, this: MethodId, assign_arg: ArgId) -> SsaVarId {
		let cx: &mut Ctx<'_> = &mut cx.for_mth(this);
		let reg_num = RegisterArg::get_reg_num(cx, assign_arg);
		let version = MethodNode::get_next_s_var_version(cx, this, reg_num);
		MethodNode::make_new_s_var_int_int_register_arg(cx, this, reg_num, version, assign_arg)
	}

	/// Java `public SSAVar makeNewSVar(int regNum, int version, @NotNull RegisterArg assignArg)`.
	pub fn make_new_s_var_int_int_register_arg(
		cx: &mut Ctx<'_>,
		this: MethodId,
		reg_num: i32,
		version: i32,
		assign_arg: ArgId,
	) -> SsaVarId {
		let cx: &mut Ctx<'_> = &mut cx.for_mth(this);
		body_mut_or_create(cx, this);
		let var = SSAVar::new(cx, reg_num, version, assign_arg);
		let body = cx.body_of_mut(this);
		if body.s_vars.is_empty() {
			body.s_vars = JList::new();
		}
		body.s_vars.add(var);
		var
	}

	/// Java `private int getNextSVarVersion(int regNum)`. `cx.mth` must be `this`.
	fn get_next_s_var_version(cx: &Ctx<'_>, this: MethodId, reg_num: i32) -> i32 {
		let mut v: i32 = -1;
		for &s_var in MethodNode::get_s_vars(cx, this) {
			if SSAVar::get_reg_num(cx, s_var) == reg_num {
				v = v.max(SSAVar::get_version(cx, s_var));
			}
		}
		v = v.wrapping_add(1);
		v
	}

	/// Java `public void removeSVar(SSAVar var)` (`List.remove(Object)`: first `var.equals(e)`).
	pub fn remove_s_var(cx: &mut Ctx<'_>, this: MethodId, var: SsaVarId) {
		let cx: &mut Ctx<'_> = &mut cx.for_mth(this);
		if body_opt(cx, this).is_none() {
			// JAVA: Collections.emptyList().remove(var) -> no match, no-op (unloaded node)
			return;
		}
		// one body lookup for the whole scan (24g C7); same `equals` per element
		let body = cx.body_of(this);
		let target: Option<usize> = body.s_vars.iter().position(|&e| SSAVar::java_equals_in(body, var, e));
		let mut i: usize = 0;
		cx.body_of_mut(this).s_vars.remove_first(|_| {
			let r = Some(i) == target;
			i += 1;
			r
		});
	}

	/// Java `public List<SSAVar> getSVars()`.
	pub fn get_s_vars<'a>(cx: &'a Ctx<'_>, this: MethodId) -> &'a [SsaVarId] {
		match body_opt(cx, this) {
			Some(b) => &b.s_vars,
			None => &[],
		}
	}

	/// Mutable twin of `get_s_vars` (Java callers `remove` through the returned list's iterator).
	pub fn get_s_vars_mut<'a>(cx: &'a mut Ctx<'_>, this: MethodId) -> &'a mut JList<SsaVarId> {
		&mut cx.body_of_mut(this).s_vars
	}

	/// Java `@Override public int getRawAccessFlags()`.
	pub fn get_raw_access_flags(root: &RootNode, this: MethodId) -> i32 {
		root.arenas.methods[this].acc_flags.raw_value()
	}

	/// Java `@Override public AccessInfo getAccessFlags()` (a clone of the handle: same object).
	pub fn get_access_flags(root: &RootNode, this: MethodId) -> AccessInfo {
		root.arenas.methods[this].acc_flags.clone()
	}

	/// Java `@Override public void setAccessFlags(AccessInfo newAccessFlags)`.
	pub fn set_access_flags(root: &mut RootNode, this: MethodId, new_access_flags: AccessInfo) {
		root.arenas.methods[this].acc_flags = new_access_flags;
	}

	/// Java `public Region getRegion()`.
	pub fn get_region(cx: &Ctx<'_>, this: MethodId) -> Option<RegionId> {
		body_opt(cx, this).and_then(|b| b.region.get())
	}

	/// Java `public void setRegion(Region region)`.
	pub fn set_region(cx: &mut Ctx<'_>, this: MethodId, region: RegionId) {
		body_mut_or_create(cx, this).region = OptId::some(region);
	}

	/// Java `@Override public RootNode root()`: the node belongs to the caller's root.
	pub fn root<'a>(root: &'a RootNode, _this: MethodId) -> &'a RootNode {
		// JAVA: parentClass.root()
		root
	}

	/// Java `@Override public String typeName()`.
	pub fn type_name(_root: &RootNode, _this: MethodId) -> JStr {
		JStr::from("method")
	}

	/// Java `@Override public String getInputFileName()`.
	pub fn get_input_file_name(root: &RootNode, this: MethodId) -> Option<JStr> {
		ClassNode::get_input_file_name(root, root.arenas.methods[this].parent_class)
	}

	/// Java `@Override public MethodInfo getMethodInfo()`.
	pub fn get_method_info(root: &RootNode, this: MethodId) -> MethodInfoId {
		root.arenas.methods[this].mth_info
	}

	/// Java `public long getMethodCodeOffset()`.
	pub fn get_method_code_offset(root: &mut RootNode, this: MethodId) -> i64 {
		let m = &mut root.arenas.methods[this];
		if m.no_code {
			0
		} else {
			m.code_reader.as_mut().expect("NPE: codeReader").get_code_offset() as i64
		}
	}

	/// Java `@Nullable public IDebugInfo getDebugInfo()`.
	pub fn get_debug_info(root: &mut RootNode, this: MethodId) -> Option<Box<dyn IDebugInfo>> {
		let m = &mut root.arenas.methods[this];
		if m.no_code {
			None
		} else {
			m.code_reader.as_mut().expect("NPE: codeReader").get_debug_info()
		}
	}

	/// Java `public void ignoreMethod()`.
	pub fn ignore_method(root: &mut RootNode, this: MethodId) {
		let m = &mut root.arenas.methods[this];
		m.add_a_flag(AFlag::DONT_GENERATE);
		m.no_code = true;
	}

	/// Java `@Override public void rename(String newName)`.
	/// `new_name` may be null (Java stores it as is).
	pub fn rename(root: &mut RootNode, this: MethodId, new_name: impl Into<Option<JStr>>) {
		let new_name: Option<JStr> = new_name.into();
		let override_attr = root.arenas.methods[this].get::<MethodOverrideAttr>(&a_type::METHOD_OVERRIDE);
		if let Some(override_attr) = override_attr {
			// The attribute guard is released before the alias updates.
			let related: Vec<MethodId> = {
				let set = override_attr.get().get_related_mth_nodes();
				let v: Vec<MethodId> = set.get_ref().iter().copied().collect();
				v
			};
			for related_mth in related {
				let related_info = MethodNode::get_method_info(root, related_mth);
				MethodInfo::set_alias(root, related_info, new_name.clone());
			}
		} else {
			let mth_info = root.arenas.methods[this].mth_info;
			MethodInfo::set_alias(root, mth_info, new_name);
		}
	}

	/// Calculate instructions count at current stage
	/// Java `public long countInsns()` (blocks read from this method's body).
	pub fn count_insns(cx: &Ctx<'_>, this: MethodId) -> i64 {
		if let Some(instructions) = MethodNode::get_instructions(cx, this) {
			return instructions.len() as i64;
		}
		if let Some(blocks) = MethodNode::get_basic_blocks(cx, this) {
			// JAVA: block.getInstructions().size()
			// BlockNode accessors read `body()`: view this method's body so they index its arena.
			return cx.with_body_view(this, |cx| {
				blocks.iter().map(|&block| BlockNode::get_instructions(cx, block).len() as i64).sum()
			});
		}
		-1
	}

	/// Raw instructions count in method bytecode
	/// Java `public int getInsnsCount()`.
	pub fn get_insns_count(root: &RootNode, this: MethodId) -> i32 {
		root.arenas.methods[this].insns_count
	}

	/// Returns method code with comments and annotations
	/// Java `public String getCodeStr()`.
	pub fn get_code_str(cx: &mut Ctx<'_>, this: MethodId) -> JStr {
		let top_parent_class = MethodNode::get_top_parent_class(&*cx.root, this);
		let code_info: Shared<dyn ICodeInfo> = ClassNode::get_code(cx, top_parent_class);
		let code_info = code_info.get();
		code_utils::extract_method_code(&*cx.root, this, &*code_info)
	}

	/// Java `@Override public boolean isVarArg()`.
	pub fn is_var_arg(root: &RootNode, this: MethodId) -> bool {
		root.arenas.methods[this].acc_flags.is_var_args()
	}

	/// Java `public boolean isLoaded()`.
	pub fn is_loaded(root: &RootNode, this: MethodId) -> bool {
		root.arenas.methods[this].loaded
	}

	/// Java `public @Nullable ICodeReader getCodeReader()` (reader methods take `&mut self`).
	pub fn get_code_reader(root: &mut RootNode, this: MethodId) -> Option<&mut (dyn ICodeReader + 'static)> {
		root.arenas.methods[this].code_reader.as_deref_mut()
	}

	/// Java `@Override public List<MethodNode> getUseIn()`.
	pub fn get_use_in(root: &RootNode, this: MethodId) -> &[MethodId] {
		&root.arenas.methods[this].use_in
	}

	/// Java `public void setUseIn(List<MethodNode> useIn)`.
	/// Do not modify passed list after setting
	pub fn set_use_in(root: &mut RootNode, this: MethodId, use_in: impl Into<JList<MethodId>>) {
		root.arenas.methods[this].use_in = use_in.into();

		// Notify all methods (callers) this method (callee) is used in
		let use_in: Vec<MethodId> = root.arenas.methods[this].use_in.to_vec();
		for method_used_in in use_in {
			MethodNode::add_used(root, method_used_in, this);
		}
	}

	/// Java `public void addUsed(MethodNode used)`.
	pub fn add_used(root: &mut RootNode, this: MethodId, used: MethodId) {
		// JAVA: `used != null` always true — the only caller (setUseIn) passes `this`.
		// PORTING.md §32 D4: logged; `HashSet.add` runs when the set is read (`get_used`).
		root.arenas.methods[this].methods_used.add(used);
	}

	/// Java `public void setUsed(List<MethodNode> methodsUsed)` (`new HashSet<>(collection)`).
	pub fn set_used(root: &mut RootNode, this: MethodId, methods_used: &[MethodId]) {
		// HashSet(Collection) (JDK 25): HashMap.newHashMap(max(size, 12)),
		// i.e. new HashMap<>((int) Math.ceil(max(size, 12) / 0.75d))
		let cap = ((std::cmp::max(methods_used.len(), 12) as f64) / 0.75f64).ceil() as usize;
		// PORTING.md §32 D4: a new log (the old set is dropped, as Java replaces the field).
		root.arenas.methods[this].methods_used = MethodsUsedLog::with_capacity_adds(cap, methods_used);
	}

	/// Java `public Set<MethodNode> getUsed()`. PORTING.md §32 D4: the set is rebuilt from the
	/// operation log (same table, same iteration order as the set Java holds) and returned by value;
	/// `removeInvalidMethodsUsed` appends its removals to the log.
	pub fn get_used(root: &mut RootNode, this: MethodId) -> HashSet<MethodNodeKey> {
		let mut set = root.arenas.methods[this].methods_used.replay(root);
		MethodNode::remove_invalid_methods_used(root, this, &mut set);
		set
	}

	/// Java `public List<MethodInfo> getUnresolvedUsed()`.
	pub fn get_unresolved_used(root: &RootNode, this: MethodId) -> &[MethodInfoId] {
		&root.arenas.methods[this].unresolved_used
	}

	/// Java `public void setUnresolvedUsed(List<MethodInfo> unresolvedUsed)`.
	pub fn set_unresolved_used(root: &mut RootNode, this: MethodId, unresolved_used: JList<MethodInfoId>) {
		root.arenas.methods[this].unresolved_used = ThinVec::from(unresolved_used.into_items());
	}

	/// Java `public void setCallsSelf(boolean callsSelf)`.
	pub fn set_calls_self(root: &mut RootNode, this: MethodId, calls_self: bool) {
		root.arenas.methods[this].calls_self = calls_self;
	}

	/// Java `public boolean callsSelf()`.
	pub fn calls_self(root: &RootNode, this: MethodId) -> bool {
		root.arenas.methods[this].calls_self
	}

	/// Remove any methods from the list of used methods (calees) if this method (caller) has been
	/// removed from the calee's list of callers
	/// Java `private void removeInvalidMethodsUsed()`.
	fn remove_invalid_methods_used(root: &mut RootNode, this: MethodId, methods_used: &mut HashSet<MethodNodeKey>) {
		// removeIf(methodUsed -> !methodUsed.getUseIn().contains(this)): the predicate only reads,
		// so it is evaluated first, then applied.
		let invalid: Vec<MethodId> = methods_used
			.iter()
			.filter(|k| {
				// List.contains(this): this.equals(e)
				!MethodNode::get_use_in(root, k.id).iter().any(|&e| MethodNode::java_equals(root, this, e))
			})
			.map(|k| k.id)
			.collect();
		if invalid.is_empty() {
			return;
		}
		methods_used.retain(|k| !invalid.contains(&k.id));
		// PORTING.md §32 D4: the same `removeIf` is replayed on later reads.
		root.arenas.methods[this].methods_used.retain_batch(&invalid);
	}

	/// Java `public JavaMethod getJavaNode()`.
	pub fn get_java_node(root: &RootNode, this: MethodId) -> Option<&JavaMethod> {
		root.arenas.methods[this].java_node.as_deref()
	}

	/// Java `@ApiStatus.Internal public void setJavaNode(JavaMethod javaNode)`.
	pub fn set_java_node(root: &mut RootNode, this: MethodId, java_node: JavaMethod) {
		root.arenas.methods[this].java_node = Some(Box::new(java_node));
	}

	/// Java `@Override public AnnType getAnnType()`.
	pub fn get_ann_type(_root: &RootNode, _this: MethodId) -> AnnType {
		AnnType::METHOD
	}

	/// Java `@Override public int hashCode()`.
	pub fn java_hash(root: &RootNode, this: MethodId) -> i32 {
		MethodInfo::java_hash(root, root.arenas.methods[this].mth_info)
	}

	/// Java `@Override public boolean equals(Object obj)`.
	pub fn java_equals(root: &RootNode, this: MethodId, obj: MethodId) -> bool {
		if this == obj {
			return true;
		}
		// JAVA: `obj == null || getClass() != obj.getClass()` unreachable — callers pass a
		// MethodNode and MethodNode has no subclasses.
		let other = obj;
		MethodInfo::java_equals(
			root,
			root.arenas.methods[this].mth_info,
			Some(root.arenas.methods[other].mth_info),
		)
	}

	/// Java `@Override public int compareTo(@NotNull MethodNode o)`.
	pub fn compare_to(root: &RootNode, this: MethodId, o: MethodId) -> Ordering {
		MethodInfo::compare_to(root, root.arenas.methods[this].mth_info, root.arenas.methods[o].mth_info)
	}

	/// Java `@Override public String toAttrString()`.
	pub fn to_attr_string(cx: &Ctx<'_>, this: MethodId) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&i_method_details::to_attr_string(cx, &MethodDetails::Mth(this)));
		sb.append_str(" (m)");
		sb.build()
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(root: &RootNode, this: MethodId) -> JStr {
		let m = &root.arenas.methods[this];
		let mut sb = JStrBuilder::new();
		sb.append(&ClassNode::to_jstring(root, m.parent_class));
		sb.append_char('.' as u16);
		sb.append_nullable(MethodInfo::get_name_nullable(root, m.mth_info));
		sb.append_char('(' as u16);
		sb.append(&utils::list_to_string_iterable_function(
			MethodNode::get_arg_types(root, this).iter(),
			|t: &ArgType| t.java_to_string_no_cx(),
		));
		sb.append_str("):");
		sb.append(&m.ret_type.to_jstring());
		sb.build()
	}

	// ---- Inherited `NotificationAttrNode` members, reached through the method's ID ----

	/// Java `NotificationAttrNode.checkCommentsLevel(CommentsLevel required)` on this method.
	pub fn check_comments_level(root: &RootNode, this: MethodId, required: CommentsLevel) -> bool {
		root.arenas.methods[this].notification_attr_node.check_comments_level(root, required)
	}

	/// Java `NotificationAttrNode.addError(String errStr, Throwable e)` on this method.
	pub fn add_error(root: &mut RootNode, this: MethodId, err_str: JStr, e: JavaThrowable) {
		NotificationAttrNode::add_error(root, this, err_str, e);
	}

	/// Java `NotificationAttrNode.addWarn(String warn)` on this method.
	pub fn add_warn(root: &mut RootNode, this: MethodId, warn: JStr) {
		NotificationAttrNode::add_warn(root, this, warn);
	}

	/// Java `NotificationAttrNode.addCodeComment(String comment)` on this method.
	pub fn add_code_comment_string(root: &mut RootNode, this: MethodId, comment: JStr) {
		root.arenas.methods[this].notification_attr_node.add_code_comment_string(comment);
	}

	/// Java `NotificationAttrNode.addCodeComment(String comment, CommentStyle style)` on this method.
	pub fn add_code_comment_string_comment_style(root: &mut RootNode, this: MethodId, comment: JStr, style: CommentStyle) {
		root.arenas.methods[this].notification_attr_node.add_code_comment_string_comment_style(comment, style);
	}

	/// Java `NotificationAttrNode.addWarnComment(String warn)` on this method.
	pub fn add_warn_comment_string(root: &mut RootNode, this: MethodId, warn: JStr) {
		root.arenas.methods[this].notification_attr_node.add_warn_comment_string(warn);
	}

	/// Java `NotificationAttrNode.addWarnComment(String warn, Throwable exc)` on this method.
	/// The base reads `root` while writing the node: it is moved out of the slot for the call and
	/// put back (no other code runs in between).
	pub fn add_warn_comment_string_throwable(root: &mut RootNode, this: MethodId, warn: JStr, exc: JavaThrowable) {
		let mut base = std::mem::take(&mut root.arenas.methods[this].notification_attr_node);
		base.add_warn_comment_string_throwable(root, warn, exc);
		root.arenas.methods[this].notification_attr_node = base;
	}

	/// Java `NotificationAttrNode.addInfoComment(String commentStr)` on this method.
	pub fn add_info_comment(root: &mut RootNode, this: MethodId, comment_str: JStr) {
		root.arenas.methods[this].notification_attr_node.add_info_comment(comment_str);
	}

	/// Java `NotificationAttrNode.addDebugComment(String commentStr)` on this method.
	pub fn add_debug_comment(root: &mut RootNode, this: MethodId, comment_str: JStr) {
		root.arenas.methods[this].notification_attr_node.add_debug_comment(comment_str);
	}

	/// Java `NotificationAttrNode.getCommentsLevel()` on this method.
	pub fn get_comments_level(root: &RootNode, this: MethodId) -> CommentsLevel {
		root.arenas.methods[this].notification_attr_node.get_comments_level(root)
	}
}

/// Java `implements ILoadable`.
impl ILoadable for MethodNode {
	type Id = MethodId;

	fn load(cx: &mut Ctx<'_>, this: MethodId) -> JResult<()> {
		MethodNode::load(cx, this)
	}

	fn unload(cx: &mut Ctx<'_>, this: MethodId) {
		MethodNode::unload(cx, this)
	}
}

/// Java `IRenameNode.rename(String)` (via `ICodeNode` -> `IDexNode`).
impl IRenameNode for MethodNode {
	type Id = MethodId;

	fn rename_string(root: &mut RootNode, this: MethodId, new_name: JStr) {
		MethodNode::rename(root, this, new_name);
	}
}

/// Java `IDexNode` overrides; each delegates to the inherent function of the same name above.
impl IDexNode for MethodNode {
	fn type_name(root: &RootNode, this: MethodId) -> JStr {
		MethodNode::type_name(root, this)
	}

	fn root<'a>(root: &'a RootNode, this: MethodId) -> &'a RootNode {
		MethodNode::root(root, this)
	}

	fn get_input_file_name(root: &RootNode, this: MethodId) -> Option<JStr> {
		MethodNode::get_input_file_name(root, this)
	}

	fn to_jstring(root: &RootNode, this: MethodId) -> JStr {
		MethodNode::to_jstring(root, this)
	}
}

/// Java `IUsageInfoNode.getUseIn()` (via `ICodeNode`).
impl IUsageInfoNode for MethodNode {
	type Id = MethodId;
	type UseIn = MethodId;

	fn get_use_in<'a>(root: &'a RootNode, this: MethodId) -> &'a [MethodId] {
		MethodNode::get_use_in(root, this)
	}

	fn get_use_in_mut<'a>(root: &'a mut RootNode, this: MethodId) -> &'a mut JList<MethodId> {
		&mut root.arenas.methods[this].use_in
	}
}

/// Java `ICodeNode` overrides.
impl ICodeNode for MethodNode {
	fn get_declaring_class(root: &RootNode, this: MethodId) -> Option<ClassId> {
		Some(MethodNode::get_declaring_class(root, this))
	}

	fn get_access_flags(root: &RootNode, this: MethodId) -> Option<AccessInfo> {
		Some(MethodNode::get_access_flags(root, this))
	}

	fn set_access_flags(root: &mut RootNode, this: MethodId, new_access_flags: AccessInfo) {
		MethodNode::set_access_flags(root, this, new_access_flags);
	}
}

/// Inherited from `LineAttrNode` (through `NotificationAttrNode`).
impl ILineAttributeNode for MethodNode {
	fn get_source_line(&self) -> i32 {
		self.notification_attr_node.line_attr_node.get_source_line()
	}

	fn set_source_line(&mut self, source_line: i32) {
		self.notification_attr_node.line_attr_node.set_source_line(source_line);
	}

	fn get_def_position(&self) -> i32 {
		self.notification_attr_node.line_attr_node.get_def_position()
	}

	fn set_def_position(&mut self, pos: i32) {
		self.notification_attr_node.line_attr_node.set_def_position(pos);
	}
}

// MethodNode extends NotificationAttrNode extends LineAttrNode extends AttrNode: inherits
// AttrNode's IAttributeNode.
forward_attribute_node!(MethodNode, notification_attr_node, line_attr_node, attr_node);

/// Java upcast `MethodNode` -> `AttrNode`, reachable from plugin crates (the base-class fields
/// are `pub(crate)`).
impl MethodNode {
	pub fn attr_node(&self) -> &crate::core::dex::attributes::attr_node::AttrNode {
		&self.notification_attr_node.line_attr_node.attr_node
	}

	pub fn attr_node_mut(&mut self) -> &mut crate::core::dex::attributes::attr_node::AttrNode {
		&mut self.notification_attr_node.line_attr_node.attr_node
	}
}

/// `Shared::downcast` witness for `Shared<dyn ICodeMetadata>` (never called).
fn metadata_as_any<'a>(_: &'a (dyn ICodeMetadata + 'static)) -> &'a dyn Any {
	unreachable!("Shared::downcast never calls as_any")
}

#[cfg(test)]
mod d4_tests {
	//! PORTING.md §32 D4: `MethodsUsedLog` gives the same set, in the same iteration order, as the
	//! eager `java::util::HashSet` it replaced, for any mix of `setUsed` / `addUsed` (through
	//! `setUseIn`) / `getUsed` (with `removeInvalidMethodsUsed` removals).
	use super::*;
	use crate::api::jadx_args::JadxArgs;
	use crate::core::dex::instructions::args::arg_type;
	use crate::core::process_class::tests::{cls, mth};

	/// The pre-§32 code: `Option<HashSet>` (`None` = Java's initial `new HashSet<>()`).
	struct Eager(Vec<Option<HashSet<MethodNodeKey>>>);

	impl Eager {
		fn add_used(&mut self, root: &RootNode, this: MethodId, used: MethodId) {
			self.0[this.0 as usize].get_or_insert_with(HashSet::new).add(MethodNodeKey::of(root, used));
		}
		fn set_used(&mut self, root: &RootNode, this: MethodId, list: &[MethodId]) {
			let cap = ((std::cmp::max(list.len(), 12) as f64) / 0.75f64).ceil() as usize;
			let mut set = HashSet::with_capacity(cap);
			for &m in list {
				set.add(MethodNodeKey::of(root, m));
			}
			self.0[this.0 as usize] = Some(set);
		}
		fn get_used(&mut self, root: &RootNode, this: MethodId) -> Vec<MethodId> {
			if let Some(set) = self.0[this.0 as usize].as_mut() {
				let invalid: Vec<MethodId> = set
					.iter()
					.filter(|k| !MethodNode::get_use_in(root, k.id).iter().any(|&e| MethodNode::java_equals(root, this, e)))
					.map(|k| k.id)
					.collect();
				set.retain(|k| !invalid.contains(&k.id));
			}
			self.0[this.0 as usize].get_or_insert_with(HashSet::new).iter().map(|k| k.id).collect()
		}
	}

	#[test]
	#[allow(deprecated)]
	fn d4_methods_used_log_same_set_and_order() {
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		let c = cls(&mut root, "d4.A", None);
		let mths: Vec<MethodId> = (0..150).map(|i| mth(&mut root, c, &format!("m{i}"), arg_type::INT.clone())).collect();
		let n = mths.len();
		let mut eager = Eager((0..=mths.iter().map(|m| m.0).max().unwrap() as usize).map(|_| None).collect());
		// xorshift: deterministic pseudo-random operation mix
		let mut s: u64 = 0x9E37_79B9_7F4A_7C15;
		let mut rnd = |k: usize| {
			s ^= s << 13;
			s ^= s >> 7;
			s ^= s << 17;
			(s % k as u64) as usize
		};
		for _ in 0..4000 {
			let this = mths[rnd(n)];
			match rnd(10) {
				0..=2 => {
					// setUseIn: notify callers (addUsed on each)
					let list: Vec<MethodId> = (0..rnd(40)).map(|_| mths[rnd(n)]).collect();
					for &caller in &list {
						eager.add_used(&root, caller, this);
					}
					MethodNode::set_use_in(&mut root, this, JList::from(list));
				}
				3..=4 => {
					let list: Vec<MethodId> = (0..rnd(80)).map(|_| mths[rnd(n)]).collect();
					eager.set_used(&root, this, &list);
					MethodNode::set_used(&mut root, this, &list);
				}
				5 => {
					// shrink a useIn list so getUsed has something to remove
					let mut list: Vec<MethodId> = MethodNode::get_use_in(&root, this).to_vec();
					list.retain(|_| rnd(3) != 0);
					root.arenas.methods[this].use_in = JList::from(list);
				}
				_ => {
					let want = eager.get_used(&root, this);
					let got: Vec<MethodId> = MethodNode::get_used(&mut root, this).iter().map(|k| k.id).collect();
					assert_eq!(got, want);
				}
			}
		}
		for &m in &mths {
			let want = eager.get_used(&root, m);
			let got: Vec<MethodId> = MethodNode::get_used(&mut root, m).iter().map(|k| k.id).collect();
			assert_eq!(got, want);
		}
	}

	#[test]
	fn d4_methods_used_log_layout() {
		let mut log = MethodsUsedLog::new();
		assert!(log.ops().is_empty());
		log.add(MethodId(5));
		log.retain_batch(&[MethodId(5)]);
		log.retain_batch(&[MethodId(7)]);
		log.add(MethodId(7));
		assert_eq!(log.ops(), &[0, 5, 5 | MethodsUsedLog::REMOVED, MethodsUsedLog::BATCH_END, 7 | MethodsUsedLog::REMOVED, 7]);
		let log = MethodsUsedLog::with_capacity_adds(16, &[MethodId(1), MethodId(2)]);
		assert_eq!(log.ops(), &[16, 1, 2]);
		assert_eq!(std::mem::size_of::<MethodsUsedLog>(), 8);
		assert_eq!(std::mem::size_of::<MethodNode>(), 160);
	}
}
