// Ported from jadx-core/src/main/java/jadx/api/plugins/options/impl/BaseOptionsParser.java

use crate::java::exceptions::{self, JavaThrowable, ILLEGAL_ARGUMENT_EXCEPTION};
use crate::java::util::HashMap;
use crate::java::{JStr, JStrBuilder};

/// Java `public abstract class BaseOptionsParser implements JadxPluginOptions`.
///
/// Abstract base: its state (`options`) is a struct, and the abstract `parseOptions()` plus the
/// inherited `setOptions` / `getBooleanOption` / `getOption` are the `BaseOptionsParserSubclass`
/// trait. A plugin's options class embeds a `BaseOptionsParser`, implements the trait, and
/// implements `JadxPluginOptions` by delegating to `BaseOptionsParserSubclass::set_options`
/// (fully qualified, since both traits define `set_options`).
///
/// Java declares `implements JadxPluginOptions` and inherits its abstract
/// `getOptionsDescriptions()`, which the Rust base does not implement either. So the static type
/// `BaseOptionsParser` is not a `dyn JadxPluginOptions`; every runtime value is a concrete
/// subclass, which implements both traits. (DIVERGENCES.md entry needed for the static-type
/// relation.)
///
/// Subclasses are open (external plugins), so the virtual call `parseOptions()` from
/// `setOptions` is a trait method call, not a `kind` match (PORTING.md resolved question 2).
#[deprecated(note = "Prefer BasePluginOptionsBuilder as a better way to init and parse options")]
pub struct BaseOptionsParser {
	/// Java `protected Map<String, String> options;` (null until `setOptions` runs).
	pub options: Option<HashMap<JStr, JStr>>,
}

impl BaseOptionsParser {
	/// Java implicit protected constructor: `options` starts as null.
	pub fn new() -> BaseOptionsParser {
		BaseOptionsParser { options: None }
	}
}

/// The members a concrete subclass of the abstract `BaseOptionsParser` inherits or must
/// implement. `base` / `base_mut` expose the embedded `BaseOptionsParser` (Java `this`).
pub trait BaseOptionsParserSubclass {
	/// The embedded base state.
	fn base(&self) -> &BaseOptionsParser;

	/// The embedded base state, mutable.
	fn base_mut(&mut self) -> &mut BaseOptionsParser;

	/// Java `public abstract void parseOptions();` implemented by the subclass.
	fn parse_options(&mut self);

	/// Java inherited `setOptions(Map<String, String> options)` body (`JadxPluginOptions`). The
	/// subclass's `JadxPluginOptions::set_options` delegates here.
	fn set_options(&mut self, options: &HashMap<JStr, JStr>) {
		// JAVA: `this.options = options;` (BaseOptionsParser.java:19) stores the caller's live map.
		// DIVERGENCE (DIVERGENCES.md entry needed): Rust keeps a clone, so later changes to the
		// caller's map are not seen. The only in-tree caller is PluginContext.java:118, passing
		// JadxArgs.pluginOptions, and jadx-core does not mutate it after plugin init; the mutators
		// (JadxProject.java:84/209/214, jadx-gui) are out of scope.
		// JAVA: `setOptions(null)` (a null map) is unrepresentable here; JadxArgs.pluginOptions
		// defaults to `new HashMap<>()` (JadxArgs.java:209) and is never null in-tree.
		self.base_mut().options = Some(options.clone());
		self.parse_options();
	}

	/// Java inherited `public boolean getBooleanOption(String key, boolean defValue)`.
	fn get_boolean_option(&self, key: &JStr, def_value: bool) -> bool {
		// JAVA: `options.get(key)`: `options` is null before `setOptions` → NPE.
		let options = self
			.base()
			.options
			.as_ref()
			.expect("NullPointerException: BaseOptionsParser.options is null");
		// JAVA: a key mapped to a null value also returns `defValue` in Java (`val == null`); a
		// Rust `HashMap<JStr, JStr>` cannot hold a null value. Latent: JadxArgs.pluginOptions is
		// filled only with non-null entries in-tree.
		let val: JStr = match options.get(key) {
			None => return def_value,
			Some(v) => v.clone(),
		};
		let val_lower: JStr = todo!(
			"BaseOptionsParser.java:30: needs crate::java::JStr lowercase with Locale.ROOT (toLowerCase(Locale.ROOT))"
		);
		if val_lower == "yes" || val_lower == "true" {
			return true;
		}
		if val_lower == "no" || val_lower == "false" {
			return false;
		}
		let mut msg = JStrBuilder::new();
		msg.append_str("Unknown value '")
			.append(&val)
			.append_str("' for option '")
			.append(key)
			.append_str("'")
			.append_str(", expect: 'yes' or 'no'");
		exceptions::throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, msg.build()));
	}

	/// Java inherited `public <T> T getOption(String key, Function<String, T> parse, T defValue)`.
	/// `Function<String, T>` → `impl Fn(JStr) -> T` (the parameter is only applied, not stored).
	fn get_option<T>(&self, key: &JStr, parse: impl Fn(JStr) -> T, def_value: T) -> T {
		// JAVA: `options.get(key)`: `options` is null before `setOptions` → NPE.
		let options = self
			.base()
			.options
			.as_ref()
			.expect("NullPointerException: BaseOptionsParser.options is null");
		// JAVA: null-valued entry → `defValue` (see get_boolean_option); not representable here.
		let val: JStr = match options.get(key) {
			None => return def_value,
			Some(v) => v.clone(),
		};
		parse(val)
	}
}
