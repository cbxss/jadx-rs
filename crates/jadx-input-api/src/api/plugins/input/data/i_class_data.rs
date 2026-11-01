// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/IClassData.java

use jadx_java::java::JList;
use jadx_java::java::JStr;
use jadx_java::shared::AttrRef;
use jadx_java::shared::Shared;

use crate::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use crate::api::plugins::input::data::i_field_data::IFieldData;
use crate::api::plugins::input::data::i_method_data::IMethodData;
use crate::api::plugins::input::data::i_seq_consumer::ISeqConsumer;

/// Java `public interface IClassData`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// No supertypes. TYPES.tsv: scope `value`, equality `identity`, empty Rust column, so every
/// handle to an implementor is `Shared<dyn IClassData>` (PORTING.md resolved question 9).
/// In-scope implementor: `DexClassData` (`jadx.plugins.input.dex.sections.DexClassData`).
/// The Java-input implementor (`JavaClassData`, jadx-java-input) is outside the Rust scope.
///
/// No fields and no constants. None of the members is overloaded in OVERLOADS.tsv, so each keeps
/// its plain snake_case name. No `cx`/`root` is needed: these are input-API data accessors.
///
/// Nullability: `getSuperType()` is `@Nullable`, so it returns `Option<JStr>`. The other members
/// are not annotated and return non-null values.
///
/// `copy()` returns an identity interface, so `Shared<dyn IClassData>`. The visit callbacks take
/// `&mut dyn ISeqConsumer<..>` (a trait object cannot carry generic methods, and `IClassData` is
/// used as `dyn`). Element handles are `Shared<dyn IFieldData>` / `Shared<dyn IMethodData>`.
pub trait IClassData {
	/// Java `IClassData copy()`: a copy of this class data object.
	fn copy(&self) -> Shared<dyn IClassData>;

	/// Java `String getInputFileName()`: name of the input file the class was read from.
	fn get_input_file_name(&self) -> JStr;

	/// Java `String getType()`: the class type descriptor.
	fn get_type(&self) -> JStr;

	/// Java `int getAccessFlags()`: class access flags (`AccessFlags` bit mask).
	fn get_access_flags(&self) -> i32;

	/// Java `int getInputFileOffset()`: offset of the class data inside the input file.
	fn get_input_file_offset(&self) -> i32;

	/// Java `@Nullable String getSuperType()`: super class type, `None` when there is no super
	/// class.
	fn get_super_type(&self) -> Option<JStr>;

	/// Java `List<String> getInterfacesTypes()`.
	///
	/// Each call builds a new list in Java, so the caller owns the result and may mutate it: an
	/// owned `JList`, not a live view.
	fn get_interfaces_types(&self) -> JList<JStr>;

	/// Java `void visitFieldsAndMethods(ISeqConsumer<IFieldData>, ISeqConsumer<IMethodData>)`.
	///
	/// The interface declares only the signature; the order of calls (fields, then methods) and
	/// the `init(count)` calls are the implementor's (`DexClassData`) behavior.
	fn visit_fields_and_methods(
		&self,
		fields_consumer: &mut dyn ISeqConsumer<Shared<dyn IFieldData>>,
		mth_consumer: &mut dyn ISeqConsumer<Shared<dyn IMethodData>>,
	);

	/// Java `List<IJadxAttribute> getAttributes()`.
	///
	/// Each call builds a new list in Java, so the caller owns the result and may mutate it: an
	/// owned `JList`, not a live view. Elements are attribute handles (`AttrRef`, TYPES.tsv
	/// `IJadxAttribute` -> `AttrRef<IJadxAttribute>`): the input-API view is `dyn IJadxAttribute`,
	/// since `jadx-input-api` cannot name the core `Attr` trait. Same convention as
	/// `IFieldData::get_attributes` and `IMethodData::get_attributes`.
	fn get_attributes(&self) -> JList<AttrRef<dyn IJadxAttribute>>;

	/// Java `String getDisassembledCode()`: textual disassembly of the class.
	fn get_disassembled_code(&self) -> JStr;
}
