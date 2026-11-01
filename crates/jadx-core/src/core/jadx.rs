// Ported from jadx-core/src/main/java/jadx/core/Jadx.java

use crate::api::comments_level::CommentsLevel;
use crate::api::decompilation_mode::DecompilationMode;
use crate::api::jadx_args::{JadxArgs, UseKotlinMethodsForVarNames};
use crate::core::deobf::deobfuscator_visitor::DeobfuscatorVisitor;
use crate::core::deobf::save_deobf_mapping::SaveDeobfMapping;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::visitors::adjust_for_if_merge_visitor::AdjustForIfMergeVisitor;
use crate::core::dex::visitors::anonymous_class_visitor::AnonymousClassVisitor;
use crate::core::dex::visitors::apply_variable_names::ApplyVariableNames;
use crate::core::dex::visitors::attach_comments_visitor::AttachCommentsVisitor;
use crate::core::dex::visitors::attach_method_details::AttachMethodDetails;
use crate::core::dex::visitors::attach_try_catch_visitor::AttachTryCatchVisitor;
use crate::core::dex::visitors::blocks::block_finisher::BlockFinisher;
use crate::core::dex::visitors::blocks::block_processor::BlockProcessor;
use crate::core::dex::visitors::blocks::block_splitter::BlockSplitter;
use crate::core::dex::visitors::check_code::CheckCode;
use crate::core::dex::visitors::class_modifier::ClassModifier;
use crate::core::dex::visitors::const_inline_visitor::ConstInlineVisitor;
use crate::core::dex::visitors::constructor_visitor::ConstructorVisitor;
use crate::core::dex::visitors::deboxing_visitor::DeboxingVisitor;
use crate::core::dex::visitors::debuginfo::debug_info_apply_visitor::DebugInfoApplyVisitor;
use crate::core::dex::visitors::debuginfo::debug_info_attach_visitor::DebugInfoAttachVisitor;
use crate::core::dex::visitors::dot_graph_visitor::DotGraphVisitor;
use crate::core::dex::visitors::enum_visitor::EnumVisitor;
use crate::core::dex::visitors::extract_field_init::ExtractFieldInit;
use crate::core::dex::visitors::fallback_mode_visitor::FallbackModeVisitor;
use crate::core::dex::visitors::finaly::mark_finally_visitor::MarkFinallyVisitor;
use crate::core::dex::visitors::fix_switch_over_enum::FixSwitchOverEnum;
use crate::core::dex::visitors::fixaccessmodifiers::fix_access_modifiers::FixAccessModifiers;
use crate::core::dex::visitors::generic_types_visitor::GenericTypesVisitor;
use crate::core::dex::visitors::gradle::non_final_res_ids_visitor::NonFinalResIdsVisitor;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::init_code_variables::InitCodeVariables;
use crate::core::dex::visitors::inline_methods::InlineMethods;
use crate::core::dex::visitors::kotlin::process_kotlin_internals::ProcessKotlinInternals;
use crate::core::dex::visitors::mark_methods_for_inline::MarkMethodsForInline;
use crate::core::dex::visitors::method_invoke_visitor::MethodInvokeVisitor;
use crate::core::dex::visitors::method_throws_visitor::MethodThrowsVisitor;
use crate::core::dex::visitors::method_visitor::MethodVisitor;
use crate::core::dex::visitors::mod_visitor::ModVisitor;
use crate::core::dex::visitors::move_inline_visitor::MoveInlineVisitor;
use crate::core::dex::visitors::override_method_visitor::OverrideMethodVisitor;
use crate::core::dex::visitors::prepare::add_android_constants::AddAndroidConstants;
use crate::core::dex::visitors::prepare::collect_const_values::CollectConstValues;
use crate::core::dex::visitors::prepare_for_code_gen::PrepareForCodeGen;
use crate::core::dex::visitors::process_anonymous::ProcessAnonymous;
use crate::core::dex::visitors::process_instructions_visitor::ProcessInstructionsVisitor;
use crate::core::dex::visitors::process_methods_for_inline::ProcessMethodsForInline;
use crate::core::dex::visitors::regions::check_regions::CheckRegions;
use crate::core::dex::visitors::regions::clean_regions::CleanRegions;
use crate::core::dex::visitors::regions::if_region_visitor::IfRegionVisitor;
use crate::core::dex::visitors::regions::loop_region_visitor::LoopRegionVisitor;
use crate::core::dex::visitors::regions::region_maker_visitor::RegionMakerVisitor;
use crate::core::dex::visitors::regions::return_visitor::ReturnVisitor;
use crate::core::dex::visitors::regions::switch_break_visitor::SwitchBreakVisitor;
use crate::core::dex::visitors::regions::switch_over_string_visitor::SwitchOverStringVisitor;
use crate::core::dex::visitors::regions::variables::process_variables::ProcessVariables;
use crate::core::dex::visitors::rename::code_rename_visitor::CodeRenameVisitor;
use crate::core::dex::visitors::rename::rename_visitor::RenameVisitor;
use crate::core::dex::visitors::rename::source_file_rename::SourceFileRename;
use crate::core::dex::visitors::replace_new_array::ReplaceNewArray;
use crate::core::dex::visitors::shadow_field_visitor::ShadowFieldVisitor;
use crate::core::dex::visitors::shrink::code_shrink_visitor::CodeShrinkVisitor;
use crate::core::dex::visitors::signature_processor::SignatureProcessor;
use crate::core::dex::visitors::simplify_visitor::SimplifyVisitor;
use crate::core::dex::visitors::ssa::ssa_transform::SSATransform;
use crate::core::dex::visitors::typeinference::finish_type_inference::FinishTypeInference;
use crate::core::dex::visitors::typeinference::fix_types_visitor::FixTypesVisitor;
use crate::core::dex::visitors::typeinference::type_inference_visitor::TypeInferenceVisitor;
use crate::core::dex::visitors::usage::usage_info_visitor::UsageInfoVisitor;
use crate::core::utils::jadx_build_info;
use crate::ir::context::Ctx;
use crate::ir::{MethodId, Shared};
use crate::java::{JList, JStr};

// Java `private static final Logger LOG = LoggerFactory.getLogger(Jadx.class);` — unused in Java
// (no LOG call in this class); logging goes through `tracing` macros.

// Java `private Jadx() {}` — utility class, never instantiated; all members are free functions.

// IDexTreeVisitor: TYPES.tsv identity equality + empty Rust column → `Shared<dyn IDexTreeVisitor>`
// (PORTING.md resolved question 9); passes are aliased by PassMerge / ProcessClass and compared by
// identity (Java `==`). Lists are `JList` (PORTING.md: OWNERSHIP `Vec<T>` for java.util.List reads
// as `JList<T>`). NOTE(phase 4): ProcessClass.passes, RootNode.pre_decompile_passes and PassMerge
// still declare `Vec<Shared<dyn IDexTreeVisitor>>`; they should switch to `JList` to match.

/// `new X()` stored as an `IDexTreeVisitor` list element (unsized upcast into `Shared<dyn ..>`).
fn pass<T: IDexTreeVisitor + 'static>(visitor: T) -> Shared<dyn IDexTreeVisitor> {
	Shared::new(visitor).upcast(|a| a as _)
}

/// Java `public static List<IDexTreeVisitor> getPassesList(JadxArgs args)`.
pub fn get_passes_list(args: &JadxArgs) -> JList<Shared<dyn IDexTreeVisitor>> {
	match args.get_decompilation_mode() {
		DecompilationMode::AUTO | DecompilationMode::RESTRUCTURE => get_regions_mode_passes(args),
		DecompilationMode::SIMPLE => get_simple_mode_passes(args),
		DecompilationMode::FALLBACK => get_fallback_passes_list(),
		// JAVA: default: throw new JadxRuntimeException("Unknown decompilation mode: " + args.getDecompilationMode())
		// unreachable — DecompilationMode match is exhaustive (no null enum in Rust)
	}
}

/// Java `public static List<IDexTreeVisitor> getPreDecompilePassesList()`.
pub fn get_pre_decompile_passes_list() -> JList<Shared<dyn IDexTreeVisitor>> {
	let mut passes: JList<Shared<dyn IDexTreeVisitor>> = JList::new();
	passes.add(pass(SignatureProcessor::new()));
	passes.add(pass(OverrideMethodVisitor::new()));
	passes.add(pass(AddAndroidConstants::new()));

	// rename and deobfuscation
	passes.add(pass(DeobfuscatorVisitor::new()));
	passes.add(pass(SourceFileRename::new()));
	passes.add(pass(RenameVisitor::new()));
	passes.add(pass(SaveDeobfMapping::new()));

	passes.add(pass(UsageInfoVisitor::new()));
	passes.add(pass(CollectConstValues::new()));
	passes.add(pass(ProcessAnonymous::new()));
	passes.add(pass(ProcessMethodsForInline::new()));
	passes
}

/// Java `public static List<IDexTreeVisitor> getRegionsModePasses(JadxArgs args)`.
pub fn get_regions_mode_passes(args: &JadxArgs) -> JList<Shared<dyn IDexTreeVisitor>> {
	let mut passes: JList<Shared<dyn IDexTreeVisitor>> = JList::new();
	// instructions IR
	passes.add(pass(CheckCode::new()));
	if args.is_debug_info() {
		passes.add(pass(DebugInfoAttachVisitor::new()));
	}
	passes.add(pass(AttachTryCatchVisitor::new()));
	if args.get_comments_level() != CommentsLevel::NONE {
		passes.add(pass(AttachCommentsVisitor::new()));
	}
	passes.add(pass(AttachMethodDetails::new()));
	passes.add(pass(ProcessInstructionsVisitor::new()));

	// blocks IR
	passes.add(pass(BlockSplitter::new()));
	passes.add(pass(BlockProcessor::new()));
	passes.add(pass(BlockFinisher::new()));
	if args.is_raw_cfg_output() {
		passes.add(pass(DotGraphVisitor::dump_raw()));
	}

	passes.add(pass(SSATransform::new()));
	passes.add(pass(MoveInlineVisitor::new()));
	passes.add(pass(ConstructorVisitor::new()));
	passes.add(pass(InitCodeVariables));
	if args.is_extract_finally() {
		passes.add(pass(MarkFinallyVisitor::new()));
	}
	passes.add(pass(ConstInlineVisitor::new()));
	passes.add(pass(TypeInferenceVisitor::new()));
	if args.is_debug_info() {
		passes.add(pass(DebugInfoApplyVisitor::new()));
	}
	passes.add(pass(FixTypesVisitor::new()));
	passes.add(pass(FinishTypeInference::new()));

	passes.add(pass(AdjustForIfMergeVisitor::new()));

	if args.get_use_kotlin_methods_for_var_names() != UseKotlinMethodsForVarNames::DISABLE {
		passes.add(pass(ProcessKotlinInternals::new()));
	}
	passes.add(pass(CodeRenameVisitor::new()));
	if args.is_inline_methods() {
		passes.add(pass(InlineMethods::new()));
	}
	passes.add(pass(GenericTypesVisitor::new()));
	passes.add(pass(ShadowFieldVisitor::new()));
	passes.add(pass(DeboxingVisitor::new()));
	passes.add(pass(AnonymousClassVisitor::new()));
	passes.add(pass(ModVisitor::new()));
	passes.add(pass(CodeShrinkVisitor::new()));
	passes.add(pass(ReplaceNewArray::new()));
	if args.is_cfg_output() {
		passes.add(pass(DotGraphVisitor::dump()));
	}

	// regions IR
	passes.add(pass(RegionMakerVisitor::new()));
	passes.add(pass(IfRegionVisitor::new()));
	if args.is_restore_switch_over_string() {
		passes.add(pass(SwitchOverStringVisitor::new()));
	}
	passes.add(pass(ReturnVisitor::new()));
	passes.add(pass(CleanRegions::new()));

	passes.add(pass(MethodThrowsVisitor::new()));

	passes.add(pass(CodeShrinkVisitor::new()));
	passes.add(pass(MethodInvokeVisitor::new()));
	passes.add(pass(SimplifyVisitor::new()));
	passes.add(pass(CheckRegions::new()));

	passes.add(pass(EnumVisitor::new()));
	passes.add(pass(FixSwitchOverEnum::new()));
	passes.add(pass(NonFinalResIdsVisitor::new()));
	passes.add(pass(ExtractFieldInit::new()));
	passes.add(pass(FixAccessModifiers::new()));
	passes.add(pass(ClassModifier::new()));
	passes.add(pass(LoopRegionVisitor::new()));
	passes.add(pass(SwitchBreakVisitor::new()));

	if args.is_inline_methods() {
		passes.add(pass(MarkMethodsForInline::new()));
	}
	passes.add(pass(ProcessVariables::new()));
	passes.add(pass(ApplyVariableNames::new()));

	passes.add(pass(PrepareForCodeGen::new()));
	if args.is_cfg_output() {
		passes.add(pass(DotGraphVisitor::dump_regions()));
	}
	passes
}

/// Java `public static List<IDexTreeVisitor> getSimpleModePasses(JadxArgs args)`.
pub fn get_simple_mode_passes(args: &JadxArgs) -> JList<Shared<dyn IDexTreeVisitor>> {
	let mut passes: JList<Shared<dyn IDexTreeVisitor>> = JList::new();
	if args.is_debug_info() {
		passes.add(pass(DebugInfoAttachVisitor::new()));
	}
	passes.add(pass(AttachTryCatchVisitor::new()));
	if args.get_comments_level() != CommentsLevel::NONE {
		passes.add(pass(AttachCommentsVisitor::new()));
	}
	passes.add(pass(AttachMethodDetails::new()));
	passes.add(pass(ProcessInstructionsVisitor::new()));

	passes.add(pass(BlockSplitter::new()));
	if args.is_raw_cfg_output() {
		passes.add(pass(DotGraphVisitor::dump_raw()));
	}
	passes.add(pass(MethodVisitor::new(
		JStr::from("DisableBlockLock"),
		Box::new(|cx: &mut Ctx<'_>, mth: MethodId| {
			cx.root.arenas.methods[mth].notification_attr_node.add_a_flag(AFlag::DISABLE_BLOCKS_LOCK);
		}),
	)));
	passes.add(pass(BlockProcessor::new()));
	passes.add(pass(SSATransform::new()));
	passes.add(pass(MoveInlineVisitor::new()));
	passes.add(pass(ConstructorVisitor::new()));
	passes.add(pass(InitCodeVariables));
	passes.add(pass(ConstInlineVisitor::new()));
	passes.add(pass(TypeInferenceVisitor::new()));
	if args.is_debug_info() {
		passes.add(pass(DebugInfoApplyVisitor::new()));
	}
	passes.add(pass(FixTypesVisitor::new()));
	passes.add(pass(FinishTypeInference::new()));
	passes.add(pass(CodeRenameVisitor::new()));
	passes.add(pass(DeboxingVisitor::new()));
	passes.add(pass(ModVisitor::new()));
	passes.add(pass(CodeShrinkVisitor::new()));
	passes.add(pass(ReplaceNewArray::new()));
	passes.add(pass(SimplifyVisitor::new()));
	passes.add(pass(MethodVisitor::new(
		JStr::from("ForceGenerateAll"),
		Box::new(|cx: &mut Ctx<'_>, mth: MethodId| {
			cx.root.arenas.methods[mth].notification_attr_node.remove_a_flag(AFlag::DONT_GENERATE);
		}),
	)));
	if args.is_cfg_output() {
		passes.add(pass(DotGraphVisitor::dump()));
	}
	passes
}

/// Java `public static List<IDexTreeVisitor> getFallbackPassesList()`.
pub fn get_fallback_passes_list() -> JList<Shared<dyn IDexTreeVisitor>> {
	let mut passes: JList<Shared<dyn IDexTreeVisitor>> = JList::new();
	passes.add(pass(AttachTryCatchVisitor::new()));
	passes.add(pass(AttachCommentsVisitor::new()));
	passes.add(pass(ProcessInstructionsVisitor::new()));
	passes.add(pass(FallbackModeVisitor::new()));
	passes
}

/// Java `public static final String VERSION_DEV = "dev";`
pub const VERSION_DEV: &str = "dev";

/// Java `public static String getVersion()`.
pub fn get_version() -> JStr {
	jadx_build_info::get_jadx_version()
}

/// Java `public static boolean isDevVersion()`.
pub fn is_dev_version() -> bool {
	get_version() == VERSION_DEV
}
