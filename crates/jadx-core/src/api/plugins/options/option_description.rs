// Ported from jadx-core/src/main/java/jadx/api/plugins/options/OptionDescription.java

use std::sync::LazyLock;

use crate::api::plugins::options::option_flag::OptionFlag;
use crate::api::plugins::options::option_type::OptionType;
use crate::java::util::EnumSet;
use crate::java::{JList, JStr};

/// Java `public interface OptionDescription`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`). Its
/// TYPES.tsv row has scope `value`, equality `identity` and an empty Rust column, so a stored or
/// returned reference to an `OptionDescription` is `Shared<dyn OptionDescription>` (PORTING.md
/// rule 9).
///
/// Implementors: `OptionData` and `impl_::JadxOptionDescription`.
///
/// Overloads (OVERLOADS.tsv): `defaultValue` -> `default_value`; `values`, `name` and
/// `description` keep their plain snake_case names. Members are in Java order.
///
/// Null: the interface has no `@NotNull`, and plugin implementations are third-party Java, so
/// `name`, `description` and `values` are `Option` (JadxPluginManager.verifyOptions checks each for
/// null).
pub trait OptionDescription {
	/// Java `String name()`: option name.
	fn name(&self) -> Option<&JStr>;

	/// Java `String description()`: option description.
	fn description(&self) -> Option<&JStr>;

	/// Java `List<String> values()`: possible values. Empty if not a limited set.
	/// Returned owned: `OptionData` computes a new list on each call (PORTING.md rule 6).
	fn values(&self) -> Option<JList<JStr>>;

	/// Java `@Nullable String defaultValue()`: default value. `None` if required.
	/// Returned owned: `OptionData` computes the string on each call (PORTING.md rule 6).
	fn default_value(&self) -> Option<JStr>;

	/// Java `default OptionType getType()`: option value type, `STRING` unless overridden.
	fn get_type(&self) -> OptionType {
		OptionType::STRING
	}

	/// Java `default Set<OptionFlag> getFlags()`: `Collections.emptySet()`, a shared immutable
	/// empty set. Borrowed from a static, so callers can't mutate it (as with the JDK set).
	fn get_flags(&self) -> &EnumSet<OptionFlag> {
		static EMPTY: LazyLock<EnumSet<OptionFlag>> = LazyLock::new(EnumSet::none_of);
		&EMPTY
	}
}
