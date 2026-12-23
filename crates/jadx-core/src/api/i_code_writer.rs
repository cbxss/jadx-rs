// Ported from jadx-core/src/main/java/jadx/api/ICodeWriter.java

use std::any::Any;

use crate::api::i_code_info::ICodeInfo;
use crate::api::metadata::i_code_annotation::ICodeAnnotation;
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::ir::Shared;
use crate::java::util::HashMap;
use crate::java::{ChunkedBuilder, JStr};

/// Java `public interface ICodeWriter`.
///
/// Interface with open implementors (`AnnotatedCodeWriter`, `SimpleCodeWriter`), so it is a
/// `trait` (PORTING.md: interface with open impls -> `trait`). TYPES.tsv gives it an empty Rust
/// column with identity equality, so every holder is `Shared<dyn ICodeWriter>` (PORTING.md
/// rule 9). Mutating methods take `&mut self`; callers reach the object through `Shared::get()`.
///
/// Fluent methods: Java returns `this` (`ICodeWriter`). The receiver is `&mut self`, so the
/// Rust counterpart returns `&mut dyn ICodeWriter` (the same object, re-viewed through the
/// interface, exactly Java's static return type). This keeps the trait dyn compatible
/// (`Shared<dyn ICodeWriter>`) and chaining keeps working (`cw.add("a").add("b")`).
///
/// `Any` supertrait: Java casts `(AnnotatedCodeWriter) cw`, i.e. `Shared::downcast` with
/// `|w| w as &dyn Any`.
///
/// `JavaObject` supertrait: PORTING.md "Erased values" lists `ICodeWriter` (its `dyn` values have
/// `getClass()` / un-overridden `toString()` read at Java sites); every implementor writes its own
/// `JavaObject` impl.
///
/// `char` parameters are Java `char` (UTF-16 code units), so they are `u16`.
pub trait ICodeWriter: Any + crate::java::object::JavaObject {
	/// Java `boolean isMetadataSupported()`.
	fn is_metadata_supported(&self) -> bool;

	/// Java `ICodeWriter startLine()`.
	fn start_line(&mut self) -> &mut dyn ICodeWriter;

	/// Java `ICodeWriter startLine(char c)`.
	fn start_line_char(&mut self, c: u16) -> &mut dyn ICodeWriter;

	/// Java `ICodeWriter startLine(String str)`.
	fn start_line_string(&mut self, str: &JStr) -> &mut dyn ICodeWriter;

	/// Java `ICodeWriter startLineWithNum(int sourceLine)`.
	fn start_line_with_num(&mut self, source_line: i32) -> &mut dyn ICodeWriter;

	/// Java `ICodeWriter addMultiLine(String str)`.
	fn add_multi_line(&mut self, str: &JStr) -> &mut dyn ICodeWriter;

	/// Java `ICodeWriter add(String str)`.
	fn add_string(&mut self, str: &JStr) -> &mut dyn ICodeWriter;

	/// Java `ICodeWriter add(char c)`.
	fn add_char(&mut self, c: u16) -> &mut dyn ICodeWriter;

	/// Java `ICodeWriter add(ICodeWriter code)`.
	/// The argument is only read, so it is borrowed; callers keep their handle.
	fn add_i_code_writer(&mut self, code: &Shared<dyn ICodeWriter>) -> &mut dyn ICodeWriter;

	/// Java `ICodeWriter newLine()`.
	fn new_line(&mut self) -> &mut dyn ICodeWriter;

	/// Java `ICodeWriter addIndent()`.
	fn add_indent(&mut self) -> &mut dyn ICodeWriter;

	/// Java `void incIndent()`.
	fn inc_indent(&mut self);

	/// Java `void decIndent()`.
	fn dec_indent(&mut self);

	/// Java `int getIndent()`.
	fn get_indent(&self) -> i32;

	/// Java `void setIndent(int indent)`.
	fn set_indent(&mut self, indent: i32);

	/// Return current line (only if metadata is supported)
	/// Java `int getLine()`.
	fn get_line(&self) -> i32;

	/// Return start line position (only if metadata is supported)
	/// Java `int getLineStartPos()`.
	fn get_line_start_pos(&self) -> i32;

	/// Java `void attachDefinition(ICodeNodeRef obj)`.
	/// `ICodeNodeRef` is a closed sum (TYPES.tsv `ref-enum`), so its Rust type is `CodeNodeRef`.
	fn attach_definition(&mut self, obj: CodeNodeRef);

	/// Java `void attachAnnotation(ICodeAnnotation obj)`.
	/// The annotation is stored by the implementor, so the handle is taken by value.
	fn attach_annotation_i_code_annotation(&mut self, obj: Shared<dyn ICodeAnnotation>);

	/// Java `void attachLineAnnotation(ICodeAnnotation obj)`.
	fn attach_line_annotation(&mut self, obj: Shared<dyn ICodeAnnotation>);

	/// Java `void attachSourceLine(int sourceLine)`.
	fn attach_source_line_int(&mut self, source_line: i32);

	/// Java `ICodeInfo finish()`.
	fn finish(&mut self) -> Shared<dyn ICodeInfo>;

	/// Java `String getCodeStr()`.
	fn get_code_str(&self) -> JStr;

	/// Java `int getLength()`.
	fn get_length(&self) -> i32;

	/// Java `StringBuilder getRawBuf()`.
	/// Live view of the internal buffer. No caller in jadx mutates it, so no `_mut` twin.
	fn get_raw_buf(&self) -> &ChunkedBuilder;

	/// Not Java: `add(cw)` for a writer that is not used afterwards. Its text may be moved, which
	/// leaves `cw` finished.
	fn add_i_code_writer_owned(&mut self, cw: Shared<dyn ICodeWriter>);

	/// Not Java: the internal buffer moved out, which leaves this writer finished.
	fn take_raw_buf(&mut self) -> ChunkedBuilder;

	/// Java `@ApiStatus.Internal Map<Integer, ICodeAnnotation> getRawAnnotations()`.
	/// Live view of the internal map (`AnnotatedCodeWriter.annotations`).
	fn get_raw_annotations(&self) -> &HashMap<i32, Shared<dyn ICodeAnnotation>>;
}
