// Ported from jadx-core/src/main/java/jadx/api/data/ICodeRename.java

use crate::api::data::i_java_code_ref::IJavaCodeRef;
use crate::api::data::i_java_node_ref::IJavaNodeRef;
use crate::java::jstr::JStr;

/// Java `public interface ICodeRename extends Comparable<ICodeRename>`. Open implementors
/// (`JadxCodeRename`, plugins) → trait.
///
/// The Java interface declares `extends Comparable<ICodeRename>`. Rust expresses that superinterface
/// as the required method `compare_to`, not as a supertrait, so the trait stays object-safe for
/// `dyn ICodeRename`. Every implementor provides `compare_to` (Java's `compareTo(ICodeRename o)`,
/// parameter as `&dyn`). Java's interface defines no default body, so there is none here.
pub trait ICodeRename {
	/// Java `IJavaNodeRef getNodeRef()`: not `@Nullable` in the interface.
	fn get_node_ref(&self) -> &dyn IJavaNodeRef;

	/// Java `@Nullable IJavaCodeRef getCodeRef()`.
	fn get_code_ref(&self) -> Option<&dyn IJavaCodeRef>;

	/// Java `String getNewName()`. Returns `Option` because the implementor's field can be null:
	/// `JadxCodeRename()` (the json constructor, JadxCodeRename.java:28) leaves `newName` unset, and
	/// Java passes that null on without an immediate NPE (OWNERSHIP.tsv `JadxCodeRename.newName`).
	fn get_new_name(&self) -> Option<JStr>;

	/// Java `Comparable<ICodeRename>.compareTo(ICodeRename)`, declared by the superinterface.
	fn compare_to(&self, other: &dyn ICodeRename) -> i32;
}
