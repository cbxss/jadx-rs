// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/pass/KotlinMetadataDecompilePass.kt

use std::any::Any;

use jadx_input_api::api::plugins::input::data::access_flags;

use crate::api::plugins::pass::impl_::ordered_jadx_pass_info::OrderedJadxPassInfo;
use crate::api::plugins::pass::jadx_pass::JadxPass;
use crate::api::plugins::pass::jadx_pass_info::JadxPassInfo;
use crate::api::plugins::pass::types::jadx_decompile_pass::{self, JadxDecompilePass};
use crate::api::plugins::pass::types::jadx_pass_type::JadxPassType;
use crate::core::deobf::name_mapper;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::rename_reason_attr::RenameReasonAttr;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, MethodId, Shared};
use crate::java::JStr;
use crate::plugins::kotlin::metadata::kotlin_metadata_options::KotlinMetadataOptions;
use crate::plugins::kotlin::metadata::utils::km_class_wrapper::{get_wrapper, KmClassWrapper};

const METADATA_REASON: &str = "from kotlin metadata";
const COMPANION_FIELD: &str = "INSTANCE";
const COMPANION_CLASS: &str = "Companion";
const TO_STRING_REASON: &str = "from toString";
const GETTER_REASON: &str = "from getter";

/// Kotlin `class KotlinMetadataDecompilePass(private val options: KotlinMetadataOptions) : JadxDecompilePass`.
pub struct KotlinMetadataDecompilePass {
	options: Shared<KotlinMetadataOptions>,
}

impl KotlinMetadataDecompilePass {
	pub fn new(options: Shared<KotlinMetadataOptions>) -> KotlinMetadataDecompilePass {
		KotlinMetadataDecompilePass { options }
	}

	/// Kotlin `override fun visit(cls: ClassNode): Boolean`.
	fn visit(&mut self, cx: &mut Ctx<'_>, cls: ClassId) -> bool {
		// cls.innerClasses.forEach(::visit): visiting does not change the inner class list.
		let inner_classes: Vec<ClassId> = ClassNode::get_inner_classes(&*cx.root, cls).to_vec();
		for inner in inner_classes {
			self.visit(cx, inner);
		}

		let Some(wrapper) = get_wrapper(&*cx.root, cls) else {
			return false;
		};
		let (method_args, fields, companion, data_class, to_string, getters) = {
			let o = self.options.get_ref();
			(o.is_method_args(), o.is_fields(), o.is_companion(), o.is_data_class(), o.is_to_string(), o.is_getters())
		};
		if method_args {
			rename_method_args(cx, &wrapper);
		}
		if fields {
			rename_fields(cx.root, &wrapper);
		}
		if companion {
			rename_companion(cx.root, &wrapper);
		}
		if data_class {
			fix_data_class(cx.root, &wrapper);
		}
		if to_string {
			rename_to_string(cx, &wrapper);
		}
		if getters {
			rename_getters(cx, &wrapper);
		}

		false
	}
}

fn rename_method_args(cx: &mut Ctx<'_>, wrapper: &KmClassWrapper) {
	let args = wrapper.get_method_args(cx);
	for (mth, list) in args {
		let mut mcx = cx.for_mth(mth);
		for arg in list {
			// TODO: comment not being added?
			let rename_reason = RenameReasonAttr::for_node(&mut mcx.body_mut().args[arg.r_arg].typed.attr_node);
			rename_reason.get().append(&JStr::from(METADATA_REASON));
			RegisterArg::set_name(&mut mcx, arg.r_arg, Some(arg.alias));
		}
	}
}

fn rename_fields(root: &mut RootNode, wrapper: &KmClassWrapper) {
	let fields = wrapper.get_fields(root);
	for f in fields {
		if !root.arenas.fields[f.field].contains_a_flag(AFlag::DONT_RENAME) {
			let rename_reason =
				RenameReasonAttr::for_node(&mut root.arenas.fields[f.field].notification_attr_node.line_attr_node.attr_node);
			rename_reason.get().append(&JStr::from(METADATA_REASON));
			FieldNode::rename(root, f.field, f.alias);
		}
	}
}

fn rename_companion(root: &mut RootNode, wrapper: &KmClassWrapper) {
	let companion = wrapper.get_companion(root);
	if let Some(companion) = companion {
		let field = companion.field;
		let cls = companion.cls;
		if !root.arenas.fields[field].contains_a_flag(AFlag::DONT_RENAME) {
			let rename_reason =
				RenameReasonAttr::for_node(&mut root.arenas.fields[field].notification_attr_node.line_attr_node.attr_node);
			rename_reason.get().append(&JStr::from(METADATA_REASON));
			FieldNode::rename(root, field, JStr::from(COMPANION_FIELD));
		}
		if !root.arenas.classes[cls].contains_a_flag(AFlag::DONT_RENAME) {
			let rename_reason =
				RenameReasonAttr::for_node(&mut root.arenas.classes[cls].notification_attr_node.line_attr_node.attr_node);
			rename_reason.get().append(&JStr::from(METADATA_REASON));
			ClassNode::rename(root, cls, JStr::from(COMPANION_CLASS));
		}

		if companion.hide {
			root.arenas.fields[field].add_a_flag(AFlag::DONT_GENERATE);
			root.arenas.classes[cls].add_a_flag(AFlag::DONT_GENERATE);
			root.arenas.classes[cls].add_a_flag(AFlag::DONT_INLINE);
		}
	}
}

fn fix_data_class(root: &mut RootNode, wrapper: &KmClassWrapper) {
	let is_data = wrapper.is_data_class();
	let cls = wrapper.cls;
	let access_flags = ClassNode::get_access_flags(root, cls);
	if is_data != access_flags.is_data() {
		let new_flags =
			if is_data { access_flags.add(access_flags::DATA) } else { access_flags.remove(access_flags::DATA) };
		ClassNode::set_access_flags(root, cls, new_flags);
	}
}

fn rename_to_string(cx: &mut Ctx<'_>, wrapper: &KmClassWrapper) {
	let to_string = wrapper.parse_to_string(cx);
	if let Some(to_string) = to_string {
		let root: &mut RootNode = cx.root;
		let cls = to_string.cls;
		if let Some(alias) = &to_string.cls_alias {
			if name_mapper::is_valid_identifier(alias) && !root.arenas.classes[cls].contains_a_flag(AFlag::DONT_RENAME) {
				let rename_reason =
					RenameReasonAttr::for_node(&mut root.arenas.classes[cls].notification_attr_node.line_attr_node.attr_node);
				rename_reason.get().append(&JStr::from(TO_STRING_REASON));
				ClassNode::rename(root, cls, alias.clone());
			}
		}

		for f in to_string.fields {
			if name_mapper::is_valid_identifier(&f.alias) && !root.arenas.fields[f.field].contains_a_flag(AFlag::DONT_RENAME)
			{
				let rename_reason = RenameReasonAttr::for_node(
					&mut root.arenas.fields[f.field].notification_attr_node.line_attr_node.attr_node,
				);
				rename_reason.get().append(&JStr::from(TO_STRING_REASON));
				FieldNode::rename(root, f.field, f.alias);
			}
		}
	}
}

fn rename_getters(cx: &mut Ctx<'_>, wrapper: &KmClassWrapper) {
	let getters = wrapper.get_getters(cx);
	let root: &mut RootNode = cx.root;
	for g in getters {
		if !root.arenas.methods[g.mth].contains_a_flag(AFlag::DONT_RENAME) {
			let rename_reason =
				RenameReasonAttr::for_node(&mut root.arenas.methods[g.mth].notification_attr_node.line_attr_node.attr_node);
			rename_reason.get().append(&JStr::from(GETTER_REASON));
			MethodNode::rename(root, g.mth, g.alias);
		}
	}
}

impl JadxPass for KotlinMetadataDecompilePass {
	/// Kotlin `override fun getInfo(): JadxPassInfo = OrderedJadxPassInfo(..).before("CodeRenameVisitor")`.
	fn get_info(&self) -> Shared<dyn JadxPassInfo> {
		let mut info = OrderedJadxPassInfo::new_string_string(
			JStr::from("KotlinMetadataDecompile"),
			JStr::from("Use kotlin.Metadata annotation perform various renames"),
		);
		info.before(JStr::from("CodeRenameVisitor"));
		Shared::new(info).upcast(|a| a as _)
	}

	/// `JadxDecompilePass.getPassType()` default: `TYPE`.
	fn get_pass_type(&self) -> JadxPassType {
		jadx_decompile_pass::TYPE.clone()
	}

	fn as_decompile_pass(&self, this: &Shared<dyn JadxPass>) -> Option<Shared<dyn JadxDecompilePass>> {
		this.downcast::<Self>(not_any).map(|s| s.upcast(|a| a as _))
	}
}

impl JadxDecompilePass for KotlinMetadataDecompilePass {
	/// Kotlin `override fun init(root: RootNode) {}`.
	fn init(&mut self, _root: &mut RootNode) {}

	fn visit_class_node(&mut self, cx: &mut Ctx<'_>, cls: ClassId) -> bool {
		self.visit(cx, cls)
	}

	/// Kotlin `override fun visit(mth: MethodNode?) { /* no op */ }`.
	fn visit_method_node(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId) {
		/* no op */
	}
}

/// `Shared::downcast` type-checks with the recorded type id and never calls its `as_any`
/// argument; `dyn JadxPass` has no `Any` supertrait to coerce through.
fn not_any<'a>(_: &'a (dyn JadxPass + 'static)) -> &'a dyn Any {
	unreachable!("Shared::downcast does not call as_any")
}
