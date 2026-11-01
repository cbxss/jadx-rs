// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/pass/KotlinMetadataDecompilePass.kt

use std::any::Any;
use std::sync::LazyLock;

use jadx_core::api::plugins::pass::impl_::ordered_jadx_pass_info::OrderedJadxPassInfo;
use jadx_core::api::plugins::pass::jadx_pass::JadxPass;
use jadx_core::api::plugins::pass::jadx_pass_info::JadxPassInfo;
use jadx_core::api::plugins::pass::types::jadx_decompile_pass::{self, JadxDecompilePass};
use jadx_core::api::plugins::pass::types::jadx_pass_type::JadxPassType;
use jadx_core::core::deobf::name_mapper;
use jadx_core::core::dex::attributes::a_flag::AFlag;
use jadx_core::core::dex::attributes::i_attribute_node::IAttributeNode;
use jadx_core::core::dex::attributes::nodes::rename_reason_attr::RenameReasonAttr;
use jadx_core::core::dex::info::access_info::AccessInfo;
use jadx_core::core::dex::instructions::args::register_arg::RegisterArg;
use jadx_core::core::dex::nodes::class_node::ClassNode;
use jadx_core::core::dex::nodes::field_node::FieldNode;
use jadx_core::core::dex::nodes::method_node::MethodNode;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::ir::context::Ctx;
use jadx_core::ir::{ClassId, MethodId, Shared};
use jadx_input_api::api::plugins::input::data::access_flags;
use jadx_java::java::JStr;

use crate::plugins::kotlin::metadata::kotlin_metadata_options::KotlinMetadataOptions;
use crate::plugins::kotlin::metadata::model::kotlin_rename_results::{
	CompanionRename, FieldRename, MethodArgRename, MethodRename, ToStringRename,
};
use crate::plugins::kotlin::metadata::utils::km_class_wrapper::KmClassWrapper;

/// Kotlin `class KotlinMetadataDecompilePass(private val options: KotlinMetadataOptions) : JadxDecompilePass`.
pub struct KotlinMetadataDecompilePass {
	/// Kotlin `private val options: KotlinMetadataOptions`. `KotlinMetadataPlugin` hands the same
	/// object to both passes and registers it with the plugin context, so it is a `Shared` handle,
	/// read through short-lived shared guards (none held across a call).
	options: Shared<KotlinMetadataOptions>,
}

impl KotlinMetadataDecompilePass {
	/// Kotlin primary constructor.
	pub fn new(options: Shared<KotlinMetadataOptions>) -> KotlinMetadataDecompilePass {
		KotlinMetadataDecompilePass { options }
	}

	/// Body of Kotlin `override fun visit(cls: ClassNode): Boolean`; the trait method delegates
	/// here so the recursive `::visit` reference names this function.
	fn visit(&self, cx: &mut Ctx<'_>, cls: ClassId) -> bool {
		// JAVA: cls.innerClasses.forEach(::visit) — renames never change `innerClasses`, so a copy
		// iterates the same elements as Java's live `ArrayList.forEach`.
		let inner_classes: Vec<ClassId> = ClassNode::get_inner_classes(cx.root, cls).to_vec();
		for inner in inner_classes {
			self.visit(cx, inner);
		}

		// JAVA: `val wrapper = cls.getWrapper() ?: return false`
		let Some(wrapper) = KmClassWrapper::get_wrapper(cx.root, cls) else {
			return false;
		};
		if self.options.get_ref().is_method_args() {
			self.rename_method_args(cx, &wrapper);
		}
		if self.options.get_ref().is_fields() {
			self.rename_fields(cx, &wrapper);
		}
		if self.options.get_ref().is_companion() {
			self.rename_companion(cx, &wrapper);
		}
		if self.options.get_ref().is_data_class() {
			self.fix_data_class(cx, &wrapper);
		}
		if self.options.get_ref().is_to_string() {
			self.rename_to_string(cx, &wrapper);
		}
		if self.options.get_ref().is_getters() {
			self.rename_getters(cx, &wrapper);
		}

		false
	}

	fn rename_method_args(&self, cx: &mut Ctx<'_>, wrapper: &KmClassWrapper) {
		let args = wrapper.get_method_args(cx);
		// JAVA: args.forEach { (_, list) -> list.forEach { (rArg, alias) -> .. } }
		for (_, list) in args.iter() {
			for MethodArgRename { r_arg, alias } in list.iter() {
				assert!(
					cx.body_of(r_arg.mth).epoch == r_arg.epoch,
					"stale BodyRef<ArgId> in MethodArgRename.rArg"
				);
				// TODO: comment not being added?
				RenameReasonAttr::for_node(&mut cx.body_of_mut(r_arg.mth).args[r_arg.id].typed.attr_node)
					.get()
					.append(&METADATA_REASON);
				// JAVA: `rArg.name = alias` -> Kotlin property setter `RegisterArg.setName(String)`,
				// run in the context of the method owning the arg.
				let mut mcx = cx.for_mth(r_arg.mth);
				RegisterArg::set_name(&mut mcx, r_arg.id, Some(alias.clone()));
			}
		}
	}

	fn rename_fields(&self, cx: &mut Ctx<'_>, wrapper: &KmClassWrapper) {
		let fields = wrapper.get_fields(cx.root);
		for FieldRename { field, alias } in fields.iter() {
			let field = *field;
			// JAVA: `AFlag.DONT_RENAME !in field` -> `!field.contains(AFlag)` (PORTING.md 19k)
			if !cx.root.arenas.fields[field].contains_a_flag(AFlag::DONT_RENAME) {
				RenameReasonAttr::for_node(
					&mut cx.root.arenas.fields[field].notification_attr_node.line_attr_node.attr_node,
				)
				.get()
				.append(&METADATA_REASON);
				FieldNode::rename(cx.root, field, alias.clone());
			}
		}
	}

	fn rename_companion(&self, cx: &mut Ctx<'_>, wrapper: &KmClassWrapper) {
		let companion = wrapper.get_companion(cx.root);
		// JAVA: `companion?.run { .. }` -> receiver evaluated once (PORTING.md 19i)
		if let Some(CompanionRename { field, cls, hide }) = companion {
			if !cx.root.arenas.fields[field].contains_a_flag(AFlag::DONT_RENAME) {
				RenameReasonAttr::for_node(
					&mut cx.root.arenas.fields[field].notification_attr_node.line_attr_node.attr_node,
				)
				.get()
				.append(&METADATA_REASON);
				FieldNode::rename(cx.root, field, COMPANION_FIELD.clone());
			}
			if !cx.root.arenas.classes[cls].contains_a_flag(AFlag::DONT_RENAME) {
				RenameReasonAttr::for_node(
					&mut cx.root.arenas.classes[cls].notification_attr_node.line_attr_node.attr_node,
				)
				.get()
				.append(&METADATA_REASON);
				ClassNode::rename(cx.root, cls, COMPANION_CLASS.clone());
			}

			if hide {
				cx.root.arenas.fields[field].add_a_flag(AFlag::DONT_GENERATE);
				cx.root.arenas.classes[cls].add_a_flag(AFlag::DONT_GENERATE);
				cx.root.arenas.classes[cls].add_a_flag(AFlag::DONT_INLINE);
			}
		}
	}

	fn fix_data_class(&self, cx: &mut Ctx<'_>, wrapper: &KmClassWrapper) {
		let is_data = wrapper.is_data_class();
		// JAVA: `wrapper.cls.run { .. }`: `accessFlags` is the ClassNode property (getter, then
		// setter). Inside `accessFlags.run { .. }` the name `isData` still resolves to the local
		// `val` (locals win over implicit-receiver members); only `add` / `remove` are AccessInfo's.
		let cls: ClassId = wrapper.get_cls();
		if is_data != ClassNode::get_access_flags(cx.root, cls).is_data() {
			let access_flags: AccessInfo = ClassNode::get_access_flags(cx.root, cls);
			let new_flags: AccessInfo = if is_data {
				access_flags.add(access_flags::DATA)
			} else {
				access_flags.remove(access_flags::DATA)
			};
			ClassNode::set_access_flags(cx.root, cls, new_flags);
		}
	}

	fn rename_to_string(&self, cx: &mut Ctx<'_>, wrapper: &KmClassWrapper) {
		let to_string = wrapper.parse_to_string(cx);
		// JAVA: `toString?.run { .. }`
		if let Some(ToStringRename { cls, cls_alias, fields }) = to_string {
			// JAVA: `clsAlias?.let { alias -> .. }`
			if let Some(alias) = cls_alias {
				if name_mapper::is_valid_identifier(&alias)
					&& !cx.root.arenas.classes[cls].contains_a_flag(AFlag::DONT_RENAME)
				{
					RenameReasonAttr::for_node(
						&mut cx.root.arenas.classes[cls].notification_attr_node.line_attr_node.attr_node,
					)
					.get()
					.append(&TO_STRING_REASON);
					ClassNode::rename(cx.root, cls, alias);
				}
			}

			for FieldRename { field, alias } in fields {
				if name_mapper::is_valid_identifier(&alias)
					&& !cx.root.arenas.fields[field].contains_a_flag(AFlag::DONT_RENAME)
				{
					RenameReasonAttr::for_node(
						&mut cx.root.arenas.fields[field].notification_attr_node.line_attr_node.attr_node,
					)
					.get()
					.append(&TO_STRING_REASON);
					FieldNode::rename(cx.root, field, alias);
				}
			}
		}
	}

	fn rename_getters(&self, cx: &mut Ctx<'_>, wrapper: &KmClassWrapper) {
		let getters = wrapper.get_getters(cx);
		for MethodRename { mth, alias } in getters.iter() {
			let mth: MethodId = *mth;
			if !cx.root.arenas.methods[mth].contains_a_flag(AFlag::DONT_RENAME) {
				RenameReasonAttr::for_node(
					&mut cx.root.arenas.methods[mth].notification_attr_node.line_attr_node.attr_node,
				)
				.get()
				.append(&GETTER_REASON);
				MethodNode::rename(cx.root, mth, alias.clone());
			}
		}
	}
}

impl JadxPass for KotlinMetadataDecompilePass {
	/// Kotlin `override fun getInfo(): JadxPassInfo = OrderedJadxPassInfo(..).before("CodeRenameVisitor")`:
	/// a new object on every call.
	fn get_info(&self) -> Shared<dyn JadxPassInfo> {
		let mut info = OrderedJadxPassInfo::new_string_string(
			JStr::from("KotlinMetadataDecompile"),
			JStr::from("Use kotlin.Metadata annotation perform various renames"),
		);
		info.before(JStr::from("CodeRenameVisitor"));
		Shared::new(info).upcast(|a| a as _)
	}

	/// Java default `JadxDecompilePass.getPassType()`: `return TYPE;`.
	fn get_pass_type(&self) -> JadxPassType {
		jadx_decompile_pass::TYPE.clone()
	}

	/// Java cast `(JadxDecompilePass) p` (`RootNode.mergePasses`).
	fn as_decompile_pass(&self, this: &Shared<dyn JadxPass>) -> Option<Shared<dyn JadxDecompilePass>> {
		this.downcast::<KotlinMetadataDecompilePass>(pass_as_any).map(|s| s.upcast(|a| a as _))
	}
}

/// `Shared::downcast` never calls its `as_any` argument (the type is recorded at `new`);
/// `JadxPass` has no `Any` supertrait to coerce through.
fn pass_as_any<'a>(_: &'a (dyn JadxPass + 'static)) -> &'a dyn Any {
	unreachable!("Shared::downcast never calls as_any")
}

impl JadxDecompilePass for KotlinMetadataDecompilePass {
	/// Kotlin `override fun init(root: RootNode) {}`.
	fn init(&mut self, root: &mut RootNode) {}

	/// Kotlin `override fun visit(cls: ClassNode): Boolean`.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> bool {
		self.visit(cx, cls)
	}

	/// Kotlin `override fun visit(mth: MethodNode?)`.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) {
		/* no op */
	}
}

// JAVA: companion object `private const val` Strings -> private `LazyLock<JStr>` statics
// (PORTING.md 19c; a Rust impl block cannot hold a `static`).
static METADATA_REASON: LazyLock<JStr> = LazyLock::new(|| JStr::from("from kotlin metadata"));
static COMPANION_FIELD: LazyLock<JStr> = LazyLock::new(|| JStr::from("INSTANCE"));
static COMPANION_CLASS: LazyLock<JStr> = LazyLock::new(|| JStr::from("Companion"));
static TO_STRING_REASON: LazyLock<JStr> = LazyLock::new(|| JStr::from("from toString"));
static GETTER_REASON: LazyLock<JStr> = LazyLock::new(|| JStr::from("from getter"));
