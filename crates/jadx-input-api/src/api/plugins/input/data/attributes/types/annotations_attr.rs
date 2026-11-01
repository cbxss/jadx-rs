// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/attributes/types/AnnotationsAttr.java

use std::fmt;

use jadx_java::java::util::HashMap;
use jadx_java::java::{JList, JStr, JStrBuilder};
use jadx_java::shared::{AttrRef, Shared};

use crate::api::plugins::input::data::annotations::annotation_visibility::AnnotationVisibility;
use crate::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use crate::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use crate::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use crate::api::plugins::input::data::attributes::jadx_attr_type;
use crate::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;

/// Java `public class AnnotationsAttr extends PinnedAttribute`.
///
/// Class with one `private final Map<String, IAnnotation> map` (OWNERSHIP.tsv: `Map<String,
/// IAnnotation>`, Rust `java_util::HashMap<JStr, IAnnotation>`). `IAnnotation` is an interface with
/// `identity` equality and an empty Rust column in TYPES.tsv, so its values are held as
/// `Shared<dyn IAnnotation>` (PORTING.md "Handles the tables leave implicit", item 9). The map is
/// non-null, so it is not `Option`. The superclass `PinnedAttribute` has no fields, so it adds
/// nothing to the struct. Stored as `AttrRef<AnnotationsAttr>` (TYPES.tsv: equality `identity`, no
/// `equals` / `hashCode` override, so no `PartialEq` is derived).
pub struct AnnotationsAttr {
	map: HashMap<JStr, Shared<dyn IAnnotation>>,
}

jadx_java::java_object!(AnnotationsAttr, "jadx.api.plugins.input.data.attributes.types.AnnotationsAttr");

impl AnnotationsAttr {
	/// Java `public static @Nullable AnnotationsAttr pack(List<IAnnotation> annotationList)`.
	///
	/// `None` is Java's `null`: the list is empty, or every annotation is `SYSTEM`-visibility. The
	/// returned attribute is the object type `AttrRef<AnnotationsAttr>` (TYPES.tsv), so the
	/// `new` result is wrapped here, as Java's returned reference would be.
	pub fn pack(annotation_list: &[Shared<dyn IAnnotation>]) -> Option<AttrRef<AnnotationsAttr>> {
		if annotation_list.is_empty() {
			return None;
		}
		let mut ann_map: HashMap<JStr, Shared<dyn IAnnotation>> =
			HashMap::with_capacity(annotation_list.len());
		for ann in annotation_list {
			if ann.get().get_visibility() != AnnotationVisibility::SYSTEM {
				let class = ann.get().get_annotation_class();
				ann_map.insert(class, ann.clone());
			}
		}
		if ann_map.is_empty() {
			return None;
		}
		Some(AttrRef::new(AnnotationsAttr::new(ann_map)))
	}

	/// Java `public AnnotationsAttr(Map<String, IAnnotation> map)`. Single constructor, so the name
	/// is `new`. The map is taken by value: the Java field is only assigned from the parameter, and
	/// `pack` hands over its own freshly built map.
	pub fn new(map: HashMap<JStr, Shared<dyn IAnnotation>>) -> AnnotationsAttr {
		AnnotationsAttr { map }
	}

	/// Java `public @Nullable IAnnotation get(String className)`: `map.get(className)`.
	///
	/// `None` is Java's `null`. Returns a handle to the same annotation object (Java returns the
	/// stored reference), so the result is a clone of the handle.
	pub fn get(&self, class_name: &JStr) -> Option<Shared<dyn IAnnotation>> {
		self.map.get(class_name).cloned()
	}

	/// Java `public Collection<IAnnotation> getAll()`: `map.values()`, a live view of the internal
	/// values. Returned as an iterator over the stored handles (PORTING.md "getter returning an
	/// internal list (live view)"); the view cannot outlive `&self`, as Java's cannot outlive a
	/// later mutation of the map without observing it.
	pub fn get_all(&self) -> impl Iterator<Item = &Shared<dyn IAnnotation>> {
		self.map.values()
	}

	/// Java `public List<IAnnotation> getList()`:
	/// `map.isEmpty() ? Collections.emptyList() : new ArrayList<>(map.values())`.
	///
	/// The empty branch is an immutable JDK list (`JList::empty_list()`, rule 6). The non-empty
	/// branch is a new `ArrayList` the caller may mutate, holding the same annotation handles.
	pub fn get_list(&self) -> JList<Shared<dyn IAnnotation>> {
		if self.map.is_empty() {
			JList::empty_list()
		} else {
			JList::from(self.map.values().cloned().collect::<Vec<_>>())
		}
	}

	/// Java `public int size()`: `map.size()`.
	pub fn size(&self) -> i32 {
		self.map.len() as i32
	}

	/// Java `public boolean isEmpty()`: `map.isEmpty()`.
	pub fn is_empty(&self) -> bool {
		self.map.is_empty()
	}

	/// Java `public String toString()`: `map.toString()`, i.e. `AbstractMap.toString()`:
	/// `"{" + key=value entries joined by ", " + "}"`, `"{}"` when empty. Entries iterate in
	/// `java::util::HashMap` order, as Java's do. Keys are non-null `String`s.
	///
	/// Each value is `String.valueOf(value)`, a virtual call to the implementor's `toString()`
	/// (`JadxAnnotation.toString()` renders `Annotation{visibility, type=…, values=…}`). The
	/// `IAnnotation` trait has no `to_jstring` member yet, so the value text is a `todo!`. The
	/// panic is reached only when the map is non-empty, as the Java call would be.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_char('{' as u16);
		for (i, (key, _value)) in self.map.iter().enumerate() {
			if i > 0 {
				sb.append_str(", ");
			}
			sb.append(key);
			sb.append_char('=' as u16);
			let value_text: JStr = todo!(
				"AnnotationsAttr.java:67-68: AbstractMap.toString() calls the virtual IAnnotation.toString() (JadxAnnotation.toString); the IAnnotation trait has no to_jstring member"
			);
			sb.append(&value_text);
		}
		sb.append_char('}' as u16);
		sb.build()
	}
}

impl IJadxAttribute for AnnotationsAttr {
	/// Java `public JadxAttrType<AnnotationsAttr> getAttrType() { return JadxAttrType.ANNOTATION_LIST; }`.
	fn get_attr_type(&self) -> AttrTypeKey {
		*jadx_attr_type::ANNOTATION_LIST
	}

	/// Inherited `final` `PinnedAttribute.keepLoaded()` (returns `true`), delegated per the
	/// `PinnedAttribute` port.
	fn keep_loaded(&self) -> bool {
		PinnedAttribute::keep_loaded()
	}

	/// Java `IJadxAttribute.toAttrString()` default: `this.toString()`, which this class overrides.
	fn to_attr_string(&self) -> JStr {
		self.to_jstring()
	}
}

impl fmt::Display for AnnotationsAttr {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
