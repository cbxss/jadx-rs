// Ported from jadx-core/src/main/java/jadx/core/plugins/AppContext.java

use crate::api::plugins::gui::jadx_gui_context::JadxGuiContext;
use crate::core::plugins::files::i_jadx_files_getter::IJadxFilesGetter;
use crate::ir::Shared;

/// Java `public class AppContext`.
///
/// TYPES.tsv: scope `value`, equality `identity`, so members take `&self` / `&mut self` and no `cx`.
///
/// Fields (OWNERSHIP.tsv):
/// - `guiContext: JadxGuiContext` is `@Nullable` and has an empty Rust column with identity
///   equality, so it is an aliased interface handle, `Shared<dyn JadxGuiContext>` (PORTING.md rule 9).
///   `None` is Java `null` (set to `null` by `JadxPluginManager` when there is no GUI).
/// - `filesGetter: IJadxFilesGetter` is default `null` and is set via `setFilesGetter`, then read by
///   `PluginContext` / `JadxFilesData`; Java aliases the same object, so it is also a
///   `Shared<dyn IJadxFilesGetter>` handle.
///
/// Aliasing of `AppContext` itself: `JadxPluginManager.init` hands one instance to every
/// `PluginContext` that lacks one (`defAppContext`), so Java holders share it. TYPES.tsv gives the
/// class identity equality, so the holder's field should be `Shared<AppContext>` (the
/// `PluginContext.appContext` row in OWNERSHIP.tsv says `Option<AppContext>` value; that row and
/// `JadxPluginManager` are owned elsewhere). Left as a value here because the handle decision is
/// made by the owner's field type, not by this file.
pub struct AppContext {
	/// Java `private @Nullable JadxGuiContext guiContext;`
	gui_context: Option<Shared<dyn JadxGuiContext>>,

	/// Java `private IJadxFilesGetter filesGetter;` (default `null`, see `get_files_getter`)
	files_getter: Option<Shared<dyn IJadxFilesGetter>>,
}

impl AppContext {
	/// Java implicit default constructor: both fields start `null`.
	pub fn new() -> AppContext {
		AppContext {
			gui_context: None,
			files_getter: None,
		}
	}

	/// Java `public @Nullable JadxGuiContext getGuiContext()`.
	pub fn get_gui_context(&self) -> Option<Shared<dyn JadxGuiContext>> {
		self.gui_context.clone()
	}

	/// Java `public void setGuiContext(@Nullable JadxGuiContext guiContext)`.
	pub fn set_gui_context(&mut self, gui_context: Option<Shared<dyn JadxGuiContext>>) {
		self.gui_context = gui_context;
	}

	/// Java `public IJadxFilesGetter getFilesGetter()`:
	/// `Objects.requireNonNull(filesGetter)` throws NullPointerException when it was never set.
	pub fn get_files_getter(&self) -> Shared<dyn IJadxFilesGetter> {
		self.files_getter
			.clone()
			.expect("NPE: AppContext.filesGetter is null")
	}

	/// Java `public void setFilesGetter(IJadxFilesGetter filesGetter)`.
	/// Callers never pass `null` (JadxPluginManager / JadxCLI / tests pass a real getter).
	pub fn set_files_getter(&mut self, files_getter: Shared<dyn IJadxFilesGetter>) {
		self.files_getter = Some(files_getter);
	}
}
