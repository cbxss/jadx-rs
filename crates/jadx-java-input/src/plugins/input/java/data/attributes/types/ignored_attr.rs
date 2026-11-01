// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/IgnoredAttr.java

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;

/// Java `public class IgnoredAttr implements IJavaAttribute {}` (`@SuppressWarnings("unused")`).
///
/// TYPES.tsv: kind `value`, equality `identity`; an empty marker type with no fields.
// JAVA: the implicit no-arg constructor maps to `Default` / `new()`; identity equality means no
// `PartialEq` derive (compare `Shared` handles by pointer if ever needed).
#[derive(Debug, Default)]
pub struct IgnoredAttr {}

impl IgnoredAttr {
	pub fn new() -> Self {
		Self {}
	}
}

impl IJavaAttribute for IgnoredAttr {}
