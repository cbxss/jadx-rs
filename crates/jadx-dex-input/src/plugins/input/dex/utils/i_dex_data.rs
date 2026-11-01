// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/utils/IDexData.java

use jadx_java::java::JStr;

/// Java `public interface IDexData`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity`; implementor `SimpleDexData`
/// (`jadx.plugins.input.dex.utils.SimpleDexData`, whose fields are `fileName: JStr` and
/// `content: Box<[i8]>` per OWNERSHIP.tsv).
///
/// No fields and no constants. Both members are getters:
/// - `String getFileName()` maps to an owned immutable `JStr` (same as `IFieldRef` getters).
/// - `byte[] getContent()` returns the implementor's internal array (a live view, e.g.
///   `SimpleDexData.content`), so it maps to `&[i8]` (PORTING.md "Lists returned by getters").
///
/// Neither member is overloaded in OVERLOADS.tsv, so each keeps its plain snake_case name.
/// No `cx`/`root` is needed: these are input-API data getters.
pub trait IDexData {
	/// Java `String getFileName()`: name of the dex file.
	fn get_file_name(&self) -> JStr;

	/// Java `byte[] getContent()`: raw dex file content.
	fn get_content(&self) -> &[i8];
}
