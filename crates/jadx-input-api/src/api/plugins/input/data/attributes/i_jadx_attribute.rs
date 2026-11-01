// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/attributes/IJadxAttribute.java

use jadx_java::java::JStr;

use crate::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;

/// Java `public interface IJadxAttribute`: jadx attribute, custom data container that can be added
/// to most jadx nodes.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`). TYPES.tsv:
/// scope `attr`, Rust type `AttrRef<IJadxAttribute>` (the `AttrRef<dyn IJadxAttribute>` form is used
/// by callers), equality `identity|java`.
///
/// No fields and no constants. None of the members is overloaded in OVERLOADS.tsv, so each keeps
/// its plain snake_case name. No `cx`/`root` is needed: these are input-API accessors.
pub trait IJadxAttribute {
	/// Java `IJadxAttrType<? extends IJadxAttribute> getAttrType()`: the attribute type key
	/// (`AttrTypeKey`, PORTING.md rule 9). Abstract in Java, so no default.
	fn get_attr_type(&self) -> AttrTypeKey;

	/// Java `default boolean keepLoaded()`: mark type to skip unloading on node unload event.
	///
	/// Overridden by `PinnedAttribute` subclasses via `PinnedAttribute::keep_loaded()`.
	fn keep_loaded(&self) -> bool {
		false
	}

	/// Java `default String toAttrString() { return this.toString(); }`.
	///
	/// The Java default delegates to `Object.toString()` for any implementor that does not override
	/// `toString()`, which is identity-hash based (`ClassName@hex`) and not reproducible. Implementors
	/// whose Java class overrides `toString()` override this method with that text. Core callers
	/// must use `Attr::to_attr_string_cx` (`ir/context.rs`) instead of this cx-free method.
	fn to_attr_string(&self) -> JStr {
		todo!(
			"IJadxAttribute.java:17-19: default toAttrString() delegates to this.toString(); \
			 Object.toString() default is identity-hash based and not reproducible, and the \
			 implementor did not override toString()/toAttrString()"
		)
	}
}
