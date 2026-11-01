// Ported from jadx-core/src/main/java/jadx/api/plugins/pass/JadxPassInfo.java

use std::sync::LazyLock;

use crate::java::JStr;

/// Java `String START = "start";`: add this to 'run after' list to place pass before others.
pub static START: LazyLock<JStr> = LazyLock::new(|| JStr::from("start"));

/// Java `String END = "end";`: add this to 'run before' list to place pass at end.
pub static END: LazyLock<JStr> = LazyLock::new(|| JStr::from("end"));

/// Java `public interface JadxPassInfo` ("pass info").
///
/// Interface with open implementors (`OrderedJadxPassInfo`, `SimpleJadxPassInfo`), so it is a
/// `trait` (PORTING.md: interface with open impls). TYPES.tsv leaves the Rust column empty and
/// gives identity equality; Java never compares `JadxPassInfo` with `==` or `equals` (grep of
/// jadx-core, jadx-gui, jadx-plugins and tests), so no `Shared<dyn JadxPassInfo>` handle is needed.
/// Guide gap: PORTING.md resolved question 9 maps empty-column identity interfaces to `Shared<dyn I>`.
pub trait JadxPassInfo {
	/// Java `String getName()`: pass short id, should be unique.
	fn get_name(&self) -> JStr;

	/// Java `String getDescription()`: pass description.
	fn get_description(&self) -> JStr;

	/// Java `List<String> runAfter()`: this pass will be executed after these passes.
	/// Passes names list. Live view of the implementor's list (PORTING.md: getter returning an
	/// internal list -> `&[T]`).
	fn run_after(&self) -> &[JStr];

	/// Java `List<String> runBefore()`: this pass will be executed before these passes.
	/// Passes names list. Live view of the implementor's list (PORTING.md: getter returning an
	/// internal list -> `&[T]`).
	fn run_before(&self) -> &[JStr];
}
