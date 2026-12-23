//! Not Java (PORTING.md 27): the K2 body drop's slot marks, its mode, and the drop audit.
//!
//! Java keeps the whole IR of every class that reached `PROCESS_COMPLETE`. A class that was
//! generated and unloaded and is then re-processed as a dependency of a later class (K2) is never
//! generated again in a CLI batch save, and its bodies are read afterwards only by the readers of
//! PORTING.md 27 b. `ProcessClass.process` (`core/process_class.rs` `drop_completed_bodies`) drops
//! the bodies no such reader can reach (keep rules d(1)-d(5), d(7), the constructors of a
//! superclass of an anonymous class, and d(8), lambda bodies of an inlined method), and keeps a body pinned at its current epoch (d(6): a drop
//! would only move it to `retired`). A dropped slot keeps a `DROPPED`
//! mark (`Unit::drop_body`): `Unit::body` / `body_mut` panic on it (`marked_read`), and so do the
//! epoch accessors when no retired copy exists (`dropped_read`), so a hole in the keep rules fails the run instead of changing output. This changes only what is retained, never
//! what is computed: no attribute, ID or traversal order depends on it.
//!
//! **Enabled only for the CLI batch save.** `RootNode::set_drop_completed_bodies` is set by
//! `jadx-cli` around `JadxDecompiler.save` (each class is then generated exactly once, NoOp code
//! cache) and is off by default, so API and plugin paths that regenerate a completed class
//! (`JavaClass.decompile`, `MethodNode.getCodeStr`, `decompileWithMode`) never see a dropped slot.
//!
//! **`JADX_DROP_AUDIT`** (read once; only has an effect while the drop is enabled):
//! - unset: drop, no report;
//! - `1`: audit. Nothing is dropped; every body the drop would decide on is marked with its
//!   decision (dropped, or the keep rule that kept it) and every later read of a marked body
//!   through `Unit::body` / `body_mut` is recorded, classified by the innermost
//!   `ProcessClass.process` frame's top class (`own` = the body's top, `foreign` = another top).
//!   Reads through the epoch accessors (`Ctx::body_at` / `with_body_at` / `with_body_at_view`)
//!   of a marked body are recorded the same way unless a holder pinned that epoch (`Unit::epoch_read`):
//!   an unpinned epoch read of a dropped body has no retired copy and fails after a real drop.
//!   (Keep rule (6) keeps every body pinned at its current epoch, so no dropped body has one.)
//!   The report (stderr, after the save) gives per decision the bodies, the bodies read and the
//!   read hits; the first reads of would-be-dropped bodies are printed with a backtrace;
//! - `stats`: drop, and print the decision counts after the save.
//!
//! Counters are process-wide atomics (statistics only, never read by the decompiler).

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::{ClassId, MethodId};

/// Slot mark: the body was dropped (`Unit::drop_body`).
pub const DROPPED: u8 = 0x80;
/// Audit slot mark bits: the low 4 bits are the decision (`KIND_*`), and these two record that the
/// marked body was read from its own top's frame / from another top's frame.
pub const READ_OWN: u8 = 0x10;
pub const READ_FOREIGN: u8 = 0x20;
const KIND_MASK: u8 = 0x0f;

/// Decisions (audit mark kinds and counter rows). `KIND_DROP` is "dropped"; the others name the
/// keep rule of PORTING.md 27 d that kept the body (the first one that holds, in this order).
pub const KIND_INLINE: u8 = 1;
pub const KIND_THROWS: u8 = 2;
pub const KIND_SKIP_ARGS: u8 = 3;
pub const KIND_HOST_OWN: u8 = 4;
pub const KIND_HOST_CHAIN: u8 = 5;
pub const KIND_ARRAY_RET: u8 = 6;
pub const KIND_PINNED: u8 = 7;
pub const KIND_DROP: u8 = 8;
pub const KIND_ANON_SUPER_CTOR: u8 = 9;
pub const KIND_INLINED_LAMBDA: u8 = 10;
const KINDS: usize = 11;
const KIND_NAMES: [&str; KINDS] = [
	"",
	"keep (1) inline candidate without METHOD_INLINE",
	"keep (2) METHOD_THROWS missing or not visited",
	"keep (3) SKIP_MTH_ARGS",
	"keep (4) codegen host in another top: own attribute",
	"keep (4) codegen host in another top: inherited from the chain",
	"keep (5) non-void, returns an array",
	"keep (6) pinned at the current epoch (BodyRef holder)",
	"dropped",
	"keep (7) constructor of a superclass of an anonymous class",
	"keep (8) lambda body of a method inlined into its callers",
];

/// The drop mode for this process (from `JADX_DROP_AUDIT`, see the module doc).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
	Drop,
	Audit,
	Stats,
}

pub fn mode() -> Mode {
	static MODE: OnceLock<Mode> = OnceLock::new();
	*MODE.get_or_init(|| match std::env::var("JADX_DROP_AUDIT").as_deref() {
		Ok("1") => Mode::Audit,
		Ok("stats") => Mode::Stats,
		_ => Mode::Drop,
	})
}

#[inline]
fn audit() -> bool {
	mode() == Mode::Audit
}

static DECIDED: [AtomicU64; KINDS] = [const { AtomicU64::new(0) }; KINDS];
/// `[kind][0 own / 1 foreign]`: bodies read at least once, and read hits.
static READ_BODIES: [[AtomicU64; 2]; KINDS] = [const { [const { AtomicU64::new(0) }; 2] }; KINDS];
static READ_HITS: [[AtomicU64; 2]; KINDS] = [const { [const { AtomicU64::new(0) }; 2] }; KINDS];
static CLASSES: AtomicU64 = AtomicU64::new(0);
static GUARD_SKIPS: AtomicU64 = AtomicU64::new(0);
static BACKTRACES: AtomicU64 = AtomicU64::new(0);
const MAX_BACKTRACES: u64 = 10;

/// A K2 class whose bodies were decided on.
pub fn count_class() {
	CLASSES.fetch_add(1, Ordering::Relaxed);
}

/// A K2 class left whole because a frame up the stack may hold IDs of its unit.
pub fn count_guard_skip() {
	GUARD_SKIPS.fetch_add(1, Ordering::Relaxed);
}

/// One body decided on (`kind`).
pub fn count_decision(kind: u8) {
	DECIDED[kind as usize].fetch_add(1, Ordering::Relaxed);
}

/// Whether the drop audit marks bodies instead of dropping them.
pub fn is_audit() -> bool {
	audit()
}

thread_local! {
	/// Audit only: the top class of the innermost `ProcessClass.process` frame on this thread
	/// (`u32::MAX`: none).
	static FRAME_TOP: Cell<u32> = const { Cell::new(u32::MAX) };
}

/// Restores the enclosing frame's top on drop.
pub struct FrameGuard(Option<u32>);

impl Drop for FrameGuard {
	fn drop(&mut self) {
		if let Some(prev) = self.0 {
			FRAME_TOP.with(|t| t.set(prev));
		}
	}
}

/// `ProcessClass.process` entry: in audit mode, record `cls`'s top as the innermost frame's top.
pub fn enter_frame(root: &RootNode, cls: ClassId) -> FrameGuard {
	if !audit() {
		return FrameGuard(None);
	}
	let top = ClassNode::get_top_parent_class(root, cls);
	FrameGuard(Some(FRAME_TOP.with(|t| t.replace(top.0))))
}

/// `Unit::body` / `body_mut` on a marked slot: panic on a dropped body, record an audit read.
#[cold]
#[inline(never)]
pub fn marked_read(root: &RootNode, mth: MethodId, mark: &Cell<u8>) {
	let m = mark.get();
	if m & DROPPED != 0 {
		dropped_read(root, mth);
	}
	let cls = MethodNode::get_parent_class(root, mth);
	let kind = (m & KIND_MASK) as usize;
	let frame = FRAME_TOP.with(|t| t.get());
	let top = ClassNode::get_top_parent_class(root, cls);
	let foreign = frame != top.0;
	let (side, bit) = if foreign { (1, READ_FOREIGN) } else { (0, READ_OWN) };
	READ_HITS[kind][side].fetch_add(1, Ordering::Relaxed);
	if m & bit == 0 {
		mark.set(m | bit);
		READ_BODIES[kind][side].fetch_add(1, Ordering::Relaxed);
		if kind == KIND_DROP as usize && BACKTRACES.fetch_add(1, Ordering::Relaxed) < MAX_BACKTRACES {
			let frame_name = if frame == u32::MAX {
				"<no ProcessClass frame>".to_string()
			} else {
				ClassNode::get_full_name(root, ClassId(frame)).to_string()
			};
			eprintln!(
				"DROP AUDIT: read of a would-be-dropped body {}.{} ({}) in the frame of {}\n{}",
				ClassNode::get_full_name(root, cls),
				MethodNode::get_name(root, mth),
				if foreign { "foreign" } else { "own" },
				frame_name,
				std::backtrace::Backtrace::force_capture()
			);
		}
	}
}

/// A read of a dropped body (`Unit::body` / `body_mut`, or an epoch accessor with no retired
/// copy): the "dropped body: " panic `java_try` re-raises (never a Java exception).
#[cold]
#[inline(never)]
pub fn dropped_read(root: &RootNode, mth: MethodId) -> ! {
	let cls = MethodNode::get_parent_class(root, mth);
	panic!(
		"dropped body: {}.{} was dropped by the K2 body drop (PORTING.md 27) and read again",
		ClassNode::get_full_name(root, cls),
		MethodNode::get_name(root, mth)
	);
}

/// The number of bodies that would have been dropped and were read (audit mode; 0 = no read of
/// a dropped body, which is what makes the real drop output-identical).
pub fn dropped_reads() -> u64 {
	READ_BODIES[KIND_DROP as usize][0].load(Ordering::Relaxed) + READ_BODIES[KIND_DROP as usize][1].load(Ordering::Relaxed)
}

/// After the CLI save: the decision counts (and, in audit mode, the reads) on stderr. Nothing in
/// the default mode.
pub fn report() {
	let mode = mode();
	if mode == Mode::Drop {
		return;
	}
	let name = if mode == Mode::Audit { "DROP AUDIT" } else { "DROP STATS" };
	eprintln!(
		"{}: K2 classes {}, guard skips {}",
		name,
		CLASSES.load(Ordering::Relaxed),
		GUARD_SKIPS.load(Ordering::Relaxed)
	);
	// The keep rules in rule order, then "dropped".
	let order = (1..KINDS).filter(|&k| k != KIND_DROP as usize).chain(std::iter::once(KIND_DROP as usize));
	for k in order {
		let d = DECIDED[k].load(Ordering::Relaxed);
		if mode == Mode::Audit {
			eprintln!(
				"{}: {:<62} bodies {:>9}  read own {} ({} hits)  read foreign {} ({} hits)",
				name,
				KIND_NAMES[k],
				d,
				READ_BODIES[k][0].load(Ordering::Relaxed),
				READ_HITS[k][0].load(Ordering::Relaxed),
				READ_BODIES[k][1].load(Ordering::Relaxed),
				READ_HITS[k][1].load(Ordering::Relaxed)
			);
		} else {
			eprintln!("{}: {:<62} bodies {:>9}", name, KIND_NAMES[k], d);
		}
	}
	if mode == Mode::Audit {
		eprintln!("{}: dropped-body reads {}", name, dropped_reads());
	}
}
