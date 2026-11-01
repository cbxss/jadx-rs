// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/utils/KmClassWrapper.kt

use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::ir::{ClassId, Ctx, MethodId};
use jadx_java::java::util::LinkedHashMap;

use crate::ext::kotlin_metadata::km::KmClass;
use crate::ext::kotlin_metadata::kotlin_class_metadata::KotlinClassMetadata;
use crate::plugins::kotlin::metadata::model::kotlin_rename_results::{
	CompanionRename, FieldRename, MethodArgRename, MethodRename, ToStringRename,
};
use crate::plugins::kotlin::metadata::utils::kotlin_metadata_ext::get_kotlin_class_metadata;
use crate::plugins::kotlin::metadata::utils::{kotlin_metadata_utils, kotlin_utils};

// don't expose kotlinx.metadata.* types ?
// JAVA: `class KmClassWrapper private constructor(val cls: ClassNode, private val kmCls: KmClass)`
// -> fields in primary-constructor order (PORTING.md 19b); the private constructor -> private `new`.
pub struct KmClassWrapper {
	cls: ClassId,
	km_cls: KmClass,
}

impl KmClassWrapper {
	fn new(cls: ClassId, km_cls: KmClass) -> KmClassWrapper {
		KmClassWrapper { cls, km_cls }
	}

	// JAVA: public `val cls` -> JVM accessor `getCls()` outside the file (19b).
	pub fn get_cls(&self) -> ClassId {
		self.cls
	}

	// JAVA: `KotlinMetadataUtils.mapMethodArgs(cls, kmCls)`: `Map<MethodNode, List<MethodArgRename>>`
	// built by `buildMap` -> LinkedHashMap (19k); reads `argRegs` of method bodies -> takes `cx`.
	pub fn get_method_args(&self, cx: &mut Ctx<'_>) -> LinkedHashMap<MethodId, Vec<MethodArgRename>> {
		kotlin_metadata_utils::map_method_args(cx, self.cls, &self.km_cls)
	}

	// JAVA: `KotlinMetadataUtils.mapFields(cls, kmCls)` (root data only).
	pub fn get_fields(&self, root: &RootNode) -> Vec<FieldRename> {
		kotlin_metadata_utils::map_fields(root, self.cls, &self.km_cls)
	}

	// JAVA: `KotlinMetadataUtils.mapCompanion(cls, kmCls)` (root data only).
	pub fn get_companion(&self, root: &RootNode) -> Option<CompanionRename> {
		kotlin_metadata_utils::map_companion(root, self.cls, &self.km_cls)
	}

	pub fn is_data_class(&self) -> bool {
		self.km_cls.is_data()
	}

	// does not require metadata, may be useful for plain java ?
	// JAVA: `KotlinUtils.parseToString(cls)` -> ToStringParser reads the method's instructions -> `cx`.
	pub fn parse_to_string(&self, cx: &mut Ctx<'_>) -> Option<ToStringRename> {
		kotlin_utils::parse_to_string(cx, self.cls)
	}

	// does not require metadata, may be useful for plain java ?
	// JAVA: `KotlinUtils.findGetters(cls)` -> reads `insnsCount` / `sVars` of method bodies -> `cx`.
	pub fn get_getters(&self, cx: &mut Ctx<'_>) -> Vec<MethodRename> {
		kotlin_utils::find_getters(cx, self.cls)
	}

	// JAVA: `companion object { fun ClassNode.getWrapper(): KmClassWrapper? }` -> extension in a
	// companion = associated fn with the receiver first (19m).
	pub fn get_wrapper(root: &RootNode, cls: ClassId) -> Option<KmClassWrapper> {
		let metadata = get_kotlin_class_metadata(root, cls);
		// JAVA: `(metadata as? KotlinClassMetadata.Class)?.kmClass ?: return null`
		let km_cls = match metadata {
			Some(KotlinClassMetadata::Class(class_metadata)) => class_metadata.km_class,
			_ => return None,
		};
		Some(KmClassWrapper::new(cls, km_cls))
	}
}
