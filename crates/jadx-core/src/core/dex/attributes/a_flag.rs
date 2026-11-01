// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/AFlag.java

use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;

/// Java `enum AFlag`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(non_camel_case_types)]
pub enum AFlag {
	MTH_ENTER_BLOCK,
	MTH_EXIT_BLOCK,

	TRY_ENTER,
	TRY_LEAVE,

	LOOP_START,
	LOOP_END,

	SYNTHETIC,

	RETURN, // block contains only return instruction
	ORIG_RETURN,

	DONT_WRAP,
	DONT_INLINE,
	DONT_INLINE_CONST,
	DONT_INVERT, // don't invert this if statement
	DONT_GENERATE, // process as usual, but don't output to generated code
	COMMENT_OUT, // process as usual, but comment insn in generated code
	REMOVE, // can be completely removed
	REMOVE_SUPER_CLASS, // don't add super class

	HIDDEN, // instruction used inside other instruction but not listed in args
	CONVERTED_ENUM, // enum class successfully restored to original form

	DONT_RENAME, // do not rename during deobfuscation
	FORCE_RAW_NAME, // force use of raw name instead alias

	ADDED_TO_REGION,
	DUPLICATED,

	// this loop condition has been merged or otherwise shouldn't be subject to the 1 instruction limit
	ALLOW_MULTIPLE_INSNS_LOOP_COND,

	EXC_TOP_SPLITTER,
	EXC_BOTTOM_SPLITTER,
	FINALLY_INSNS,
	IGNORE_THROW_SPLIT,

	SKIP_FIRST_ARG,
	SKIP_ARG, // skip argument in invoke call
	NO_SKIP_ARGS,

	ANONYMOUS_CONSTRUCTOR,
	INLINE_INSTANCE_FIELD,

	THIS,
	SUPER,

	PACKAGE_INFO,

	/**
	 * Mark Android resources class
	 */
	ANDROID_R_CLASS,

	/**
	 * RegisterArg attribute for method arguments
	 */
	METHOD_ARGUMENT,

	/**
	 * Type of RegisterArg or SSAVar can't be changed
	 */
	IMMUTABLE_TYPE,

	/**
	 * Force inline instruction with inline assign
	 */
	FORCE_ASSIGN_INLINE,

	CUSTOM_DECLARE, // variable for this register don't need declaration
	DECLARE_VAR,

	ELSE_IF_CHAIN,

	WRAPPED,
	ARITH_ONEARG,

	FALL_THROUGH,

	VARARG_CALL,

	/**
	 * Use constants with explicit type: cast '(byte) 1' or type letter '7L'
	 */
	EXPLICIT_PRIMITIVE_TYPE,
	EXPLICIT_CAST,
	SOFT_CAST, // synthetic cast to help type inference (allow unchecked casts for generics)

	INCONSISTENT_CODE, // warning about incorrect decompilation

	REQUEST_IF_REGION_OPTIMIZE, // run if region visitor again
	REQUEST_CODE_SHRINK,

	METHOD_CANDIDATE_FOR_INLINE,
	USE_LINES_HINTS, // source lines info in methods can be trusted

	DISABLE_BLOCKS_LOCK,

	// Class processing flags
	RESTART_CODEGEN, // codegen must be executed again
	RELOAD_AT_CODEGEN_STAGE, // class can't be analyzed at 'process' stage => unload before 'codegen' stage
	CLASS_DEEP_RELOAD, // perform deep class unload (reload) before process
	CLASS_UNLOADED, // class was completely unloaded

	DONT_UNLOAD_CLASS, // don't unload class after code generation (only for tests and debug!)

	RESOLVE_JAVA_JSR,
	COMPUTE_POST_DOM,
}

impl AFlag {
	/// Java `AFlag.values()` (declaration order).
	pub const VALUES: [AFlag; 63] = [
		AFlag::MTH_ENTER_BLOCK,
		AFlag::MTH_EXIT_BLOCK,
		AFlag::TRY_ENTER,
		AFlag::TRY_LEAVE,
		AFlag::LOOP_START,
		AFlag::LOOP_END,
		AFlag::SYNTHETIC,
		AFlag::RETURN,
		AFlag::ORIG_RETURN,
		AFlag::DONT_WRAP,
		AFlag::DONT_INLINE,
		AFlag::DONT_INLINE_CONST,
		AFlag::DONT_INVERT,
		AFlag::DONT_GENERATE,
		AFlag::COMMENT_OUT,
		AFlag::REMOVE,
		AFlag::REMOVE_SUPER_CLASS,
		AFlag::HIDDEN,
		AFlag::CONVERTED_ENUM,
		AFlag::DONT_RENAME,
		AFlag::FORCE_RAW_NAME,
		AFlag::ADDED_TO_REGION,
		AFlag::DUPLICATED,
		AFlag::ALLOW_MULTIPLE_INSNS_LOOP_COND,
		AFlag::EXC_TOP_SPLITTER,
		AFlag::EXC_BOTTOM_SPLITTER,
		AFlag::FINALLY_INSNS,
		AFlag::IGNORE_THROW_SPLIT,
		AFlag::SKIP_FIRST_ARG,
		AFlag::SKIP_ARG,
		AFlag::NO_SKIP_ARGS,
		AFlag::ANONYMOUS_CONSTRUCTOR,
		AFlag::INLINE_INSTANCE_FIELD,
		AFlag::THIS,
		AFlag::SUPER,
		AFlag::PACKAGE_INFO,
		AFlag::ANDROID_R_CLASS,
		AFlag::METHOD_ARGUMENT,
		AFlag::IMMUTABLE_TYPE,
		AFlag::FORCE_ASSIGN_INLINE,
		AFlag::CUSTOM_DECLARE,
		AFlag::DECLARE_VAR,
		AFlag::ELSE_IF_CHAIN,
		AFlag::WRAPPED,
		AFlag::ARITH_ONEARG,
		AFlag::FALL_THROUGH,
		AFlag::VARARG_CALL,
		AFlag::EXPLICIT_PRIMITIVE_TYPE,
		AFlag::EXPLICIT_CAST,
		AFlag::SOFT_CAST,
		AFlag::INCONSISTENT_CODE,
		AFlag::REQUEST_IF_REGION_OPTIMIZE,
		AFlag::REQUEST_CODE_SHRINK,
		AFlag::METHOD_CANDIDATE_FOR_INLINE,
		AFlag::USE_LINES_HINTS,
		AFlag::DISABLE_BLOCKS_LOCK,
		AFlag::RESTART_CODEGEN,
		AFlag::RELOAD_AT_CODEGEN_STAGE,
		AFlag::CLASS_DEEP_RELOAD,
		AFlag::CLASS_UNLOADED,
		AFlag::DONT_UNLOAD_CLASS,
		AFlag::RESOLVE_JAVA_JSR,
		AFlag::COMPUTE_POST_DOM,
	];

	/// Java `AFlag.values()`: a fresh array in declaration order.
	pub fn values() -> [AFlag; 63] {
		Self::VALUES
	}

	/// Java `Enum.ordinal()`.
	pub fn ordinal(self) -> i32 {
		self as i32
	}

	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> JStr {
		JStr::from(match self {
			AFlag::MTH_ENTER_BLOCK => "MTH_ENTER_BLOCK",
			AFlag::MTH_EXIT_BLOCK => "MTH_EXIT_BLOCK",
			AFlag::TRY_ENTER => "TRY_ENTER",
			AFlag::TRY_LEAVE => "TRY_LEAVE",
			AFlag::LOOP_START => "LOOP_START",
			AFlag::LOOP_END => "LOOP_END",
			AFlag::SYNTHETIC => "SYNTHETIC",
			AFlag::RETURN => "RETURN",
			AFlag::ORIG_RETURN => "ORIG_RETURN",
			AFlag::DONT_WRAP => "DONT_WRAP",
			AFlag::DONT_INLINE => "DONT_INLINE",
			AFlag::DONT_INLINE_CONST => "DONT_INLINE_CONST",
			AFlag::DONT_INVERT => "DONT_INVERT",
			AFlag::DONT_GENERATE => "DONT_GENERATE",
			AFlag::COMMENT_OUT => "COMMENT_OUT",
			AFlag::REMOVE => "REMOVE",
			AFlag::REMOVE_SUPER_CLASS => "REMOVE_SUPER_CLASS",
			AFlag::HIDDEN => "HIDDEN",
			AFlag::CONVERTED_ENUM => "CONVERTED_ENUM",
			AFlag::DONT_RENAME => "DONT_RENAME",
			AFlag::FORCE_RAW_NAME => "FORCE_RAW_NAME",
			AFlag::ADDED_TO_REGION => "ADDED_TO_REGION",
			AFlag::DUPLICATED => "DUPLICATED",
			AFlag::ALLOW_MULTIPLE_INSNS_LOOP_COND => "ALLOW_MULTIPLE_INSNS_LOOP_COND",
			AFlag::EXC_TOP_SPLITTER => "EXC_TOP_SPLITTER",
			AFlag::EXC_BOTTOM_SPLITTER => "EXC_BOTTOM_SPLITTER",
			AFlag::FINALLY_INSNS => "FINALLY_INSNS",
			AFlag::IGNORE_THROW_SPLIT => "IGNORE_THROW_SPLIT",
			AFlag::SKIP_FIRST_ARG => "SKIP_FIRST_ARG",
			AFlag::SKIP_ARG => "SKIP_ARG",
			AFlag::NO_SKIP_ARGS => "NO_SKIP_ARGS",
			AFlag::ANONYMOUS_CONSTRUCTOR => "ANONYMOUS_CONSTRUCTOR",
			AFlag::INLINE_INSTANCE_FIELD => "INLINE_INSTANCE_FIELD",
			AFlag::THIS => "THIS",
			AFlag::SUPER => "SUPER",
			AFlag::PACKAGE_INFO => "PACKAGE_INFO",
			AFlag::ANDROID_R_CLASS => "ANDROID_R_CLASS",
			AFlag::METHOD_ARGUMENT => "METHOD_ARGUMENT",
			AFlag::IMMUTABLE_TYPE => "IMMUTABLE_TYPE",
			AFlag::FORCE_ASSIGN_INLINE => "FORCE_ASSIGN_INLINE",
			AFlag::CUSTOM_DECLARE => "CUSTOM_DECLARE",
			AFlag::DECLARE_VAR => "DECLARE_VAR",
			AFlag::ELSE_IF_CHAIN => "ELSE_IF_CHAIN",
			AFlag::WRAPPED => "WRAPPED",
			AFlag::ARITH_ONEARG => "ARITH_ONEARG",
			AFlag::FALL_THROUGH => "FALL_THROUGH",
			AFlag::VARARG_CALL => "VARARG_CALL",
			AFlag::EXPLICIT_PRIMITIVE_TYPE => "EXPLICIT_PRIMITIVE_TYPE",
			AFlag::EXPLICIT_CAST => "EXPLICIT_CAST",
			AFlag::SOFT_CAST => "SOFT_CAST",
			AFlag::INCONSISTENT_CODE => "INCONSISTENT_CODE",
			AFlag::REQUEST_IF_REGION_OPTIMIZE => "REQUEST_IF_REGION_OPTIMIZE",
			AFlag::REQUEST_CODE_SHRINK => "REQUEST_CODE_SHRINK",
			AFlag::METHOD_CANDIDATE_FOR_INLINE => "METHOD_CANDIDATE_FOR_INLINE",
			AFlag::USE_LINES_HINTS => "USE_LINES_HINTS",
			AFlag::DISABLE_BLOCKS_LOCK => "DISABLE_BLOCKS_LOCK",
			AFlag::RESTART_CODEGEN => "RESTART_CODEGEN",
			AFlag::RELOAD_AT_CODEGEN_STAGE => "RELOAD_AT_CODEGEN_STAGE",
			AFlag::CLASS_DEEP_RELOAD => "CLASS_DEEP_RELOAD",
			AFlag::CLASS_UNLOADED => "CLASS_UNLOADED",
			AFlag::DONT_UNLOAD_CLASS => "DONT_UNLOAD_CLASS",
			AFlag::RESOLVE_JAVA_JSR => "RESOLVE_JAVA_JSR",
			AFlag::COMPUTE_POST_DOM => "COMPUTE_POST_DOM",
		})
	}

	/// Java `Enum.toString()` (not overridden): returns `name()`.
	pub fn to_jstring(&self) -> JStr {
		self.name()
	}
}

impl JavaEnum for AFlag {
	const VALUES: &'static [Self] = &AFlag::VALUES;

	fn ordinal(self) -> usize {
		self as usize
	}
}

impl std::fmt::Display for AFlag {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		std::fmt::Display::fmt(&self.to_jstring(), f)
	}
}
