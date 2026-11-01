// Ported from jadx-core/src/main/java/jadx/api/plugins/options/impl/JadxOptionDescription.java

use crate::api::plugins::options::option_description::OptionDescription;
use crate::api::plugins::options::option_flag::OptionFlag;
use crate::api::plugins::options::option_type::OptionType;
use crate::java::jstr::{JStr, JStrBuilder};
use crate::java::JList;
use crate::java::util::EnumSet;

/// Java `public static JadxOptionDescription booleanOption(String name, String desc, boolean defaultValue)`.
pub fn boolean_option(name: JStr, desc: JStr, default_value: bool) -> JadxOptionDescription {
	JadxOptionDescription::new_string_string_string_list_option_type(
		name,
		desc,
		Some(JStr::from(if default_value { "yes" } else { "no" })),
		vec![JStr::from("yes"), JStr::from("no")],
		OptionType::BOOLEAN,
	)
}

/// Java `public class JadxOptionDescription implements OptionDescription`.
/// TYPES.tsv: scope `value`, equality `identity` (no `equals`/`hashCode` override, so no
/// `PartialEq`; a stored reference is `Shared<dyn OptionDescription>`).
pub struct JadxOptionDescription {
	name: JStr,
	desc: JStr,
	/// `@Nullable`
	default_value: Option<JStr>,
	/// Java `List<String>` stored by reference from the caller (taken by ownership here).
	values: Vec<JStr>,
	r#type: OptionType,
	/// Java `EnumSet.noneOf(OptionFlag.class)`.
	flags: EnumSet<OptionFlag>,
}

impl JadxOptionDescription {
	/// Java `JadxOptionDescription(String name, String desc, @Nullable String defaultValue, List<String> values)`.
	pub fn new_string_string_string_list(
		name: JStr,
		desc: JStr,
		default_value: Option<JStr>,
		values: Vec<JStr>,
	) -> JadxOptionDescription {
		JadxOptionDescription::new_string_string_string_list_option_type(name, desc, default_value, values, OptionType::STRING)
	}

	/// Java `JadxOptionDescription(String name, String desc, @Nullable String defaultValue, List<String> values, OptionType type)`.
	pub fn new_string_string_string_list_option_type(
		name: JStr,
		desc: JStr,
		default_value: Option<JStr>,
		values: Vec<JStr>,
		r#type: OptionType,
	) -> JadxOptionDescription {
		JadxOptionDescription {
			name,
			desc,
			default_value,
			values,
			r#type,
			flags: EnumSet::none_of(),
		}
	}
}

impl OptionDescription for JadxOptionDescription {
	/// Java `public String name()`. The trait models a nullable name (third-party impls); this
	/// implementation always has one.
	fn name(&self) -> Option<&JStr> {
		Some(&self.name)
	}

	/// Java `public String description()`.
	fn description(&self) -> Option<&JStr> {
		Some(&self.desc)
	}

	/// Java `public @Nullable String defaultValue()`. The trait returns an owned string.
	fn default_value(&self) -> Option<JStr> {
		self.default_value.clone()
	}

	/// Java `public List<String> values()`: the trait returns an owned list (PORTING.md rule 6);
	/// no Java caller mutates the returned list.
	fn values(&self) -> Option<JList<JStr>> {
		Some(JList::from(self.values.clone()))
	}

	/// Java `public OptionType getType()`.
	fn get_type(&self) -> OptionType {
		self.r#type
	}

	/// Java `public Set<OptionFlag> getFlags()`.
	fn get_flags(&self) -> &EnumSet<OptionFlag> {
		&self.flags
	}
}

impl JadxOptionDescription {
	/// Java `public JadxOptionDescription withFlag(OptionFlag flag)`: returns `this` for chaining.
	/// Builder-by-value so `boolean_option(..).with_flag(f)` yields the object to store (Java only
	/// chains it on a fresh, not-yet-aliased object).
	pub fn with_flag(mut self, flag: OptionFlag) -> Self {
		self.flags.add(flag);
		self
	}

	/// Java `public JadxOptionDescription withFlags(OptionFlag... flags)`: varargs → slice.
	pub fn with_flags(mut self, flags: &[OptionFlag]) -> Self {
		// Collections.addAll(this.flags, flags)
		for &flag in flags {
			self.flags.add(flag);
		}
		self
	}

	/// Java `toString()`: `"OptionDescription{" + desc + ", values=" + values + '}'`.
	/// `values` is rendered as `AbstractCollection.toString` (`[a, b]`).
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("OptionDescription{");
		sb.append(&self.desc);
		sb.append_str(", values=");
		sb.append_char(b'[' as u16);
		for (i, v) in self.values.iter().enumerate() {
			if i != 0 {
				sb.append_str(", ");
			}
			sb.append(v);
		}
		sb.append_char(b']' as u16);
		sb.append_char(b'}' as u16);
		sb.build()
	}
}

crate::java_to_string_no_cx!(JadxOptionDescription);
