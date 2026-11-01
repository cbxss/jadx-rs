// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/utils/KmClassWrapper.kt

use crate::core::dex::nodes::root_node::RootNode;
use crate::ext::kotlin_metadata_jvm::{KmClass, KotlinClassMetadata};
use crate::ir::context::Ctx;
use crate::ir::{ClassId, MethodId};
use crate::plugins::kotlin::metadata::model::kotlin_rename_results::{
	CompanionRename, FieldRename, MethodArgRename, MethodRename, ToStringRename,
};
use crate::plugins::kotlin::metadata::utils::kotlin_metadata_ext::get_kotlin_class_metadata;
use crate::plugins::kotlin::metadata::utils::{kotlin_metadata_utils, kotlin_utils};

// don't expose kotlinx.metadata.* types ?
/// Kotlin `class KmClassWrapper private constructor(val cls: ClassNode, private val kmCls: KmClass)`.
pub struct KmClassWrapper {
	pub cls: ClassId,
	km_cls: KmClass,
}

impl KmClassWrapper {
	pub fn get_method_args(&self, cx: &Ctx<'_>) -> Vec<(MethodId, Vec<MethodArgRename>)> {
		kotlin_metadata_utils::map_method_args(cx, self.cls, &self.km_cls)
	}

	pub fn get_fields(&self, root: &RootNode) -> Vec<FieldRename> {
		kotlin_metadata_utils::map_fields(root, self.cls, &self.km_cls)
	}

	pub fn get_companion(&self, root: &RootNode) -> Option<CompanionRename> {
		kotlin_metadata_utils::map_companion(root, self.cls, &self.km_cls)
	}

	pub fn is_data_class(&self) -> bool {
		self.km_cls.is_data()
	}

	// does not require metadata, may be useful for plain java ?
	pub fn parse_to_string(&self, cx: &mut Ctx<'_>) -> Option<ToStringRename> {
		kotlin_utils::parse_to_string(cx, self.cls)
	}

	// does not require metadata, may be useful for plain java ?
	pub fn get_getters(&self, cx: &Ctx<'_>) -> Vec<MethodRename> {
		kotlin_utils::find_getters(cx, self.cls)
	}
}

/// Kotlin `companion object { fun ClassNode.getWrapper(): KmClassWrapper? }`.
pub fn get_wrapper(root: &RootNode, cls: ClassId) -> Option<KmClassWrapper> {
	let metadata = get_kotlin_class_metadata(root, cls);
	let km_cls = match metadata {
		Some(KotlinClassMetadata::Class { km_class }) => km_class,
		_ => return None,
	};
	Some(KmClassWrapper { cls, km_cls })
}
