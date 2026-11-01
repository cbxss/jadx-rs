// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/attributes/PinnedAttribute.java

/// Java `public abstract class PinnedAttribute implements IJadxAttribute`.
///
/// Abstract with no fields and no constructor, so it has no instances. Its only member is the
/// `final` override `keepLoaded()`, which every subclass inherits. The subclasses are stored as
/// `AttrRef<Subclass>` (the subclass rows of TYPES.tsv, e.g. `EncodedValue` and
/// `AnnotationsAttr`; the abstract row is `AttrRef<PinnedAttribute>`). This unit struct is the
/// namespace for the inherited members, in the style of `EmptyAttrStorage`.
pub struct PinnedAttribute;

impl PinnedAttribute {
	/// Java `@Override public final boolean keepLoaded() { return true; }`.
	///
	/// No receiver: the Java body never reads `this`, and an abstract class has no instance to
	/// pass. The body lives only here. Every subclass's `IJadxAttribute::keep_loaded` impl
	/// delegates to this function and does not copy the body; a subclass that omits the
	/// delegation would fall back to the trait default (`false`) and drop its pinned attributes
	/// on unload.
	pub fn keep_loaded() -> bool {
		true
	}
}
