// Ported from jadx-core/src/main/java/jadx/api/plugins/events/types/ReloadSettingsWindow.java

use crate::api::plugins::events::i_jadx_event::IJadxEvent;
use crate::api::plugins::events::jadx_event_type::JadxEventType;
use crate::api::plugins::events::jadx_events::RELOAD_SETTINGS_WINDOW;
use crate::ir::Shared;
use crate::java::JStr;

/// Java `public class ReloadSettingsWindow implements IJadxEvent`.
///
/// Singleton event payload: the class has no fields and a private constructor. TYPES.tsv gives
/// scope `value` and `identity` equality. The Java `INSTANCE` constant becomes `instance()`
/// (PORTING.md rule 5, static singleton on a value type), which returns a fresh value of this
/// unit type. The private constructor is dropped, so `instance()` is the only way to build one
/// from outside this module.
#[derive(Debug, Clone)]
pub struct ReloadSettingsWindow;

impl ReloadSettingsWindow {
	/// Java `public static final ReloadSettingsWindow INSTANCE = new ReloadSettingsWindow();`
	pub fn instance() -> ReloadSettingsWindow {
		ReloadSettingsWindow
	}

	/// Java `public String toString()`.
	pub fn to_jstring(&self) -> JStr {
		JStr::from("RELOAD_SETTINGS_WINDOW")
	}
}

crate::java_to_string_no_cx!(ReloadSettingsWindow);

impl IJadxEvent for ReloadSettingsWindow {
	/// Java `public JadxEventType<ReloadSettingsWindow> getType()`.
	/// Returns a clone of the `JadxEvents.RELOAD_SETTINGS_WINDOW` handle, so the identity used as
	/// the listener-map key matches (see `JadxEventType` docs).
	fn get_type(&self) -> Shared<JadxEventType> {
		(*RELOAD_SETTINGS_WINDOW).clone()
	}
}
