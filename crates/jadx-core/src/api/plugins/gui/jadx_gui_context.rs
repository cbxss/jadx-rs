// Ported from jadx-core/src/main/java/jadx/api/plugins/gui/JadxGuiContext.java

use crate::api::gui::tree::i_tree_node::ITreeNode;
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::api::plugins::gui::jadx_gui_settings::JadxGuiSettings;
use crate::ir::Shared;
use crate::java::JStr;

/// Java `public interface JadxGuiContext`.
///
/// Interface with open implementors (the GUI implements it) -> `trait` (PORTING.md Java -> Rust
/// patterns). TYPES.tsv: scope `value`, equality `identity`, so methods take `&self` / `&mut self`
/// and no `cx`.
///
/// Functional types follow the OWNERSHIP.tsv mapping used elsewhere (`Box<dyn Fn ..>`):
/// `Runnable` -> `Box<dyn Fn()>`, `Function<ICodeNodeRef, Boolean>` ->
/// `Box<dyn Fn(&CodeNodeRef) -> bool>`, `Consumer<T>` -> `Box<dyn Fn(&T)>`,
/// `Predicate<T>` -> `Box<dyn Fn(&T) -> bool>`.
///
/// `ICodeNodeRef` is the ref-enum `CodeNodeRef` (TYPES.tsv). `ITreeNode` / `JadxGuiSettings` are
/// identity interfaces with an empty Rust column -> `Shared<dyn ..>` (PORTING.md rule 9).
///
/// Receivers: getters and methods whose GUI implementation (jadx-gui GuiPluginContext.java)
/// changes no GUI/plugin state take `&self` (`ui_run` only schedules via `invokeLater`,
/// `copy_to_clipboard` writes the system clipboard); methods that register actions or change
/// open tabs / project state take `&mut self`. Callers hold `Shared<dyn JadxGuiContext>`
/// (app_context.rs), whose `get()` guard allows both.
///
/// Callbacks are `Fn` without `Send` (Decision 1, single-threaded first; same as TaskExecutor).
/// Java runs popup actions on a background executor (jadx-gui CodePopupAction.java:62-63), so a
/// later `Sync` pass must revisit these signatures together with TaskExecutor.
///
/// `javax.swing.JFrame` / `javax.swing.ImageIcon` have no TYPES.tsv row and no shared-core type;
/// the two methods keep the Java names as unresolved return types, with a `todo!` default body
/// (see guide_gaps).
///
/// No overloads in OVERLOADS.tsv for this interface; members are in Java order.
pub trait JadxGuiContext {
	/// Run code in UI Thread
	///
	/// Implementors must not invoke `runnable` synchronously (Java's GuiPluginContext uses
	/// `invokeLater`): the caller may still hold the `Shared` guard, and a runnable that calls
	/// back into the context would deadlock on the non-reentrant Mutex. Callers should drop the
	/// guard before calling `ui_run`.
	fn ui_run(&self, runnable: Box<dyn Fn()>);

	/// Add global menu entry ('Plugins' section)
	fn add_menu_action(&mut self, name: JStr, action: Box<dyn Fn()>);

	/// Add code viewer popup menu entry
	///
	/// * `name` - entry title
	/// * `enabled` - check if entry should be enabled, called on popup creation
	/// * `key_binding` - optional assigned keybinding `KeyStroke#getKeyStroke(String)`
	fn add_popup_menu_action(
		&mut self,
		name: JStr,
		enabled: Option<Box<dyn Fn(&CodeNodeRef) -> bool>>,
		key_binding: Option<JStr>,
		action: Box<dyn Fn(&CodeNodeRef)>,
	);

	/// Add popup menu entry for tree node (`@ApiStatus.Experimental`)
	///
	/// * `name` - entry title
	/// * `add_predicate` - check if entry should be added for provided node, called on popup creation
	fn add_tree_popup_menu_entry(
		&mut self,
		name: JStr,
		add_predicate: Box<dyn Fn(&Shared<dyn ITreeNode>) -> bool>,
		action: Box<dyn Fn(&Shared<dyn ITreeNode>)>,
	);

	/// Attach new key binding to main window
	///
	/// * `id` - unique ID string
	/// * `key_binding` - keybinding string `KeyStroke#getKeyStroke(String)`
	/// * `action` - runnable action
	///
	/// Returns false if already registered
	fn register_global_key_binding(&mut self, id: JStr, key_binding: JStr, action: Box<dyn Fn()>) -> bool;

	fn copy_to_clipboard(&self, str: JStr);

	/// Access to GUI settings
	fn settings(&self) -> Shared<dyn JadxGuiSettings>;

	/// Main window component.
	/// Can be used as a parent for creating new windows or dialogs.
	///
	/// `javax.swing.JFrame` has no TYPES.tsv row (unresolved; see guide_gaps).
	fn get_main_frame(&self) -> JFrame {
		todo!("JadxGuiContext.java:69: javax.swing.JFrame has no TYPES.tsv row")
	}

	/// Load SVG icon from jadx resources.
	/// All available icons can be found in "jadx-gui/src/main/resources/icons".
	/// Method is thread-safe.
	///
	/// * `name` - short name in form: "category/iconName", example: "nodes/publicClass"
	///
	/// Returns loaded and cached icon, if icon not found returns default icon: "ui/error"
	///
	/// `javax.swing.ImageIcon` has no TYPES.tsv row (unresolved; see guide_gaps).
	fn get_svg_icon(&self, name: JStr) -> ImageIcon {
		let _ = name;
		todo!("JadxGuiContext.java:80: javax.swing.ImageIcon has no TYPES.tsv row")
	}

	/// `None` = Java `null`: the GUI implementation returns null when there is no code area or no
	/// node under the caret (jadx-gui GuiPluginContext.java:158).
	fn get_node_under_caret(&self) -> Option<CodeNodeRef>;

	/// `None` = Java `null` (jadx-gui GuiPluginContext.java:170).
	fn get_node_under_mouse(&self) -> Option<CodeNodeRef>;

	/// `None` = Java `null` (jadx-gui GuiPluginContext.java:182).
	fn get_enclosing_node_under_caret(&self) -> Option<CodeNodeRef>;

	/// `None` = Java `null` (jadx-gui GuiPluginContext.java:194).
	fn get_enclosing_node_under_mouse(&self) -> Option<CodeNodeRef>;

	/// Jump to a code ref
	///
	/// Returns if successfully jumped to the code ref
	fn open(&mut self, ref_: CodeNodeRef) -> bool;

	/// Open usage dialog for a node
	fn open_usage_dialog(&mut self, ref_: CodeNodeRef);

	/// Reload code in active tab
	fn reload_active_tab(&mut self);

	/// Reload code in all open tabs
	fn reload_all_tabs(&mut self);

	/// Save node rename in a project and run all needed UI updates
	fn apply_node_rename(&mut self, node: CodeNodeRef);
}
