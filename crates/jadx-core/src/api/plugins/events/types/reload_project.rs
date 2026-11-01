// Ported from jadx-core/src/main/java/jadx/api/plugins/events/types/ReloadProject.java

use crate::api::plugins::events::i_jadx_event::IJadxEvent;
use crate::api::plugins::events::jadx_event_type::JadxEventType;
use crate::api::plugins::events::jadx_events::RELOAD_PROJECT;
use crate::ir::Shared;
use crate::java::JStr;

/// Java `public class ReloadProject implements IJadxEvent`.
///
/// The Java class has no instance fields and a private constructor; its only instance is the
/// static `EVENT` (PORTING.md rule 5: static singleton on a value type -> `instance()`). Java
/// never compares `ReloadProject` instances with `==` (the only other use of `EVENT` is a
/// `synchronized` monitor, dropped per PORTING.md), so a zero-sized value is enough.
#[derive(Debug)]
pub struct ReloadProject;

impl ReloadProject {
	/// Java `private ReloadProject()` (singleton constructor).
	fn new() -> ReloadProject {
		// singleton
		ReloadProject
	}

	/// Java `public static final ReloadProject EVENT = new ReloadProject();`
	pub fn instance() -> ReloadProject {
		ReloadProject::new()
	}

	/// Java `toString()`.
	pub fn to_jstring(&self) -> JStr {
		JStr::from("RELOAD_PROJECT")
	}
}

crate::java_to_string_no_cx!(ReloadProject);

impl IJadxEvent for ReloadProject {
	/// Java `JadxEventType<ReloadProject> getType()`: returns `JadxEvents.RELOAD_PROJECT`.
	/// The constant is a `LazyLock<Shared<JadxEventType>>` in `jadx_events.rs`; the handle is
	/// cloned so the identity is the same object (PORTING.md: value types compared with `==`).
	fn get_type(&self) -> Shared<JadxEventType> {
		(*RELOAD_PROJECT).clone()
	}
}
