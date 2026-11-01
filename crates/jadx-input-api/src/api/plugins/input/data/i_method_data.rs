// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/IMethodData.java

use jadx_java::java::JList;
use jadx_java::java::JStr;
use jadx_java::shared::AttrRef;
use jadx_java::shared::Shared;

use crate::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use crate::api::plugins::input::data::i_code_reader::ICodeReader;
use crate::api::plugins::input::data::i_method_ref::IMethodRef;

/// Java `public interface IMethodData`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// No supertypes. TYPES.tsv: scope `value`, equality `identity`, empty Rust column, so every
/// handle to an implementor is `Shared<dyn IMethodData>` (PORTING.md resolved question 9). In-scope
/// implementor: `DexMethodData` (`jadx.plugins.input.dex.sections.DexMethodData`, port-map row 396).
/// The Java-input implementor (`JavaMethodData`, jadx-java-input) is outside the Rust scope.
///
/// No fields and no constants. None of the members is overloaded in OVERLOADS.tsv, so each keeps
/// its plain snake_case name. No `cx`/`root` is needed: these are input-API data accessors.
///
/// Nullability: `getCodeReader()` is `@Nullable`, so it returns `Option<Shared<dyn ICodeReader>>`
/// (the reader handle is aliased in Java, identity interface). The other members are not
/// annotated and return non-null values.
///
/// `getMethodRef()` returns the method reference handle, an identity interface, so
/// `Shared<dyn IMethodRef>` (same as `IMethodHandle.getMethodRef`).
pub trait IMethodData {
	/// Java `IMethodRef getMethodRef()`: the method's reference (declaring class, name, proto).
	fn get_method_ref(&self) -> Shared<dyn IMethodRef>;

	/// Java `int getAccessFlags()`: method access flags (`AccessFlags` bit mask).
	fn get_access_flags(&self) -> i32;

	/// Java `@Nullable ICodeReader getCodeReader()`: code reader for the method body, `None` for a
	/// method without code (abstract, native).
	fn get_code_reader(&self) -> Option<Shared<dyn ICodeReader>>;

	/// Java `String disassembleMethod()`: textual disassembly of the method's instructions.
	fn disassemble_method(&self) -> JStr;

	/// Java `List<IJadxAttribute> getAttributes()`.
	///
	/// Each call builds a new list in Java, so the caller owns the result and may mutate it: an
	/// owned `JList`, not a live view. Elements are attribute handles (`AttrRef`, TYPES.tsv
	/// `IJadxAttribute` -> `AttrRef<IJadxAttribute>`): the input-API view is `dyn IJadxAttribute`,
	/// since `jadx-input-api` cannot name the core `Attr` trait. Same convention as
	/// `IFieldData::get_attributes`.
	fn get_attributes(&self) -> JList<AttrRef<dyn IJadxAttribute>>;
}
