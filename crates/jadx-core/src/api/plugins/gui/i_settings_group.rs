// Ported from jadx-core/src/main/java/jadx/api/plugins/gui/ISettingsGroup.java

use crate::ir::Shared;
use crate::java::JStr;

/// Placeholder for `javax.swing.JComponent` (Java import in ISettingsGroup.java:6).
///
/// JDK Swing type with no TYPES.tsv row and no shared-core type (guide_gaps). Uninhabited on
/// purpose: no value of it can be built, so nothing can pretend to have a component. Replace with
/// the real type once one exists.
pub enum JComponent {}

/// Java `public interface ISettingsGroup` ("Settings page customization").
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`). Its
/// TYPES.tsv row has scope `value`, equality `identity` and an empty Rust column, so a stored or
/// returned reference to an `ISettingsGroup` is `Shared<dyn ISettingsGroup>` (PORTING.md rule 9).
///
/// No fields and no overloads (OVERLOADS.tsv has no row for this interface), so every member
/// keeps its plain snake_case name. Members are in Java order.
pub trait ISettingsGroup {
	/// Java `String getTitle()`: node name.
	fn get_title(&self) -> JStr;

	/// Java `JComponent buildComponent()`: custom page component (ISettingsGroup.java:21).
	///
	/// Return type is the uninhabited placeholder `JComponent` above. Any implementation has to
	/// reach the `todo!("ISettingsGroup.java:21: javax.swing.JComponent has no TYPES.tsv row or
	/// shared-core type")` marker until the Swing type is resolved (guide_gaps).
	fn build_component(&self) -> JComponent;

	/// Java `default List<ISettingsGroup> getSubGroups()`: optional child nodes list.
	///
	/// Java returns `Collections.emptyList()` by default, which is `&[]` here (PORTING.md rule 6).
	/// The result is a view of the implementor's list, not a snapshot. Java callers can also mutate
	/// the returned list through the interface (`PluginSettings.java:63` adds a child). That
	/// mutation has no expression in this signature. It stays a guide_gaps item for the jadx-gui
	/// port, which is out of v1 scope.
	fn get_sub_groups(&self) -> &[Shared<dyn ISettingsGroup>] {
		&[]
	}

	/// Java `default void close(boolean save)`: settings close handler. Applies settings if `save`
	/// is true; can be used to clean up resources. Java's default body is empty (optional method).
	///
	/// Receiver is `&mut self`: `close` is the point where an implementor applies its settings
	/// (state change), so the receiver must allow mutation. `get_title` and `get_sub_groups` stay
	/// `&self` because they only read.
	fn close(&mut self, save: bool) {
		// Java: default body is empty (optional method). `save` is intentionally unused here.
		let _ = save;
	}
}
