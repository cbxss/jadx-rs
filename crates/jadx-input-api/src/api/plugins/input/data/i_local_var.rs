// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/ILocalVar.java

use jadx_java::java::JStr;

/// Java `public interface ILocalVar`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity`; Rust implementor `DexLocalVar`
/// (`jadx.plugins.input.dex.sections.debuginfo.DexLocalVar`).
///
/// No fields and no constants. Every member is a getter. `String` results are `&JStr` (Java
/// `String` is UTF-16, PORTING.md "Shared core API"). `@Nullable String getSignature()` is
/// `Option<&JStr>`. `getType()` is not `@Nullable` in the interface, so it stays `&JStr`; a
/// JavaLocalVar port decides what a null constructor `type` means (see JavaLocalVar's note).
/// None of the members is overloaded in OVERLOADS.tsv, so each keeps its plain snake_case name.
///
/// Representation (TYPES.tsv `value` scope, but the trait is unsized, so it is always held behind
/// a pointer): owned lists are `Vec<Box<dyn ILocalVar>>` (`DebugInfo.localVars`,
/// `LocalVarsDebugInfoAttr.localVars`, `DebugInfoParser.resultList`); borrowed arguments are
/// `&dyn ILocalVar`. Identity (TYPES.tsv `identity`) is `ptr_eq` only when an element is held as a
/// shared handle (`Shared<dyn ILocalVar>`); no caller compares `ILocalVar` by identity today.
///
/// Equality: the trait exposes no `equals`/`hashCode`, so no caller may assume equality through
/// `dyn ILocalVar`. `DexLocalVar` keeps identity equality (Java inherits `Object.equals`).
/// `JavaLocalVar` overrides `equals`/`hashCode` with value semantics over regNum, name, startOffset
/// and endOffset, so it implements `PartialEq`/`Eq`/`JavaHash` on the concrete struct only.
/// `JavaCodeReader` keys a `HashMap<JavaLocalVar, JavaLocalVar>` with it, and that map uses the
/// concrete type, not the trait.
pub trait ILocalVar {
	/// Java `String getName()`: variable name.
	fn get_name(&self) -> &JStr;

	/// Java `int getRegNum()`: register number holding the variable.
	fn get_reg_num(&self) -> i32;

	/// Java `String getType()`: variable type descriptor.
	fn get_type(&self) -> &JStr;

	/// Java `@Nullable String getSignature()`: generic signature, `None` when absent.
	fn get_signature(&self) -> Option<&JStr>;

	/// Java `int getStartOffset()`: code offset where the variable becomes live.
	fn get_start_offset(&self) -> i32;

	/// Java `int getEndOffset()`: code offset where the variable stops being live.
	fn get_end_offset(&self) -> i32;

	/// Java `boolean isMarkedAsParameter()`.
	/// Hint if variable is a method parameter. Can be incorrect and shouldn't be trusted.
	fn is_marked_as_parameter(&self) -> bool;

	/// Java `toString()` of the implementor. `ILocalVar.java` declares no `toString`, but
	/// `LocalVarsDebugInfoAttr.toString()` renders each element with `Utils.listToString`, which
	/// dispatches to the implementor, so the trait exposes it (same as `ICatch::to_jstring`).
	/// Each implementor renders its own text, and neither needs a `cx`:
	/// - `DexLocalVar`: `(startOffset == -1 ? "-1 " : Utils.formatOffset(startOffset))`
	///   `+ '-' + (isEnd ? Utils.formatOffset(endOffset) : "      ")`
	///   `+ ": r" + regNum + " '" + name + "' " + type`
	///   `+ (sign != null ? ", signature: " + sign : "")`.
	/// - `JavaLocalVar`: the same shape, with `0x%04x` offsets and no `isEnd` gate.
	fn to_jstring(&self) -> JStr;
}
