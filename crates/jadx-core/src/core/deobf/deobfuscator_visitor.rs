// Ported from jadx-core/src/main/java/jadx/core/deobf/DeobfuscatorVisitor.java

use crate::api::deobf::i_alias_provider::IAliasProvider;
use crate::api::deobf::i_rename_condition::IRenameCondition;
use crate::core::deobf::deobf_presets;
use crate::core::deobf::deobf_presets::DeobfPresets;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::package_node::PackageNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, FieldId, MethodId, PackageId, Shared};
use crate::java::{JResult, JStr};

/// Java:
/// ```java
/// public class DeobfuscatorVisitor extends AbstractVisitor
/// ```
///
/// Value class (TYPES.tsv scope `value`, identity equality): no fields, no `PartialEq`. The
/// `AbstractVisitor` defaults (`visit(ClassNode)` returns `true`, `visit(MethodNode)` no-op) are
/// spelled out in the `IDexTreeVisitor` impl below with AbstractVisitor's exact bodies. Java has
/// no explicit constructor, so the implicit default constructor is `new()`.
pub struct DeobfuscatorVisitor;

impl DeobfuscatorVisitor {
	/// Implicit default constructor.
	pub fn new() -> DeobfuscatorVisitor {
		DeobfuscatorVisitor
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for DeobfuscatorVisitor {
	fn default() -> Self {
		Self::new()
	}
}

/// Java `public static void process(RootNode root, IRenameCondition renameCondition, IAliasProvider aliasProvider)`.
///
/// The Java `for (PackageNode pkg : root.getPackages())` loop and the class/field/method loops are
/// over live lists; the renames here (`rename(alias, false)`, `rename(alias)`) never add or remove
/// entries of those lists, so each loop iterates a snapshot of the same IDs. Java's `cls.getFields()`
/// and `cls.getMethods()` are read after the class rename, as in Java.
pub fn process(
	root: &mut RootNode,
	rename_condition: &Shared<dyn IRenameCondition>,
	alias_provider: &Shared<dyn IAliasProvider>,
) {
	let mut pkg_updated = false;
	let packages: Vec<PackageId> = root.get_packages().to_vec();
	for pkg in packages {
		if rename_condition.get().should_rename_package_node(root, pkg) {
			let alias: JStr = alias_provider.get().for_package(root, pkg);
			// JAVA: if (alias != null) -- IAliasProvider.forPackage returns JStr here, but Java's
			// null ("no alias") is a real value: needs Option<JStr> (guide rule 3, overrides.tsv).
			todo!(
				"DeobfuscatorVisitor.java:39: IAliasProvider.forPackage returns JStr; Java `alias != null` \
				 needs Option<JStr> (nullable String from DeobfPresets/alias providers)"
			);
			PackageNode::rename_string_boolean(root, pkg, &alias, false);
			pkg_updated = true;
		}
	}
	if pkg_updated {
		root.run_packages_update();
	}

	let classes: Vec<ClassId> = root.get_classes().to_vec();
	for cls in classes {
		if rename_condition.get().should_rename_class_node(root, cls) {
			let cls_alias: JStr = alias_provider.get().for_class(root, cls);
			// JAVA: if (clsAlias != null) -- same nullable-String gap as forPackage (line 39).
			todo!(
				"DeobfuscatorVisitor.java:52: IAliasProvider.forClass returns JStr; Java `clsAlias != null` \
				 needs Option<JStr> (nullable String from DeobfPresets/alias providers)"
			);
			ClassNode::rename(root, cls, cls_alias);
		}
		let fields: Vec<FieldId> = ClassNode::get_fields(root, cls).to_vec();
		for fld in fields {
			if rename_condition.get().should_rename_field_node(root, fld) {
				let fld_alias: JStr = alias_provider.get().for_field(root, fld);
				// JAVA: if (fldAlias != null) -- same nullable-String gap as forPackage (line 39).
				todo!(
					"DeobfuscatorVisitor.java:59: IAliasProvider.forField returns JStr; Java `fldAlias != null` \
					 needs Option<JStr> (nullable String from DeobfPresets/alias providers)"
				);
				FieldNode::rename(root, fld, fld_alias);
			}
		}
		let methods: Vec<MethodId> = ClassNode::get_methods(root, cls).to_vec();
		for mth in methods {
			if rename_condition.get().should_rename_method_node(root, mth) {
				let mth_alias: JStr = alias_provider.get().for_method(root, mth);
				// JAVA: if (mthAlias != null) -- same nullable-String gap as forPackage (line 39).
				todo!(
					"DeobfuscatorVisitor.java:67: IAliasProvider.forMethod returns JStr; Java `mthAlias != null` \
					 needs Option<JStr> (nullable String from DeobfPresets/alias providers)"
				);
				MethodNode::rename(root, mth, mth_alias);
			}
		}
	}
}

impl IDexTreeVisitor for DeobfuscatorVisitor {
	/// Java `@Override public String getName() { return "DeobfuscatorVisitor"; }`.
	fn get_name(&self) -> JStr {
		JStr::from("DeobfuscatorVisitor")
	}

	/// Java `@Override public void init(RootNode root) throws JadxException`.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		// JAVA: JadxArgs args = root.getArgs(); -- re-read from root after each mutation (apply renames
		// root), same JadxArgs object and values.
		if !root.get_args().is_deobfuscation_on() {
			return Ok(());
		}
		let mut mapping: DeobfPresets = deobf_presets::build(root);
		if root.get_args().get_generated_renames_mapping_file_mode().should_read() {
			if mapping.load() {
				mapping.apply(root);
			}
		}
		let alias_provider: Shared<dyn IAliasProvider> = root.get_args().get_alias_provider();
		let rename_condition: Shared<dyn IRenameCondition> = root.get_args().get_rename_condition();
		mapping.init_indexes(&alias_provider);
		process(root, &rename_condition, &alias_provider);
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation, `return true`.
	fn visit_class_node(&mut self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		// no op implementation
		Ok(true)
	}

	/// Inherited `AbstractVisitor.visit(MethodNode)`: no op implementation.
	fn visit_method_node(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId) -> JResult<()> {
		// no op implementation
		Ok(())
	}
}
