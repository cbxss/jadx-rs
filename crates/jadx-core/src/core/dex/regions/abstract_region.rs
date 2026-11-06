// Ported from jadx-core/src/main/java/jadx/core/dex/regions/AbstractRegion.java

//! Java `public abstract class AbstractRegion extends AttrNode implements IRegion`.
//!
//! TYPES.tsv: scope `body`, Rust type `RegionId`, equality `identity`; the concrete subclasses are
//! the closed set `AbstractRegionKind` (PORTING.md resolved questions 2/5). Every region is one
//! `AbstractRegion` arena object: `parent` and the embedded `AttrNode` base are shared, and `kind`
//! names the concrete subclass and carries its payload (`Region`, `SwitchRegion`, ...). Instance
//! methods are associated functions taking `cx` and `this: RegionId`. The `IRegion` dispatch lives
//! in `i_region.rs`; the default `replaceSubBlock` is this file's `replace_sub_block`.

use crate::core::dex::attributes::attr_node::{forward_attribute_node, AttrNode};
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::regions::conditions::if_region::IfRegion;
use crate::core::dex::regions::loops::loop_region::LoopRegion;
use crate::core::dex::regions::region::Region;
use crate::core::dex::regions::switch_region::SwitchRegion;
use crate::core::dex::regions::synchronized_region::SynchronizedRegion;
use crate::core::dex::regions::try_catch_region::TryCatchRegion;
use crate::ir::context::Ctx;
use crate::ir::RegionId;

/// Concrete subclasses of `AbstractRegion` (the closed set behind Java's `IRegion` implementors).
/// `ConditionRegion` is abstract, so `IfRegion` and `LoopRegion` appear directly.
/// Layout (PORTING.md 25 L5): the rare kinds are boxed, so the enum is as large as the common
/// `Region` / `IfRegion` payloads.
pub enum AbstractRegionKind {
	Region(Region),
	SwitchRegion(Box<SwitchRegion>),
	SynchronizedRegion(Box<SynchronizedRegion>),
	TryCatchRegion(Box<TryCatchRegion>),
	IfRegion(IfRegion),
	LoopRegion(Box<LoopRegion>),
}

impl AbstractRegionKind {
	/// Java `this.getClass()` of the concrete region, as `Class.toString()` prints it
	/// (`"class " + getName()`).
	fn java_class_string(&self) -> &'static str {
		match self {
			AbstractRegionKind::Region(..) => "class jadx.core.dex.regions.Region",
			AbstractRegionKind::SwitchRegion(..) => "class jadx.core.dex.regions.SwitchRegion",
			AbstractRegionKind::SynchronizedRegion(..) => "class jadx.core.dex.regions.SynchronizedRegion",
			AbstractRegionKind::TryCatchRegion(..) => "class jadx.core.dex.regions.TryCatchRegion",
			AbstractRegionKind::IfRegion(..) => "class jadx.core.dex.regions.conditions.IfRegion",
			AbstractRegionKind::LoopRegion(..) => "class jadx.core.dex.regions.loops.LoopRegion",
		}
	}
}

/// Java `public abstract class AbstractRegion extends AttrNode implements IRegion`.
pub struct AbstractRegion {
	/// Java `extends AttrNode` (embedded base; `IAttributeNode` is forwarded through it).
	pub(crate) attr_node: AttrNode,
	/// Java `private IRegion parent`. Null for the top region, so `Option<RegionId>`.
	parent: Option<RegionId>,
	/// The concrete subclass and its payload (`super(parent)` plus the subclass fields).
	pub(crate) kind: AbstractRegionKind,
}

forward_attribute_node!(AbstractRegion, attr_node);

// Layout check (PORTING.md 25 L5).
const _: () = assert!(std::mem::size_of::<AbstractRegion>() == 56);

impl AbstractRegion {
	/// Java `public AbstractRegion(IRegion parent)`: the `super(parent)` half of a subclass
	/// constructor. Subclass files call this with their own `AbstractRegionKind` variant and then
	/// allocate the result in `cx.body_mut().regions`.
	pub(crate) fn new_kind(kind: AbstractRegionKind, parent: Option<RegionId>) -> AbstractRegion {
		AbstractRegion { attr_node: AttrNode::new(), parent, kind }
	}

	/// Java `@Override public IRegion getParent()`.
	pub fn get_parent(cx: &Ctx<'_>, this: RegionId) -> Option<RegionId> {
		cx.body().regions[this].parent()
	}

	/// `getParent()` on an already-resolved region (for walks that resolve the body once).
	pub(crate) fn parent(&self) -> Option<RegionId> {
		self.parent
	}

	/// Java `@Override public void setParent(IRegion parent)`.
	pub fn set_parent(cx: &mut Ctx<'_>, this: RegionId, parent: Option<RegionId>) {
		cx.body_mut().regions[this].parent = parent;
	}

	/// Java `@Override public boolean replaceSubBlock(IContainer oldBlock, IContainer newBlock)`.
	/// Default for the kinds that do not override it: logs a warning and returns `false`.
	pub fn replace_sub_block(cx: &mut Ctx<'_>, this: RegionId, _old_block: Container, _new_block: Container) -> bool {
		let class = cx.body().regions[this].kind.java_class_string();
		tracing::warn!("Replace sub block not supported for class \"{}\"", class);
		false
	}

	/// Java `public void updateParent(IContainer container, IRegion newParent)`.
	/// `instanceof IRegion` is the `Container::AbstractRegion` variant (`IContainer` implementors
	/// that are regions). `newParent` is never null at the Java call sites.
	pub fn update_parent(cx: &mut Ctx<'_>, container: Container, new_parent: RegionId) {
		if let Container::AbstractRegion(region) = container {
			AbstractRegion::set_parent(cx, region, Some(new_parent));
		}
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for AbstractRegion {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.attr_node.trace(m);
		self.parent.trace(m);
		match &self.kind {
			AbstractRegionKind::Region(r) => r.trace(m),
			AbstractRegionKind::SwitchRegion(r) => r.trace(m),
			AbstractRegionKind::SynchronizedRegion(r) => r.trace(m),
			AbstractRegionKind::TryCatchRegion(r) => r.trace(m),
			AbstractRegionKind::IfRegion(r) => r.trace(m),
			AbstractRegionKind::LoopRegion(r) => r.trace(m),
		}
	}
}
