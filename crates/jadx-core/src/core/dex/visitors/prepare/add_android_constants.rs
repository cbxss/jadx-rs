// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/prepare/AddAndroidConstants.java

use crate::core::dex::info::class_info;
use crate::core::dex::info::field_info;
use crate::core::dex::instructions::args::arg_type;
use crate::core::dex::nodes::i_field_info_ref::FieldInfoRef;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::utils::android::android_resources_map;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, MethodId};
use crate::java::{JStr, JResult, JavaBoxed};

/// Java `private static final String R_CLS = "android.R";`
const R_CLS: &str = "android.R";
/// Java `private static final String R_INNER_CLS = R_CLS + '$';` (compile-time constant).
const R_INNER_CLS: &str = "android.R$";

/// Java annotation on the class:
/// `@JadxVisitor(name = "AddAndroidConstants", desc = "Insert Android constants from resource mapping file",
/// runBefore = { CollectConstValues.class })`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runBefore = { CollectConstValues.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.prepare.CollectConstValues"),
	];
	JadxVisitor::new(
		JStr::from("AddAndroidConstants"),
		JStr::from("Insert Android constants from resource mapping file"),
	)
		.with_run_before(RUN_BEFORE)
}

/// Java `public class AddAndroidConstants extends AbstractVisitor` (stateless; TYPES.tsv scope
/// `value`, identity equality: no `PartialEq`).
// TODO: move this pass to separate "Android plugin"
pub struct AddAndroidConstants;

crate::java_object!(AddAndroidConstants, "jadx.core.dex.visitors.prepare.AddAndroidConstants");

impl AddAndroidConstants {
	/// Implicit default constructor.
	pub fn new() -> AddAndroidConstants {
		AddAndroidConstants
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for AddAndroidConstants {
	fn default() -> Self {
		Self::new()
	}
}

impl IDexTreeVisitor for AddAndroidConstants {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("AddAndroidConstants")
	}

	/// Java `@Override public void init(RootNode root) throws JadxException`.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		if !root.get_args().is_replace_consts() {
			return Ok(());
		}
		if root.resolve_class_string(&JStr::from(R_CLS)).is_some() {
			// Android R class already loaded
			return Ok(());
		}
		// JAVA: ConstStorage constStorage = root.getConstValues(); is not held across the loop:
		// each iteration calls root-taking functions (ClassInfo.fromName, FieldInfo.from), so the
		// storage is re-fetched from root before the insert.
		// JAVA: AndroidResourcesMap.getMap().forEach((resId, path) -> {...}) — map is static, so
		// it is not borrowed from root.
		for (res_id, path) in android_resources_map::get_map().iter() {
			let sep = path.index_of_char(u16::from(b'/'));
			let cls_name = JStr::from(R_INNER_CLS).concat(&path.substring(0, sep));
			let res_name = path.substring_from(sep.wrapping_add(1));
			let cls = class_info::from_name(root, &cls_name);
			let field = field_info::from(root, cls, res_name, (*arg_type::INT).clone());
			root.get_const_values_mut()
				.add_global_const_field(FieldInfoRef::FieldInfo(field), JavaBoxed::Integer(*res_id));
		}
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
