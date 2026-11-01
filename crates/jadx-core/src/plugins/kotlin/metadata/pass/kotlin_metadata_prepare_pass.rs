// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/pass/KotlinMetadataPreparePass.kt

use std::any::Any;

use crate::api::plugins::pass::impl_::ordered_jadx_pass_info::OrderedJadxPassInfo;
use crate::api::plugins::pass::jadx_pass::JadxPass;
use crate::api::plugins::pass::jadx_pass_info::JadxPassInfo;
use crate::api::plugins::pass::types::jadx_pass_type::JadxPassType;
use crate::api::plugins::pass::types::jadx_prepare_pass::{self, JadxPreparePass};
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::api::data::i_rename_node::IRenameNode;
use crate::core::dex::nodes::package_node::PackageNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::{ClassId, Shared};
use crate::java::JStr;
use crate::plugins::kotlin::metadata::kotlin_metadata_options::KotlinMetadataOptions;
use crate::plugins::kotlin::metadata::utils::kotlin_metadata_utils;

/// Kotlin `class KotlinMetadataPreparePass(private val options: KotlinMetadataOptions) : JadxPreparePass`.
pub struct KotlinMetadataPreparePass {
	options: Shared<KotlinMetadataOptions>,
}

impl KotlinMetadataPreparePass {
	pub fn new(options: Shared<KotlinMetadataOptions>) -> KotlinMetadataPreparePass {
		KotlinMetadataPreparePass { options }
	}
}

impl JadxPass for KotlinMetadataPreparePass {
	/// Kotlin `override fun getInfo(): JadxPassInfo = OrderedJadxPassInfo(..).before("RenameVisitor")`.
	fn get_info(&self) -> Shared<dyn JadxPassInfo> {
		let mut info = OrderedJadxPassInfo::new_string_string(
			JStr::from("KotlinMetadataPrepare"),
			JStr::from("Use kotlin.Metadata annotation to rename class & package"),
		);
		info.before(JStr::from("RenameVisitor"));
		Shared::new(info).upcast(|a| a as _)
	}

	/// `JadxPreparePass.getPassType()` default: `TYPE`.
	fn get_pass_type(&self) -> JadxPassType {
		jadx_prepare_pass::TYPE.clone()
	}

	fn as_prepare_pass(&self, this: &Shared<dyn JadxPass>) -> Option<Shared<dyn JadxPreparePass>> {
		this.downcast::<Self>(not_any).map(|s| s.upcast(|a| a as _))
	}
}

impl JadxPreparePass for KotlinMetadataPreparePass {
	/// Kotlin `override fun init(root: RootNode)`.
	fn init(&mut self, root: &mut RootNode) {
		if self.options.get_ref().is_class_alias() {
			// JAVA: for (cls in root.classes); renames do not change the class list.
			let classes: Vec<ClassId> = root.get_classes().to_vec();
			for cls in classes {
				if root.arenas.classes[cls].contains_a_flag(AFlag::DONT_RENAME) {
					continue;
				}

				// rename class & package
				let kotlin_cls = kotlin_metadata_utils::get_alias(root, cls);
				if let Some(kotlin_cls) = kotlin_cls {
					ClassNode::rename(root, cls, kotlin_cls.name.clone());
					let pkg = ClassNode::get_package_node(root, cls);
					PackageNode::rename_string(root, pkg, kotlin_cls.pkg.clone());
				}
			}
		}
	}
}

/// `Shared::downcast` type-checks with the recorded type id and never calls its `as_any`
/// argument; `dyn JadxPass` has no `Any` supertrait to coerce through.
fn not_any<'a>(_: &'a (dyn JadxPass + 'static)) -> &'a dyn Any {
	unreachable!("Shared::downcast does not call as_any")
}
