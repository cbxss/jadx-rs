// Ported from jadx-core/src/main/java/jadx/core/codegen/CodeGen.java

// JAVA: `private CodeGen() {}` — a static-only class with no instances, so it has no Rust
// counterpart; its free functions below are the whole class.

use crate::api::i_code_info::{self, ICodeInfo};
use crate::api::impl_::simple_code_info::SimpleCodeInfo;
use crate::api::jadx_args::OutputFormatEnum;
use crate::core::codegen::class_gen::ClassGen;
use crate::core::codegen::json::json_code_gen::JsonCodeGen;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::utils::exceptions::jadx_runtime_exception;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, Shared};
use crate::java::exceptions::{java_try, throw, JResult, EXCEPTION};
use crate::java::JStr;

/// Java `public static ICodeInfo generate(ClassNode cls)`.
///
/// `cx` is the unit of `cls` (ProcessClass checks it out before calling); codegen reads the
/// method bodies of the class and its inner classes. Unchecked jadx exceptions unwind as in Java.
pub fn generate(cx: &mut Ctx<'_>, cls: ClassId) -> Shared<dyn ICodeInfo> {
	if cx.root.arenas.classes[cls].contains_a_flag(AFlag::DONT_GENERATE) {
		return i_code_info::empty();
	}
	// JAVA: `JadxArgs args = cls.root().getArgs();`, read here for the switch (the value is
	// `OutputFormatEnum`, copied out so `cx` stays free for the calls below).
	let output_format = cx.root.get_args().get_output_format();
	match output_format {
		OutputFormatEnum::JAVA => {
			jadx_java::jframe!("jadx.core.codegen.CodeGen", "generate", "CodeGen.java", 22; "generateJavaCode");
			generate_java_code(cx, cls)
		}

		OutputFormatEnum::JSON => generate_json(cx, cls),

		// JAVA: default — unreachable while OutputFormatEnum has only JAVA and JSON
		#[allow(unreachable_patterns)]
		_ => throw(jadx_runtime_exception::new_string(Some(JStr::from("Unknown output format")))),
	}
}

/// Java `private static ICodeInfo generateJavaCode(ClassNode cls, JadxArgs args)`.
// JAVA: the `args` parameter is always `cls.root().getArgs()`; it is read at the constructor call
// instead of being passed in, because a `&JadxArgs` borrowed from `cx.root` would conflict with
// the `&mut Ctx` that `wrap_code_gen` needs.
fn generate_java_code(cx: &mut Ctx<'_>, cls: ClassId) -> Shared<dyn ICodeInfo> {
	let mut cls_gen = ClassGen::new_class_node_jadx_args(cls, &cx.root.get_args());
	jadx_java::jframe!("jadx.core.codegen.CodeGen", "generateJavaCode", "CodeGen.java", 34; "wrapCodeGen");
	wrap_code_gen(cx, cls, |cx| cls_gen.make_class(cx))
}

/// Java `private static ICodeInfo generateJson(ClassNode cls)`.
fn generate_json(cx: &mut Ctx<'_>, cls: ClassId) -> Shared<dyn ICodeInfo> {
	let code_gen = JsonCodeGen::new(&*cx.root, cls);
	let cls_json = wrap_code_gen(cx, cls, |cx| Ok(code_gen.process(cx)));
	Shared::new(SimpleCodeInfo::new(cls_json)).upcast(|a| a as _)
}

/// Java `private static <R> R wrapCodeGen(ClassNode cls, Callable<R> codeGenFunc)`.
///
/// The Java `Callable` is the same bound method reference (`clsGen::makeClass`,
/// `codeGen::process`) invoked twice on restart, so it is an `FnMut` over the same object.
fn wrap_code_gen<R>(cx: &mut Ctx<'_>, cls: ClassId, mut code_gen_func: impl FnMut(&mut Ctx<'_>) -> JResult<R>) -> R {
	match java_try(|| {
		// `codeGenFunc` is a method reference: its lambda frame is hidden in Java traces.
		jadx_java::jframe!("jadx.core.codegen.CodeGen", "wrapCodeGen", "CodeGen.java", 45; "call", "makeClass");
		code_gen_func(cx)
	}) {
		Ok(r) => r,
		// JAVA: catch (Exception e) — Errors are not caught and propagate unchanged
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			if cx.root.arenas.classes[cls].contains_a_flag(AFlag::RESTART_CODEGEN) {
				cx.root.arenas.classes[cls].remove_a_flag(AFlag::RESTART_CODEGEN);
				match java_try(|| code_gen_func(cx)) {
					Ok(r) => r,
					Err(ex) if ex.is_instance_of(&EXCEPTION) => throw(jadx_runtime_exception::new_string_throwable(
						Some(JStr::from("Code generation error after restart")),
						Some(ex),
					)),
					Err(ex) => throw(ex),
				}
			} else {
				throw(jadx_runtime_exception::new_string_throwable(
					Some(JStr::from("Code generation error")),
					Some(e),
				))
			}
		}
		Err(e) => throw(e),
	}
}
