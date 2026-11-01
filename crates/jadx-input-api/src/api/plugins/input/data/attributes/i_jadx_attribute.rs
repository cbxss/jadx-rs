// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/attributes/IJadxAttribute.java

use jadx_java::java::JStr;
use jadx_java::java::object::{JavaObject, object_to_string};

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
/// Supertraits per PORTING.md rule 17a: `JavaObject` (un-overridden `toString()` /
/// `getClass()` reads on erased values) and `Any` (downcasts in the attribute bridge).
pub trait IJadxAttribute: JavaObject + std::any::Any {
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
	/// `toString()` (PORTING.md rule 17a: default `object_to_string(self)`). Implementors whose Java
	/// class overrides `toString()` override this method with that text. Core callers must use
	/// `Attr::to_attr_string_cx` (`ir/context.rs`) instead of this cx-free method.
	///
	/// Requirement: an implementor that keeps this default (Java class without a `toString()`
	/// override) must track its identity (`java_object!(..., identity = ...)` with an
	/// `ObjectIdentity` field), because `object_to_string` reads `java_identity_hash()`, whose
	/// untracked default panics instead of yielding Java's `ClassName@hex`.
	fn to_attr_string(&self) -> JStr {
		// JAVA: return this.toString();
		object_to_string(self)
	}
}
