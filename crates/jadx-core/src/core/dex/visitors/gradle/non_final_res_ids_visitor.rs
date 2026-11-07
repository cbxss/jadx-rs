// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/gradle/NonFinalResIdsVisitor.java

//! Java `public class NonFinalResIdsVisitor extends AbstractVisitor implements IRegionIterativeVisitor`.
//!
//! Value class (TYPES.tsv scope `value`, identity equality). `IRegion` / `SwitchRegion` are
//! `RegionId` with the subclass named by `AbstractRegionKind` (PORTING.md resolved question 2).
//! Switch keys (`List<Object>` in `CaseInfo`) are `SwitchKey` (OWNERSHIP.tsv
//! `SwitchRegion.CaseInfo.keys`); `key instanceof FieldNode` is
//! `SwitchKey::Field(FieldInfoRef::FieldNode(..))`.
//!
//! `gradleInfoStorage`: Java stores a reference to `root.getGradleInfoStorage()` (the object owned
//! by `RootNode`, OWNERSHIP.tsv `RootNode.gradleInfoStorage` owned/value) and mutates it through
//! that alias. A value copy (`Option<GradleInfoStorage>` in OWNERSHIP.tsv) would lose the writes, so
//! the alias is kept as "initialized" state only and every write goes to
//! `root.get_gradle_info_storage_mut()` — the same object Java mutates.

use std::sync::atomic::{AtomicBool, Ordering};

use jadx_input_api::api::plugins::input::data::annotations::annotation_visibility::AnnotationVisibility;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::EncodedVal;
use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;
use jadx_input_api::api::plugins::input::data::attributes::types::annotations_attr::AnnotationsAttr;

use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::code_features_attr::{self, CodeFeature};
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::instructions::switch_insn::SwitchKey;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::i_field_info_ref::FieldInfoRef;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::regions::abstract_region::AbstractRegionKind;
use crate::core::dex::regions::switch_region::SwitchRegion;
use crate::core::dex::visitors::abstract_visitor;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::dex::visitors::regions::depth_region_traversal;
use crate::core::dex::visitors::regions::i_region_iterative_visitor::IRegionIterativeVisitor;
use crate::core::utils::android::android_resources_utils;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, ClassInfoId, FieldInfoId, MethodId, RegionId};
use crate::ir::AttrRef;
use crate::java::{JResult, JStr};

/// Java `@JadxVisitor(name = "NonFinalResIdsVisitor", desc = "Detect usage of android resource
/// constants in cases where constant expressions are required.", runAfter =
/// FixSwitchOverEnum.class)`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { FixSwitchOverEnum.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.FixSwitchOverEnum"),
	];
	JadxVisitor::new(
		JStr::from("NonFinalResIdsVisitor"),
		JStr::from("Detect usage of android resource constants in cases where constant expressions are required."),
	)
		.with_run_after(RUN_AFTER)
}

/// Java `public class NonFinalResIdsVisitor extends AbstractVisitor implements IRegionIterativeVisitor`.
pub struct NonFinalResIdsVisitor {
	/// Java `private boolean nonFinalResIdsFlagRequired = false;` — `AtomicBool`
	/// (`Relaxed`) because the visit methods take `&self` and pass objects are shared across
	/// threads (PORTING.md 18c). `init` does not reset it (field initializer only, as in Java).
	non_final_res_ids_flag_required: AtomicBool,

	/// Java `private GradleInfoStorage gradleInfoStorage;` — `true` once `init` has bound it to
	/// `root.getGradleInfoStorage()` (see module doc). Java's NPE before `init` is
	/// `expect("NPE…")` at the write sites.
	gradle_info_storage: bool,
}

impl NonFinalResIdsVisitor {
	/// Implicit default constructor.
	pub fn new() -> NonFinalResIdsVisitor {
		NonFinalResIdsVisitor { non_final_res_ids_flag_required: AtomicBool::new(false), gradle_info_storage: false }
	}

	/// Java `gradleInfoStorage.setNonFinalResIds(true)` through the alias bound in `init`.
	fn gradle_info_storage_set_non_final_res_ids(&self, root: &mut RootNode, value: bool) {
		if !self.gradle_info_storage {
			panic!("NPE: NonFinalResIdsVisitor.gradleInfoStorage is null (init not called)");
		}
		root.get_gradle_info_storage_mut().set_non_final_res_ids(value);
	}

	/// Java `public void init(RootNode root) throws JadxException`.
	pub fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		let _ = root.get_gradle_info_storage();
		self.gradle_info_storage = true;
		Ok(())
	}

	/// Java `@Override public boolean visit(ClassNode cls) throws JadxException`
	/// (OVERLOADS.tsv: `visit_class_node`).
	pub fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		if self.non_final_res_ids_flag_required.load(Ordering::Relaxed) {
			return Ok(false);
		}
		let annotations_list: Option<AttrRef<AnnotationsAttr>> =
			cx.root.arenas.classes[cls].get::<AnnotationsAttr>(&*jadx_attr_type::ANNOTATION_LIST);
		if self.visit_annotation_list(cx.root, annotations_list) {
			return Ok(false);
		}
		abstract_visitor::visit_class_node(cx, cls)
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`
	/// (OVERLOADS.tsv: `visit_method_node`).
	pub fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		let annotations_list: Option<AttrRef<AnnotationsAttr>> =
			cx.root.arenas.methods[mth].get::<AnnotationsAttr>(&*jadx_attr_type::ANNOTATION_LIST);
		if self.visit_annotation_list(cx.root, annotations_list) {
			self.non_final_res_ids_flag_required.store(true, Ordering::Relaxed);
			return Ok(());
		}

		if self.non_final_res_ids_flag_required.load(Ordering::Relaxed) || !code_features_attr::contains(cx.root, mth, CodeFeature::SWITCH) {
			return Ok(());
		}
		// `&self` visit: the region visitor is implemented for `&NonFinalResIdsVisitor` too (state is
		// in atomic cells), so the same object is passed, as in Java.
		let mut this: &NonFinalResIdsVisitor = self;
		depth_region_traversal::traverse_iterative(cx, mth, &mut this);
		Ok(())
	}

	/// Java `private boolean visitAnnotationList(AnnotationsAttr annotationsList)`.
	fn visit_annotation_list(&self, root: &mut RootNode, annotations_list: Option<AttrRef<AnnotationsAttr>>) -> bool {
		if let Some(annotations_list) = annotations_list {
			let mut found = false;
			{
				let annotations_list = annotations_list.get();
				'outer: for annotation in annotations_list.get_all() {
					if annotation.get().get_visibility() == Some(AnnotationVisibility::SYSTEM) {
						continue;
					}
					let annotation = annotation.get();
					for (_key, entry_value) in annotation.get_values().iter() {
						let value: &EncodedVal = entry_value.get_value();
						let field_info_ref: Option<FieldInfoRef> = match value {
							// JAVA: `value instanceof IFieldInfoRef` is true only for values replaced by
							// ModVisitor (ModVisitor.java:335 `new EncodedValue(ENCODED_FIELD,
							// constField.getFieldInfo())`), carried as `EncodedVal::CoreFieldInfo` (raw
							// `FieldInfoId` index). Input-API `IFieldRef` values (`Field`, used for
							// ENCODED_FIELD and ENCODED_ENUM as read from the input) are not `IFieldInfoRef`, so
							// Java's instanceof is false for them.
							EncodedVal::CoreFieldInfo(idx) => Some(FieldInfoRef::FieldInfo(FieldInfoId(*idx))),
							EncodedVal::Field(_) => None,
							_ => None,
						};
						if let Some(field_info_ref) = field_info_ref {
							let field_info = field_info_ref.get_field_info(root);
							let decl_class = crate::core::dex::info::field_info::FieldInfo::get_decl_class(root, field_info);
							if is_custom_resource_class(root, decl_class) {
								found = true;
								break 'outer;
							}
						}
					}
				}
			}
			if found {
				self.gradle_info_storage_set_non_final_res_ids(root, true);
				return true;
			}
		}
		false
	}

	/// Java `private boolean detectSwitchOverResIds(SwitchRegion switchRegion)`.
	fn detect_switch_over_res_ids(&self, cx: &mut Ctx<'_>, switch_region: RegionId) -> bool {
		let mut found = false;
		{
			let cx_ref: &Ctx<'_> = cx;
			'outer: for case_info in SwitchRegion::get_cases(cx_ref, switch_region).iter() {
				for key in case_info.get_keys() {
					if let SwitchKey::Field(FieldInfoRef::FieldNode(fld)) = key {
						let top_parent_class: ClassId = FieldNode::get_top_parent_class(cx_ref.root, *fld);
						if android_resources_utils::is_resource_class(cx_ref.root, top_parent_class)
							&& !(JStr::from("android.R") == ClassNode::get_full_name(cx_ref.root, top_parent_class))
						{
							found = true;
							break 'outer;
						}
					}
				}
			}
		}
		if found {
			self.non_final_res_ids_flag_required.store(true, Ordering::Relaxed);
			self.gradle_info_storage_set_non_final_res_ids(cx.root, true);
			return false;
		}
		false
	}

	/// Java `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	pub fn get_name(&self) -> JStr {
		JStr::from("NonFinalResIdsVisitor")
	}

	/// Java `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

/// Java `private static boolean isCustomResourceClass(ClassInfo cls)`.
fn is_custom_resource_class(root: &RootNode, cls: ClassInfoId) -> bool {
	let parent_class: Option<ClassInfoId> = ClassInfo::get_parent_class(root, cls);
	match parent_class {
		Some(parent_class) => {
			ClassInfo::get_short_name(root, parent_class) == JStr::from("R")
				&& !(ClassInfo::get_full_name(root, parent_class) == JStr::from("android.R"))
		}
		None => false,
	}
}

impl Default for NonFinalResIdsVisitor {
	fn default() -> Self {
		NonFinalResIdsVisitor::new()
	}
}

/// Java `Object.getClass()` for `NonFinalResIdsVisitor`.
impl crate::java::JavaObject for NonFinalResIdsVisitor {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.gradle.NonFinalResIdsVisitor"
	}
}

impl IDexTreeVisitor for NonFinalResIdsVisitor {
	fn get_name(&self) -> JStr {
		NonFinalResIdsVisitor::get_name(self)
	}

	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		NonFinalResIdsVisitor::init(self, root)
	}

	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		NonFinalResIdsVisitor::visit_class_node(self, cx, cls)
	}

	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		NonFinalResIdsVisitor::visit_method_node(self, cx, mth)
	}
}

impl NonFinalResIdsVisitor {
	/// Java `@Override public boolean visitRegion(MethodNode mth, IRegion region)`.
	fn visit_region_impl(&self, cx: &mut Ctx<'_>, _mth: MethodId, region: RegionId) -> bool {
		if self.non_final_res_ids_flag_required.load(Ordering::Relaxed) {
			return false;
		}
		if matches!(cx.body().regions[region].kind, AbstractRegionKind::SwitchRegion(..)) {
			return self.detect_switch_over_res_ids(cx, region);
		}
		false
	}
}

impl IRegionIterativeVisitor for NonFinalResIdsVisitor {
	/// Java `@Override public boolean visitRegion(MethodNode mth, IRegion region)`.
	fn visit_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) -> bool {
		self.visit_region_impl(cx, mth, region)
	}
}

/// Same Java object seen through a shared borrow: same class.
impl crate::java::JavaObject for &NonFinalResIdsVisitor {
	fn java_class_name(&self) -> &'static str {
		(**self).java_class_name()
	}
}

/// Same Java object seen through a shared borrow (used from the `&self` `visit(MethodNode)`).
impl IRegionIterativeVisitor for &NonFinalResIdsVisitor {
	/// Java `@Override public boolean visitRegion(MethodNode mth, IRegion region)`.
	fn visit_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) -> bool {
		(**self).visit_region_impl(cx, mth, region)
	}
}
