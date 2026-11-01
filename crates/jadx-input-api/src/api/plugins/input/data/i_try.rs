// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/ITry.java

use crate::api::plugins::input::data::i_catch::ICatch;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

/// Java `public interface ITry`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity`, empty Rust column; implementor `TryData`
/// (`jadx.api.plugins.input.data.impl.TryData`).
///
/// Handles: PORTING.md resolved question 9 applies. An identity-equality interface with an empty
/// Rust column is held as `Shared<dyn ITry>`; Java code holds `List<ITry>` of these references, and
/// `DexCodeReader.getTries` builds them. The trait itself stays a plain trait with open impls.
///
/// Known divergence (out of v1 scope): `JavaTryData` (jadx-java-input,
/// `jadx/plugins/input/java/data/code/trycatch/JavaTryData.java`) overrides `equals`/`hashCode` by
/// `startOffset`/`endOffset`, so ITry is not identity-only for all implementors. jadx-core never
/// compares ITry values, so no in-scope output depends on it. Record it in DIVERGENCES.md when the
/// Java-input plugin is ported.
///
/// No fields and no constants. None of the members is overloaded in OVERLOADS.tsv, so each keeps
/// its plain snake_case name.
pub trait ITry {
	/// Java `ICatch getCatch()`: catch handlers for this try block. The handler is an
	/// identity-equality interface value (PORTING.md question 9), so the getter returns a clone of
	/// the handle. `DexCodeReader` gives the same `ICatch` object to every `TryData` with the same
	/// handler offset, and the clone keeps that aliasing.
	///
	/// Non-null by design. `JavaTryData.getCatch()` can return null before `setCatch`, but
	/// `JavaCodeReader` always calls `setCatch` first, and no Java caller checks for null
	/// (`AttachTryCatchVisitor.process` and jadx-gui `Smali` both dereference the result). Switch
	/// to `Option` only if a caller that handles null turns up.
	fn get_catch(&self) -> Shared<dyn ICatch>;

	/// Java `int getStartOffset()`: first code offset covered by this try block.
	fn get_start_offset(&self) -> i32;

	/// Java `int getEndOffset()`: code offset where this try block ends.
	fn get_end_offset(&self) -> i32;

	/// Java `toString()` of the implementor. `ITry.java` declares no `toString`, but every interface
	/// value carries `Object.toString`, and `AttachTryCatchVisitor` logs ITry elements with `" - {}"`
	/// (Consts.DEBUG_EXC_HANDLERS). The trait exposes it the same way `ICatch::to_jstring` does, so
	/// input-API dyn values render without `crate::ir::JavaToString`. Implementor `TryData`:
	/// `"Try{<start> - <end>: <catch>}"`, where `<catch>` is the handle's `to_jstring()`.
	fn to_jstring(&self) -> JStr;
}
