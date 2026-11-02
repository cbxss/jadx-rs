// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeUpdateInfo.java

use crate::api::jadx_args::JadxArgs;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::typeinference::type_update_entry::TypeUpdateEntry;
use crate::core::dex::visitors::typeinference::type_update_flags::TypeUpdateFlags;
use crate::core::dex::visitors::typeinference::type_update_request::TypeUpdateRequest;
use crate::core::utils::exceptions::jadx_overflow_exception::JADX_OVERFLOW_EXCEPTION;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::list_utils;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, MethodId};
use crate::java::exceptions;
use crate::java::util::IdentityMap;
use crate::java::{JList, JStr, JStrBuilder, JavaThrowable};

/// Java `public class TypeUpdateInfo`. Value class with identity equality (TYPES.tsv).
pub struct TypeUpdateInfo {
	/// Java `private final MethodNode mth;`
	mth: MethodId,
	/// Java `private final TypeUpdateFlags flags;`
	flags: TypeUpdateFlags,
	/// Java `private final Map<InsnArg, TypeUpdateEntry> updateMap = new IdentityHashMap<>();`
	/// Keyed by arena identity (`ArgId`). Insertion order; only iterated via `sorted()` (by seq),
	/// so Java's nondeterministic identity order never reaches output.
	update_map: IdentityMap<ArgId, TypeUpdateEntry>,
	/// Java `private final List<TypeUpdateRequest> queue = new ArrayList<>();`
	queue: JList<TypeUpdateRequest>,
	/// Java `private final List<TypeUpdateRequest> callbackQueue = new ArrayList<>();`
	callback_queue: JList<TypeUpdateRequest>,
	/// Java `private final int updatesLimitCount;`
	updates_limit_count: i32,
	/// Java `private int updateSeq = 0;`
	update_seq: i32,
}

impl TypeUpdateInfo {
	/// Java `public TypeUpdateInfo(MethodNode mth, TypeUpdateFlags flags, JadxArgs args)`.
	/// `mth.getInsnsCount()` reads root data, so this takes `root`.
	pub(crate) fn new(root: &RootNode, mth: MethodId, flags: TypeUpdateFlags, args: &JadxArgs) -> TypeUpdateInfo {
		let updates_limit_count =
			MethodNode::get_insns_count(root, mth).wrapping_mul(args.get_type_updates_limit_count());
		TypeUpdateInfo {
			mth,
			flags,
			update_map: IdentityMap::default(),
			queue: JList::new(),
			callback_queue: JList::new(),
			updates_limit_count,
			update_seq: 0,
		}
	}

	/// Java `public void queueRequest(TypeUpdateRequest request)`.
	pub fn queue_request(&mut self, request: TypeUpdateRequest) {
		self.queue.add(request);
	}

	/// Java `public void saveCallback(TypeUpdateRequest request)`.
	pub fn save_callback(&mut self, request: TypeUpdateRequest) {
		if request.get_callback().is_some() {
			self.callback_queue.add(request);
		}
	}

	/// Java `public @Nullable TypeUpdateRequest pollNextRequest()`.
	pub fn poll_next_request(&mut self) -> Option<TypeUpdateRequest> {
		list_utils::remove_last(&mut self.queue)
	}

	/// Java `public @Nullable TypeUpdateRequest pollNextCallback()`.
	pub fn poll_next_callback(&mut self) -> Option<TypeUpdateRequest> {
		list_utils::remove_last(&mut self.callback_queue)
	}

	/// No Java counterpart. Java's GC frees this object, its queued requests and their callbacks
	/// together once `TypeUpdate.apply` returns. Here the callbacks keep `Shared<TypeUpdateInfo>`
	/// (Java `final` field), so requests or callbacks still queued when `apply` exits (queue
	/// emptied with callbacks left, early return, exception unwind) form an Arc cycle. `apply`
	/// takes both queues on every exit path to break it; nothing reads them after that, so Java
	/// cannot observe the difference.
	pub(crate) fn take_queues(&mut self) -> (JList<TypeUpdateRequest>, JList<TypeUpdateRequest>) {
		(std::mem::take(&mut self.queue), std::mem::take(&mut self.callback_queue))
	}

	/// Java `public void requestUpdate(InsnArg arg, ArgType changeType)`.
	/// Takes `cx` for the exception message (`arg` and its parent insn `toString`).
	pub fn request_update(&mut self, cx: &Ctx<'_>, arg: ArgId, change_type: ArgType) {
		let seq = self.update_seq;
		self.update_seq = self.update_seq.wrapping_add(1);
		let prev = self.update_map.insert(arg, TypeUpdateEntry::new(seq, arg, change_type.clone()));
		if let Some(prev) = prev {
			let mut sb = JStrBuilder::new();
			sb.append_str("Unexpected type update override for arg: ");
			sb.append(&InsnArg::to_jstring(cx, arg));
			sb.append_str(" types: prev=");
			sb.append(&prev.get_type().to_jstring());
			sb.append_str(", new=");
			sb.append(&change_type.to_jstring());
			sb.append_str(", insn: ");
			match InsnArg::get_parent_insn(cx, arg) {
				Some(insn) => {
					sb.append(&InsnNode::to_jstring(cx, insn));
				}
				None => {
					sb.append_str("null");
				}
			}
			exceptions::throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()));
		}
		if self.update_seq > self.updates_limit_count {
			let mut sb = JStrBuilder::new();
			sb.append_str("Type inference error: updates count limit reached");
			sb.append_str(" with updateSeq = ");
			sb.append_str(&self.update_seq.to_string());
			sb.append_str(". Try increasing type updates limit count.");
			exceptions::throw(JavaThrowable::new(&JADX_OVERFLOW_EXCEPTION, sb.build()));
		}
		if self.update_seq.wrapping_rem(100) == 0 {
			// check for interruption sometimes (every update is too often)
			utils::check_thread_interrupt();
		}
	}

	/// Java `public void rollbackUpdate(InsnArg arg)`.
	pub fn rollback_update(&mut self, arg: ArgId) {
		// IdentityHashMap.remove: order of the remaining entries is kept (shift_remove).
		let removed = self.update_map.shift_remove(&arg);
		if let Some(removed) = removed {
			let seq = removed.get_seq();
			self.update_map.retain(|_, upd| !(upd.get_seq() > seq));
		}
	}

	/// Java `public void applyUpdates()`: `updateMap.values().stream().sorted()
	/// .forEach(upd -> upd.getArg().setType(upd.getType()))`. Mutates the body, so takes `cx`.
	pub fn apply_updates(&self, cx: &mut Ctx<'_>) {
		for upd in self.get_sorted_updates() {
			InsnArg::set_type(cx, upd.get_arg(), Some(upd.get_type().clone()));
		}
	}

	/// Java `public boolean isProcessed(InsnArg arg)`.
	pub fn is_processed(&self, arg: ArgId) -> bool {
		self.update_map.contains_key(&arg)
	}

	/// Java `public boolean hasUpdateWithType(InsnArg arg, ArgType type)`.
	pub fn has_update_with_type(&self, arg: ArgId, type_: &ArgType) -> bool {
		let update_entry = self.update_map.get(&arg);
		if let Some(update_entry) = update_entry {
			return update_entry.get_type() == type_;
		}
		false
	}

	/// Java `public ArgType getType(InsnArg arg)`. Falls back to `arg.getType()`, which is
	/// nullable (OWNERSHIP.tsv `Typed.type` is `Option<ArgType>`), so the result is `Option`.
	pub fn get_type(&self, cx: &Ctx<'_>, arg: ArgId) -> Option<ArgType> {
		let update_entry = self.update_map.get(&arg);
		if let Some(update_entry) = update_entry {
			return Some(update_entry.get_type().clone());
		}
		InsnArg::get_type(cx, arg)
	}

	/// Java `public MethodNode getMth()`.
	pub fn get_mth(&self) -> MethodId {
		self.mth
	}

	/// Java `public boolean isEmpty()`.
	pub fn is_empty(&self) -> bool {
		self.update_map.is_empty()
	}

	/// Java `public List<TypeUpdateEntry> getSortedUpdates()`: a new list of the map's entries,
	/// stably sorted by `compareTo` (seq). Entries are not `Clone` (identity objects), so the
	/// list holds references to the map's entries.
	pub fn get_sorted_updates(&self) -> Vec<&TypeUpdateEntry> {
		let mut list: Vec<&TypeUpdateEntry> = self.update_map.values().collect();
		list.sort_by(|a, b| a.compare_to(b));
		list
	}

	/// Java `public TypeUpdateFlags getFlags()`.
	pub(crate) fn get_flags(&self) -> TypeUpdateFlags {
		self.flags
	}

	/// Java `@Override public String toString()`:
	/// `"TypeUpdateInfo{" + flags + ' ' + getSortedUpdates() + '}'`.
	/// The list renders as `AbstractCollection.toString` (`[a, b]`); entries render IR, so `cx`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("TypeUpdateInfo{");
		sb.append(&self.flags.to_jstring());
		sb.append_char(u16::from(b' '));
		sb.append_char(u16::from(b'['));
		let mut first = true;
		for upd in self.get_sorted_updates() {
			if !first {
				sb.append_str(", ");
			}
			first = false;
			sb.append(&upd.to_jstring(cx));
		}
		sb.append_char(u16::from(b']'));
		sb.append_char(u16::from(b'}'));
		sb.build()
	}
}
