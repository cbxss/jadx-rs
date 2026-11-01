// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/maker/RegionStack.java

use std::collections::VecDeque;

use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_region;
use crate::core::utils::exceptions::jadx_overflow_exception::JADX_OVERFLOW_EXCEPTION;
use crate::ir::context::Ctx;
use crate::ir::{BlockId, MethodId, RegionId};
use crate::java::exceptions::{self, JavaThrowable};
use crate::java::util::HashSet;
use crate::java::{JStr, JStrBuilder};
use crate::jthrow;

// JAVA: private static final Logger LOG = LoggerFactory.getLogger(RegionStack.class);
// (logging goes through `tracing`).
const DEBUG: bool = false;

const REGIONS_STACK_LIMIT: i32 = 1000;

// JAVA: static { if (DEBUG) { LOG.debug("Debug enabled for {}", RegionStack.class); } }
// DEBUG is a compile-time `false`, so the static initializer has no effect; ported as a
// function run at first construction to keep the branch shape.
fn static_init() {
	if DEBUG {
		tracing::debug!("Debug enabled for {}", "class jadx.core.dex.visitors.regions.maker.RegionStack");
	}
}

/// Java `private static final class State`.
#[derive(Clone, Debug)]
struct State {
	exits: HashSet<BlockId>,
	region: Option<RegionId>,
}

impl State {
	/// Java `public State()`.
	pub fn new() -> State {
		State { exits: HashSet::new(), region: None }
	}

	/// Java `private State(State c, IRegion region)`.
	fn new_state_i_region(c: &State, region: RegionId) -> State {
		// `new HashSet<>(c.exits)` (JDK 25): HashMap.newHashMap(max(size, 12)), i.e. initial
		// capacity ceil(max(n, 12) / 0.75), then addAll in the source's iteration order.
		let n = c.exits.len();
		let mut exits = HashSet::with_capacity(((std::cmp::max(n, 12) as f64) / 0.75f64).ceil() as usize);
		for exit in c.exits.iter() {
			exits.add(*exit);
		}
		State { exits, region: Some(region) }
	}

	/// Java `public State copyWith(IRegion region)`.
	pub fn copy_with(&self, region: RegionId) -> State {
		State::new_state_i_region(self, region)
	}

	/// Java `toString()`: `"Region: " + region + ", exits: " + exits`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("Region: ");
		match self.region {
			// Java `"" + region`: IRegion toString dispatched on the concrete region kind.
			Some(region) => sb.append(&i_region::to_jstring(cx, region)),
			None => sb.append_str("null"),
		};
		sb.append_str(", exits: ");
		// AbstractCollection.toString: "[e1, e2, ...]" in HashSet iteration order.
		sb.append_str("[");
		let mut first = true;
		for exit in self.exits.iter() {
			if !first {
				sb.append_str(", ");
			}
			first = false;
			sb.append(&BlockNode::to_jstring(cx, *exit));
		}
		sb.append_str("]");
		sb.build()
	}
}

/// Java `final class RegionStack` (value scope).
#[derive(Debug)]
pub struct RegionStack {
	stack: VecDeque<State>,
	cur_state: State,
}

impl RegionStack {
	/// Java `public RegionStack(MethodNode mth)`.
	pub fn new(mth: MethodId) -> RegionStack {
		static_init();
		if DEBUG {
			// JAVA: LOG.debug("New RegionStack: {}", mth);
			// No Ctx here to render MethodNode.toString(); DEBUG is compile-time false, so the
			// id's Debug form stands in.
			tracing::debug!("New RegionStack: {:?}", mth);
		}
		RegionStack { stack: VecDeque::new(), cur_state: State::new() }
	}

	/// Java `public void push(IRegion region)`.
	pub fn push(&mut self, region: RegionId) {
		// Deque.push == addFirst
		self.stack.push_front(self.cur_state.clone());
		if self.stack.len() as i32 > REGIONS_STACK_LIMIT {
			jthrow!(JADX_OVERFLOW_EXCEPTION, "Regions stack size limit reached");
		}
		self.cur_state = self.cur_state.copy_with(region);
		if DEBUG {
			// JAVA: LOG.debug("Stack push: {}: {}", size(), curState);
			// No Ctx here for State.toString(); DEBUG is compile-time false, Debug form stands in.
			tracing::debug!("Stack push: {}: {:?}", self.size(), self.cur_state);
		}
	}

	/// Java `public void pop()`.
	pub fn pop(&mut self) {
		// Deque.pop == removeFirst: NoSuchElementException on empty
		self.cur_state = match self.stack.pop_front() {
			Some(s) => s,
			None => exceptions::throw(JavaThrowable::without_message(&exceptions::NO_SUCH_ELEMENT_EXCEPTION)),
		};
		if DEBUG {
			// JAVA: LOG.debug("Stack  pop: {}: {}", size(), curState);
			// No Ctx here for State.toString(); DEBUG is compile-time false, Debug form stands in.
			tracing::debug!("Stack  pop: {}: {:?}", self.size(), self.cur_state);
		}
	}

	/// Add boundary(exit) node for current stack frame
	///
	/// `exit`: boundary node, null will be ignored
	pub fn add_exit(&mut self, exit: Option<BlockId>) {
		if let Some(exit) = exit {
			self.cur_state.exits.add(exit);
		}
	}

	/// Java `public void addExits(Collection<BlockNode> exits)`.
	pub fn add_exits(&mut self, exits: impl IntoIterator<Item = BlockId>) {
		for exit in exits {
			self.add_exit(Some(exit));
		}
	}

	/// Java `public void removeExit(@Nullable BlockNode exit)`.
	pub fn remove_exit(&mut self, exit: Option<BlockId>) {
		if let Some(exit) = exit {
			self.cur_state.exits.remove(&exit);
		}
	}

	/// Java `public boolean containsExit(BlockNode exit)`.
	pub fn contains_exit(&self, exit: BlockId) -> bool {
		self.cur_state.exits.contains(&exit)
	}

	/// Java `public Iterable<BlockNode> getExits()` (live view of the current state's set).
	pub fn get_exits(&self) -> &HashSet<BlockId> {
		&self.cur_state.exits
	}

	/// Java `public IRegion peekRegion()` (null for the initial state).
	pub fn peek_region(&self) -> Option<RegionId> {
		self.cur_state.region
	}

	/// Java `public int size()`.
	pub fn size(&self) -> i32 {
		self.stack.len() as i32
	}

	/// Java `public RegionStack clear()` (returns `this`).
	pub fn clear(&mut self) -> &mut RegionStack {
		self.stack.clear();
		self.cur_state = State::new();
		self
	}

	/// Java `toString()`: `"Region stack size: " + size() + ", last: " + curState`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("Region stack size: ");
		sb.append_str(&self.size().to_string());
		sb.append_str(", last: ");
		sb.append(&self.cur_state.to_jstring(cx));
		sb.build()
	}
}

impl crate::ir::context::JavaToString for RegionStack {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
