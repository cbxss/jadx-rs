//! Port of jadx-core/src/test/java/jadx/tests/functional/JadxVisitorsOrderTest.java
//!
//! Java reads the `@JadxVisitor` annotation reflectively (`passClass.getAnnotation(..)`). The port
//! keeps each annotation as a `jadx_visitor()` function next to its visitor (jadx_visitor.rs), so
//! `getAnnotation` is emulated by [`get_annotation`]: a table from the Java binary class name of
//! every `@JadxVisitor`-annotated class in jadx-core to its annotation function. A class missing
//! from the table behaves like a class without the annotation (`null`).

use std::collections::HashSet;

use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use jadx_core::core::dex::visitors::jadx_visitor::JadxVisitor;
use jadx_core::core::dex::visitors::*;
use jadx_core::core::jadx;
use jadx_core::ir::Shared;
use jadx_core::java::object::simple_name;
use jadx_core::java::JList;

/// Java `passClass.getAnnotation(JadxVisitor.class)` for `passClass.getName() == class_name`.
fn get_annotation(class_name: &str) -> Option<JadxVisitor> {
	let f: fn() -> JadxVisitor = match class_name {
		"jadx.core.dex.visitors.AdjustForIfMergeVisitor" => adjust_for_if_merge_visitor::jadx_visitor,
		"jadx.core.dex.visitors.AnonymousClassVisitor" => anonymous_class_visitor::jadx_visitor,
		"jadx.core.dex.visitors.ApplyVariableNames" => apply_variable_names::jadx_visitor,
		"jadx.core.dex.visitors.AttachCommentsVisitor" => attach_comments_visitor::jadx_visitor,
		"jadx.core.dex.visitors.AttachMethodDetails" => attach_method_details::jadx_visitor,
		"jadx.core.dex.visitors.AttachTryCatchVisitor" => attach_try_catch_visitor::jadx_visitor,
		"jadx.core.dex.visitors.CheckCode" => check_code::jadx_visitor,
		"jadx.core.dex.visitors.ClassModifier" => class_modifier::jadx_visitor,
		"jadx.core.dex.visitors.ConstInlineVisitor" => const_inline_visitor::jadx_visitor,
		"jadx.core.dex.visitors.ConstructorVisitor" => constructor_visitor::jadx_visitor,
		"jadx.core.dex.visitors.DeboxingVisitor" => deboxing_visitor::jadx_visitor,
		"jadx.core.dex.visitors.EnumVisitor" => enum_visitor::jadx_visitor,
		"jadx.core.dex.visitors.ExtractFieldInit" => extract_field_init::jadx_visitor,
		"jadx.core.dex.visitors.FixSwitchOverEnum" => fix_switch_over_enum::jadx_visitor,
		"jadx.core.dex.visitors.GenericTypesVisitor" => generic_types_visitor::jadx_visitor,
		"jadx.core.dex.visitors.InitCodeVariables" => init_code_variables::jadx_visitor,
		"jadx.core.dex.visitors.InlineMethods" => inline_methods::jadx_visitor,
		"jadx.core.dex.visitors.MarkMethodsForInline" => mark_methods_for_inline::jadx_visitor,
		"jadx.core.dex.visitors.MethodInvokeVisitor" => method_invoke_visitor::jadx_visitor,
		"jadx.core.dex.visitors.MethodThrowsVisitor" => method_throws_visitor::jadx_visitor,
		"jadx.core.dex.visitors.ModVisitor" => mod_visitor::jadx_visitor,
		"jadx.core.dex.visitors.MoveInlineVisitor" => move_inline_visitor::jadx_visitor,
		"jadx.core.dex.visitors.OverrideMethodVisitor" => override_method_visitor::jadx_visitor,
		"jadx.core.dex.visitors.PrepareForCodeGen" => prepare_for_code_gen::jadx_visitor,
		"jadx.core.dex.visitors.ProcessAnonymous" => process_anonymous::jadx_visitor,
		"jadx.core.dex.visitors.ProcessInstructionsVisitor" => process_instructions_visitor::jadx_visitor,
		"jadx.core.dex.visitors.ProcessMethodsForInline" => process_methods_for_inline::jadx_visitor,
		"jadx.core.dex.visitors.ReplaceNewArray" => replace_new_array::jadx_visitor,
		"jadx.core.dex.visitors.ShadowFieldVisitor" => shadow_field_visitor::jadx_visitor,
		"jadx.core.dex.visitors.debuginfo.DebugInfoApplyVisitor" => debuginfo::debug_info_apply_visitor::jadx_visitor,
		"jadx.core.dex.visitors.debuginfo.DebugInfoAttachVisitor" => {
			debuginfo::debug_info_attach_visitor::jadx_visitor
		}
		"jadx.core.dex.visitors.finaly.MarkFinallyVisitor" => finaly::mark_finally_visitor::jadx_visitor,
		"jadx.core.dex.visitors.fixaccessmodifiers.FixAccessModifiers" => {
			fixaccessmodifiers::fix_access_modifiers::jadx_visitor
		}
		"jadx.core.dex.visitors.gradle.NonFinalResIdsVisitor" => gradle::non_final_res_ids_visitor::jadx_visitor,
		"jadx.core.dex.visitors.kotlin.ProcessKotlinInternals" => kotlin::process_kotlin_internals::jadx_visitor,
		"jadx.core.dex.visitors.prepare.AddAndroidConstants" => prepare::add_android_constants::jadx_visitor,
		"jadx.core.dex.visitors.prepare.CollectConstValues" => prepare::collect_const_values::jadx_visitor,
		"jadx.core.dex.visitors.regions.LoopRegionVisitor" => regions::loop_region_visitor::jadx_visitor,
		"jadx.core.dex.visitors.regions.RegionMakerVisitor" => regions::region_maker_visitor::jadx_visitor_annotation,
		"jadx.core.dex.visitors.regions.SwitchBreakVisitor" => regions::switch_break_visitor::jadx_visitor,
		"jadx.core.dex.visitors.regions.SwitchOverStringVisitor" => regions::switch_over_string_visitor::jadx_visitor,
		"jadx.core.dex.visitors.rename.CodeRenameVisitor" => rename::code_rename_visitor::jadx_visitor,
		"jadx.core.dex.visitors.shrink.CodeShrinkVisitor" => shrink::code_shrink_visitor::jadx_visitor,
		"jadx.core.dex.visitors.ssa.SSATransform" => ssa::ssa_transform::jadx_visitor,
		"jadx.core.dex.visitors.typeinference.FinishTypeInference" => typeinference::finish_type_inference::jadx_visitor,
		"jadx.core.dex.visitors.typeinference.FixTypesVisitor" => typeinference::fix_types_visitor::jadx_visitor,
		"jadx.core.dex.visitors.typeinference.TypeInferenceVisitor" => {
			typeinference::type_inference_visitor::jadx_visitor
		}
		"jadx.core.dex.visitors.usage.UsageInfoVisitor" => usage::usage_info_visitor::jadx_visitor,
		_ => return None,
	};
	Some(f())
}

/// Java `@Test public void testOrder()`.
/// Java: jadx.tests.functional.JadxVisitorsOrderTest#testOrder
#[test]
fn test_order() {
	check_pass_list(jadx::get_passes_list(&JadxArgs::new()));
	check_pass_list(jadx::get_pre_decompile_passes_list());
	check_pass_list(jadx::get_fallback_passes_list());
}

/// Java `private void checkPassList(List<IDexTreeVisitor> passes)`.
fn check_pass_list(passes: JList<Shared<dyn IDexTreeVisitor>>) {
	let errors = check(&passes);
	for str in &errors {
		eprintln!("ERROR {}", str);
	}
	// assertThat(errors).isEmpty();
	assert!(errors.is_empty(), "Expecting empty but was: {:?}", errors);
}

/// Java `private static List<String> check(List<IDexTreeVisitor> passes)`.
fn check(passes: &JList<Shared<dyn IDexTreeVisitor>>) -> Vec<String> {
	// classList: pass.getClass() per pass (a class is identified by its binary name).
	let class_list: Vec<&'static str> = passes.iter().map(|p| p.get_ref().java_class_name()).collect();
	let index_of = |cls: &str| -> i32 { class_list.iter().position(|c| *c == cls).map_or(-1, |i| i as i32) };
	let mut errors: Vec<String> = Vec::new();

	let mut names: HashSet<&'static str> = HashSet::new();
	let mut pass_cls_set: HashSet<&'static str> = HashSet::new();
	for i in 0..class_list.len() {
		let pass_class = class_list[i];
		let info = match get_annotation(pass_class) {
			Some(info) => info,
			None => {
				eprintln!("WARN No JadxVisitor annotation for visitor: {}", pass_class);
				continue;
			}
		};
		let first_occurrence = pass_cls_set.insert(pass_class);
		let pass_name = simple_name(pass_class);
		if first_occurrence && !names.insert(pass_name) {
			errors.push(format!("Visitor name conflict: {}, class: {}", pass_name, pass_class));
		}
		for cls in info.run_before() {
			let before_index = index_of(cls.get_name().to_string().as_str());
			if before_index != -1 && before_index < i as i32 {
				errors.push(format!("Pass {} must be before {}", pass_name, cls.get_simple_name()));
			}
		}
		for cls in info.run_after() {
			if index_of(cls.get_name().to_string().as_str()) > i as i32 {
				errors.push(format!("Pass {} must be after {}", pass_name, cls.get_simple_name()));
			}
		}
	}
	errors
}
