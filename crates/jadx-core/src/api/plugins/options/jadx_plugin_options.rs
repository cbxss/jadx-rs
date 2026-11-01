// Ported from jadx-core/src/main/java/jadx/api/plugins/options/JadxPluginOptions.java

use crate::api::plugins::options::option_description::OptionDescription;
use crate::ir::Shared;
use crate::java::util::HashMap;
use crate::java::util::JList;
use crate::java::JStr;

/// Java `public interface JadxPluginOptions`.
///
/// Interface with open implementors (`BaseOptionsParser`, `BasePluginOptionsBuilder`,
/// `DexInputOptions`), so it is a `trait` (PORTING.md Java -> Rust patterns). Its TYPES.tsv row
/// has scope `value`, equality `identity` and an empty Rust column, so the `OptionDescription`
/// values it returns are `Shared<dyn OptionDescription>` handles (PORTING.md rule 9).
/// `List<OptionDescription>` is a `JList` of those handles (PORTING.md: `ArrayList` / `List` ->
/// `JList<T>`). `Map<String, String>` is a `java::util::HashMap<JStr, JStr>`.
///
/// No fields, no default methods and no overloads (OVERLOADS.tsv has no row for this interface),
/// so every member keeps its plain snake_case name. Members are in Java order.
pub trait JadxPluginOptions {
	/// Java `void setOptions(Map<String, String> options)`: apply the option values to this
	/// plugin.
	///
	/// DIVERGENCE (DIVERGENCES.md entry needed, `BaseOptionsParser.setOptions`): Java's
	/// `BaseOptionsParser` stores the caller's live map (`this.options = options`) and reads it
	/// later in `getBooleanOption` / `getOption`. A borrowed parameter cannot be retained, so an
	/// implementor that keeps the map keeps a snapshot clone; later changes to the caller's map are
	/// not seen. No in-repo caller mutates the map after `setOptions`, and `BaseOptionsParser` is
	/// deprecated with no in-repo subclasses.
	fn set_options(&mut self, options: &HashMap<JStr, JStr>);

	/// Java `List<OptionDescription> getOptionsDescriptions()`: describe the options this plugin
	/// accepts.
	///
	/// Returns `None` where Java returns `null`. External plugins are implementors of this
	/// interface, so real Java code can return null, and `JadxPluginManager.verifyOptions` checks
	/// for it (`Null option descriptions in plugin id: ...`). Implementors that never return null
	/// (`BasePluginOptionsBuilder`) return `Some`. The list is a borrow of the implementor's
	/// internal list (PORTING.md rule 6): Java's `Collections.unmodifiableList(options)` is a live
	/// read-only view, so the borrow gives the same visibility and the type forbids mutation.
	fn get_options_descriptions(&self) -> Option<&JList<Shared<dyn OptionDescription>>>;
}
