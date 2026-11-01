// Ported from jadx-plugins/jadx-kotlin-source-debug-extension/src/main/kotlin/jadx/plugins/kotlin/smap/pass/KotlinSourceDebugExtensionPass.kt

use jadx_core::api::data::i_rename_node::IRenameNode;
use jadx_core::api::plugins::pass::impl_::ordered_jadx_pass_info::OrderedJadxPassInfo;
use jadx_core::api::plugins::pass::jadx_pass::JadxPass;
use jadx_core::api::plugins::pass::jadx_pass_info::JadxPassInfo;
use jadx_core::api::plugins::pass::types::jadx_pass_type::JadxPassType;
use jadx_core::api::plugins::pass::types::jadx_prepare_pass::{JadxPreparePass, TYPE};
use jadx_core::core::dex::attributes::a_flag::AFlag;
use jadx_core::core::dex::attributes::i_attribute_node::IAttributeNode;
use jadx_core::core::dex::nodes::class_node::ClassNode;
use jadx_core::core::dex::nodes::package_node::PackageNode;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::ir::{ClassId, Shared};
use jadx_java::java::JStr;

use crate::plugins::kotlin::smap::kotlin_smap_options::KotlinSmapOptions;
use crate::plugins::kotlin::smap::utils::kotlin_smap_utils;

/// Kotlin `class KotlinSourceDebugExtensionPass(private val options: KotlinSmapOptions) : JadxPreparePass`.
pub struct KotlinSourceDebugExtensionPass {
	// JAVA: `private val options: KotlinSmapOptions`: the same options object the plugin registers
	// with the plugin context (its setters run when options are applied), so it is a shared handle
	// like `DexInputPlugin.options`.
	options: Shared<KotlinSmapOptions>,
}

impl KotlinSourceDebugExtensionPass {
	/// Kotlin primary constructor.
	pub fn new(options: Shared<KotlinSmapOptions>) -> KotlinSourceDebugExtensionPass {
		KotlinSourceDebugExtensionPass { options }
	}
}

impl JadxPass for KotlinSourceDebugExtensionPass {
	/// Kotlin `override fun getInfo(): JadxPassInfo = OrderedJadxPassInfo(..).before("RenameVisitor")`.
	// JAVA: expression body, so a new info object on every call, wrapped in a fresh handle.
	fn get_info(&self) -> Shared<dyn JadxPassInfo> {
		let mut info = OrderedJadxPassInfo::new_string_string(
			JStr::from("SourceDebugExtensionPrepare"),
			JStr::from("Use kotlin.jvm.internal.SourceDebugExtension annotation to rename class & package"),
		);
		info.before(JStr::from("RenameVisitor"));
		Shared::new(info).upcast(|a| a as _)
	}

	/// Java default `JadxPreparePass.getPassType()`: `return TYPE;`.
	fn get_pass_type(&self) -> JadxPassType {
		TYPE.clone()
	}

	/// Java cast `(JadxPreparePass) p` (`RootNode.mergePasses`).
	// JAVA: the `_as_any` closure of `Shared::downcast` is never called (the type check uses the
	// type recorded at `Shared::new`), and `dyn JadxPass` has no `Any` supertrait to coerce to,
	// so a dummy `&()` stands in.
	fn as_prepare_pass(&self, this: &Shared<dyn JadxPass>) -> Option<Shared<dyn JadxPreparePass>> {
		this.downcast::<KotlinSourceDebugExtensionPass>(|_| &()).map(|s| s.upcast(|a| a as _))
	}
}

impl JadxPreparePass for KotlinSourceDebugExtensionPass {
	/// Kotlin `override fun init(root: RootNode)`.
	fn init(&mut self, root: &mut RootNode) {
		// JAVA: `options.isClassAliasSourceDbg` -> JVM accessor `isClassAliasSourceDbg()` (PORTING.md 19b).
		if self.options.get_ref().is_class_alias_source_dbg() {
			// JAVA: `for (cls in root.classes)`: renaming a class or package does not add or remove
			// classes, so iterating a snapshot of the IDs matches the live-list iteration.
			let classes: Vec<ClassId> = root.get_classes().to_vec();
			for cls in classes {
				if root.arenas.classes[cls].contains_a_flag(AFlag::DONT_RENAME) {
					continue;
				}

				// rename class & package
				// JAVA: `KotlinSmapUtils.getClassAlias(cls)` (object member, overloaded with the private
				// `getClassAlias(cls, annotation: SMAP)`) -> `get_class_alias_class_node` (PORTING.md 19c, 19m).
				let kotlin_cls = kotlin_smap_utils::get_class_alias_class_node(root, cls);
				if let Some(kotlin_cls) = kotlin_cls {
					ClassNode::rename(root, cls, kotlin_cls.get_name().clone());
					// JAVA: `cls.packageNode` is read after the class rename (a full-name rename
					// may move the class to another package).
					let pkg = ClassNode::get_package_node(root, cls);
					<PackageNode as IRenameNode>::rename_string(root, pkg, kotlin_cls.get_pkg().clone());
				}
			}
		}
	}
}
