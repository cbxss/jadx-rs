// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/SkipMethodArgsAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::utils;
use crate::ir::context::{Attr, Ctx};
use crate::ir::{ArgId, AttrRef, MethodId};
use crate::java::exceptions::throw;
use crate::java::util::BitSet;
use crate::java::{JStr, JStrBuilder, JavaThrowable};

/// Java `public class SkipMethodArgsAttr extends PinnedAttribute`.
///
/// Stored as `AttrRef<SkipMethodArgsAttr>` (TYPES.tsv: equality `identity`, no `equals` /
/// `hashCode` override, so no `PartialEq` is derived).
///
/// Fields per OWNERSHIP.tsv (`final`, owned):
/// - `skipArgs: BitSet` -> `BitSet`.
pub struct SkipMethodArgsAttr {
	skip_args: BitSet,
}

impl SkipMethodArgsAttr {
	/// Java `public static void skipArg(MethodNode mth, RegisterArg arg)`.
	/// `Utils.indexInListByRef(mth.getArgRegs(), arg)`: the argument list is read from the method
	/// body (`MethodNode.getArgRegs`), so `cx` is taken.
	pub fn skip_arg_method_node_register_arg(cx: &mut Ctx<'_>, mth: MethodId, arg: ArgId) {
		let arg_num: i32 = utils::index_in_list_by_ref(MethodNode::get_arg_regs(cx, mth), &arg);
		if arg_num == -1 {
			// Java: "Arg not found: " + arg (RegisterArg.toString()).
			let mut msg = JStrBuilder::new();
			msg.append_str("Arg not found: ");
			msg.append(&RegisterArg::to_jstring(cx, arg));
			throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
		}
		Self::skip_arg_method_node_int(&mut *cx.root, mth, arg_num);
	}

	/// Java `public static void skipArg(MethodNode mth, int argNum)`.
	/// Touches only root data (the method's attribute storage), so `root` is taken.
	pub fn skip_arg_method_node_int(root: &mut RootNode, mth: MethodId, arg_num: i32) {
		let existing: Option<AttrRef<SkipMethodArgsAttr>> =
			root.arenas.methods[mth].get::<SkipMethodArgsAttr>(&a_type::SKIP_MTH_ARGS);
		let attr: AttrRef<SkipMethodArgsAttr> = match existing {
			Some(attr) => attr,
			None => {
				let attr: AttrRef<SkipMethodArgsAttr> = AttrRef::new(SkipMethodArgsAttr::new(&*root, mth));
				root.arenas.methods[mth].add_attr_i_jadx_attribute(attr.clone().upcast(|a| a as _));
				attr
			}
		};
		attr.get().skip(arg_num);
	}

	/// Java `public static boolean isSkip(@Nullable MethodNode mth, int argNum)`.
	/// `mth` is `@Nullable`, so `None` is possible (Java `mth == null`).
	pub fn is_skip_method_node_int(root: &RootNode, mth: Option<MethodId>, arg_num: i32) -> bool {
		let mth = match mth {
			None => return false,
			Some(mth) => mth,
		};
		if arg_num == 0 && root.arenas.methods[mth].contains_a_flag(AFlag::SKIP_FIRST_ARG) {
			return true;
		}
		let attr: AttrRef<SkipMethodArgsAttr> = match root.arenas.methods[mth].get::<SkipMethodArgsAttr>(&a_type::SKIP_MTH_ARGS) {
			None => return false,
			Some(attr) => attr,
		};
		attr.get().is_skip_int(arg_num)
	}

	/// Java `private SkipMethodArgsAttr(MethodNode mth)`. Single constructor, so the name is `new`.
	/// `new BitSet(mth.getMethodInfo().getArgsCount())`.
	fn new(root: &RootNode, mth: MethodId) -> SkipMethodArgsAttr {
		let mth_info = MethodNode::get_method_info(root, mth);
		SkipMethodArgsAttr {
			skip_args: BitSet::new_int(MethodInfo::get_args_count(root, mth_info)),
		}
	}

	/// Java `public void skip(int argNum)`.
	pub fn skip(&mut self, arg_num: i32) {
		self.skip_args.set_int(arg_num);
	}

	/// Java `public boolean isSkip(int argNum)`.
	pub fn is_skip_int(&self, arg_num: i32) -> bool {
		self.skip_args.get_int(arg_num)
	}

	/// Java `public int getSkipCount()`: `skipArgs.cardinality()`.
	pub fn get_skip_count(&self) -> i32 {
		self.skip_args.cardinality()
	}

	/// Java `@Override public AType<SkipMethodArgsAttr> getAttrType()`: `return AType.SKIP_MTH_ARGS;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::SKIP_MTH_ARGS
	}

	/// Java `@Override public String toString()`: `"SKIP_MTH_ARGS: " + skipArgs`.
	/// `skipArgs` is concatenated through `BitSet.toString()` (`{i, j, ...}` in ascending order).
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("SKIP_MTH_ARGS: ");
		sb.append(&BitSet::to_jstring(&self.skip_args));
		sb.build()
	}
}

impl IJadxAttribute for SkipMethodArgsAttr {
	/// Java `@Override public AType<SkipMethodArgsAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		SkipMethodArgsAttr::get_attr_type(self)
	}

	/// Inherited `final` `PinnedAttribute.keepLoaded()` (returns `true`): the single body lives in
	/// `PinnedAttribute::keep_loaded`.
	fn keep_loaded(&self) -> bool {
		PinnedAttribute::keep_loaded()
	}

	/// Inherited `IJadxAttribute.toAttrString()` default: `this.toString()`, which this class
	/// overrides (`to_jstring`). The rendering needs no `cx`, so the cx-free trait method applies.
	fn to_attr_string(&self) -> JStr {
		self.to_jstring()
	}
}

/// Java `Object.getClass()` for `SkipMethodArgsAttr` (required by the core `Attr` view).
impl crate::java::JavaObject for SkipMethodArgsAttr {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.attributes.nodes.SkipMethodArgsAttr"
	}
}

/// Core attribute view (`ir/context.rs` `Attr`): `IJadxAttribute.toAttrString()` -> `this.toString()`;
/// the rendering needs no IR, so `cx` is unused.
impl Attr for SkipMethodArgsAttr {
	fn trace(&self, _m: &mut crate::ir::sweep::Marker) {}
	fn to_attr_string_cx(&self, _cx: &Ctx<'_>) -> JStr {
		self.to_jstring()
	}
}

crate::java_to_string_no_cx!(SkipMethodArgsAttr);

impl std::fmt::Display for SkipMethodArgsAttr {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
