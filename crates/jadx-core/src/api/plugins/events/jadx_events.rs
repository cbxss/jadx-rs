// Ported from jadx-core/src/main/java/jadx/api/plugins/events/JadxEvents.java

use std::sync::LazyLock;

use crate::ir::Shared;
use crate::java::JStr;

use super::jadx_event_type::{create_string, JadxEventType};

/// Java `public class JadxEvents`: typed and extendable enumeration of event types.
///
/// The class has no instance members (only the `static final` constants below) and no instances
/// are created, so the Rust port is the module itself (PORTING.md: statics -> module items).
/// Each constant is a `LazyLock<Shared<JadxEventType>>` so that every use of the constant hands out
/// a clone of the same handle; `JadxEventsManager` keys listeners by identity (`==`), so a
/// `create_string` per use would never match.
///
/// Java generic parameters (`JadxEventType<NodeRenamedByUser>`) are erased by
/// `JadxEventType` (see `jadx_event_type.rs`), so they are not kept here.

/// Java `public static final JadxEventType<NodeRenamedByUser> NODE_RENAMED_BY_USER`.
///
/// Notify about renaming done by user (GUI only).
pub static NODE_RENAMED_BY_USER: LazyLock<Shared<JadxEventType>> =
	LazyLock::new(|| create_string(JStr::from("NODE_RENAMED_BY_USER")));

/// Java `public static final JadxEventType<ReloadProject> RELOAD_PROJECT`.
///
/// Request reload of a current project (GUI only).
pub static RELOAD_PROJECT: LazyLock<Shared<JadxEventType>> =
	LazyLock::new(|| create_string(JStr::from("RELOAD_PROJECT")));

/// Java `public static final JadxEventType<ReloadSettingsWindow> RELOAD_SETTINGS_WINDOW`.
///
/// Request reload of a settings window (GUI only).
/// Useful for a reload custom settings group which was set with
/// `JadxGuiSettings::setCustomSettingsGroup(ISettingsGroup)` (javadoc link only, no code use).
pub static RELOAD_SETTINGS_WINDOW: LazyLock<Shared<JadxEventType>> =
	LazyLock::new(|| create_string(JStr::from("RELOAD_SETTINGS_WINDOW")));
