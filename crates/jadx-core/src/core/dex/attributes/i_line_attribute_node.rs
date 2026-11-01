// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/ILineAttributeNode.java

/// Java `interface ILineAttributeNode`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// In Java its only direct implementor is `LineAttrNode` (fields `sourceLine: int`,
/// `defPosition: int`, OWNERSHIP.tsv rows `LineAttrNode.sourceLine` / `LineAttrNode.defPosition`,
/// both `i32`); every other implementor in TYPES.tsv inherits it through `LineAttrNode`.
/// The methods only read/write those plain `int` fields of the implementing object, so they use
/// `&self` / `&mut self` (no `cx`/`root` needed).
pub trait ILineAttributeNode {
    /// Java `int getSourceLine()`.
    fn get_source_line(&self) -> i32;

    /// Java `void setSourceLine(int sourceLine)`.
    fn set_source_line(&mut self, source_line: i32);

    /// Java `int getDefPosition()`.
    fn get_def_position(&self) -> i32;

    /// Java `void setDefPosition(int pos)`.
    fn set_def_position(&mut self, pos: i32);
}
