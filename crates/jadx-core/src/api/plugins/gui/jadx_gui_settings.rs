// Ported from jadx-core/src/main/java/jadx/api/plugins/gui/JadxGuiSettings.java

use crate::api::plugins::gui::i_settings_group::ISettingsGroup;
use crate::api::plugins::options::option_description::OptionDescription;
use crate::ir::Shared;
use crate::java::{JList, JStr};

/// Java `public interface JadxGuiSettings`.
///
/// Interface with open implementors (the GUI implements it), so it is a `trait` (PORTING.md
/// Java -> Rust patterns). Its TYPES.tsv row has scope `value`, equality `identity` and an empty
/// Rust column, so the `ISettingsGroup` and `OptionDescription` values it passes or returns are
/// `Shared<dyn ..>` handles (PORTING.md Resolved questions, item 9). `List<OptionDescription>` is a `JList` of those
/// handles (PORTING.md: `ArrayList` / `List` -> `JList<T>`).
///
/// No fields, no default methods and no overloads (OVERLOADS.tsv has no row for this interface),
/// so every member keeps its plain snake_case name. Members are in Java order.
pub trait JadxGuiSettings {
	/// Java `void setCustomSettingsGroup(ISettingsGroup group)`: set plugin custom settings page.
	fn set_custom_settings_group(&mut self, group: Shared<dyn ISettingsGroup>);

	/// Java `ISettingsGroup buildSettingsGroupForOptions(String title, List<OptionDescription> options)`:
	/// helper method to build options group only for provided option list.
	fn build_settings_group_for_options(
		&self,
		title: JStr,
		options: JList<Shared<dyn OptionDescription>>,
	) -> Shared<dyn ISettingsGroup>;
}
