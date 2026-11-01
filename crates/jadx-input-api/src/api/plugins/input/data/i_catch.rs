// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/ICatch.java

use jadx_java::java::JStr;

/// Java `public interface ICatch`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity`; Rust implementor `CatchData`
/// (`jadx.api.plugins.input.data.impl.CatchData`).
///
/// No fields and no constants. All three members are getters returning the implementor's internal
/// arrays (`int[] handlers`, `String[] types`) or a plain `int`. Java arrays returned from a getter
/// are live views of internal storage (PORTING.md "Lists returned by getters") -> `&[T]`.
/// None of the members is overloaded in OVERLOADS.tsv, so each keeps its plain snake_case name.
///
/// Identity (TYPES.tsv equality `identity`): Java `DexCodeReader.getCatchHandlers` builds one
/// `CatchData` per handler offset, and `getTries` hands that same object to every `TryData` with
/// that offset (DexCodeReader.java:153). `TryData` here holds `Box<dyn ICatch>` (OWNERSHIP.tsv), so
/// each try owns its own copy. This is observable only through `==`; jadx has no identity use of
/// `ICatch`, so it is a divergence to record in DIVERGENCES.md. Any identity use added later needs
/// the handle to be `Shared<dyn ICatch>` instead.
pub trait ICatch {
	/// Java `String[] getTypes()`: exception type names, one per handler (`JStr` = Java `String`).
	/// Entries are nullable (`None` = Java `null`, a second catch-all entry from
	/// JavaCodeReader.convertSingleCatches).
	fn get_types(&self) -> &[Option<JStr>];

	/// Java `int[] getHandlers()`: handler code offsets, parallel to `get_types()`.
	fn get_handlers(&self) -> &[i32];

	/// Java `int getCatchAllHandler()`: catch-all handler offset (`-1` when absent).
	fn get_catch_all_handler(&self) -> i32;

	/// Java `toString()` of the implementor. `ICatch.java` declares no `toString`, but every
	/// interface value carries `Object.toString`, and `TryData.toString()` renders its handler with
	/// `String.valueOf(catchHandler)`, which dispatches to the implementor. So the trait exposes it.
	/// Implementor `CatchData`: `"Catch: <type>-><off> ... all-><off>"`.
	fn to_jstring(&self) -> JStr;
}
