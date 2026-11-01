// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/IFieldData.java

use jadx_java::java::JList;
use jadx_java::shared::AttrRef;

use crate::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use crate::api::plugins::input::data::i_field_ref::IFieldRef;

/// Java `public interface IFieldData extends IFieldRef`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// `extends` maps to a supertrait. TYPES.tsv: scope `value`, equality `identity`; Rust implementor
/// `DexFieldData` (`jadx.plugins.input.dex.sections.DexFieldData`).
///
/// No fields and no constants. None of the members is overloaded in OVERLOADS.tsv, so each keeps
/// its plain snake_case name. No `cx`/`root` is needed: these are input-API data accessors.
///
/// Implementors: `DexFieldData` (in scope, jadx-dex-input). The Java-input implementor
/// `JavaFieldData` (jadx-java-input, `jadx.plugins.input.java.data`) also implements this
/// interface but is out of v1 scope.
pub trait IFieldData: IFieldRef {
	/// Java `int getAccessFlags()`: field access flags (`AccessFlags` bit mask).
	fn get_access_flags(&self) -> i32;

	/// Java `List<IJadxAttribute> getAttributes()`.
	///
	/// Each call builds a new `ArrayList` in Java (`DexFieldData.getAttributes`), so the caller
	/// owns the result and may mutate it: an owned `JList`, not a live view. Elements are attribute
	/// handles (`AttrRef`, TYPES.tsv `IJadxAttribute` -> `AttrRef<IJadxAttribute>`): the input-API
	/// view is `dyn IJadxAttribute`, since `jadx-input-api` cannot name the core `Attr` trait.
	///
	/// Implementors that return Java's `Collections.emptyList()` when there are no attributes
	/// (`JavaFieldData.getAttributes`) must return `JList::empty_list()`: an immutable list whose
	/// mutators throw UOE, as in Java. Non-empty results stay owned, mutable `JList`s.
	fn get_attributes(&self) -> JList<AttrRef<dyn IJadxAttribute>>;
}
