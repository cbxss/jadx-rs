// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/JadxCommentsAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::api::comments_level::CommentsLevel;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::utils::utils;
use crate::ir::context::{Attr, Ctx};
use crate::ir::{AttrRef, Shared};
use crate::java::util::HashSet;
use crate::java::{JList, JStr, JStrBuilder};

/// Java `public static void add(IAttributeNode node, CommentsLevel level, String comment)`.
///
/// Static method, so a free function (PORTING.md). Overload name from OVERLOADS.tsv. `node` is a
/// generic `IAttributeNode` because `get` is generic (`where Self: Sized`).
pub fn add_i_attribute_node_comments_level_string<N: IAttributeNode>(
	node: &mut N,
	level: CommentsLevel,
	comment: JStr,
) {
	init_for(node).get().add_comments_level_string(level, comment);
}

/// Java `private static JadxCommentsAttr initFor(IAttributeNode node)`.
///
/// Returns the attribute handle (Java returns the object; the handle keeps identity).
fn init_for<N: IAttributeNode>(node: &mut N) -> AttrRef<JadxCommentsAttr> {
	let current_attr: Option<AttrRef<JadxCommentsAttr>> =
		node.get::<JadxCommentsAttr>(&a_type::JADX_COMMENTS);
	if let Some(current_attr) = current_attr {
		return current_attr;
	}
	let new_attr: AttrRef<JadxCommentsAttr> = Shared::new(JadxCommentsAttr::new());
	node.add_attr_i_jadx_attribute(new_attr.clone().upcast(|a| a as _));
	new_attr
}

/// Java `public class JadxCommentsAttr implements IJadxAttribute`.
///
/// One `private final Map<CommentsLevel, Set<String>> comments` (OWNERSHIP.tsv: final, attr scope,
/// non-null, `EnumMap`). Iteration order of an `EnumMap` is ordinal order.
pub struct JadxCommentsAttr {
	comments: crate::java::util::EnumMap<CommentsLevel, HashSet<JStr>>,
}

impl JadxCommentsAttr {
	/// Java implicit no-arg constructor: field initializer `new EnumMap<>(CommentsLevel.class)`.
	pub fn new() -> JadxCommentsAttr {
		JadxCommentsAttr {
			comments: crate::java::util::EnumMap::new(),
		}
	}

	/// Java `public void add(CommentsLevel level, String comment)`:
	/// `comments.computeIfAbsent(level, l -> new HashSet<>()).add(comment);`
	pub fn add_comments_level_string(&mut self, level: CommentsLevel, comment: JStr) {
		self.comments.compute_if_absent(level, |_l| HashSet::new()).add(comment);
	}

	/// Java `public List<String> formatAndFilter(CommentsLevel level)`.
	pub fn format_and_filter(&self, level: CommentsLevel) -> JList<JStr> {
		if level == CommentsLevel::NONE || level == CommentsLevel::USER_ONLY {
			return JList::empty_list();
		}
		let mut list: Vec<JStr> = self
			.comments
			.iter()
			.filter(|(k, _)| k.filter(level))
			.flat_map(|(k, v)| {
				let level_name: &'static str = k.name();
				v.iter().map(move |v| {
					let mut sb = JStrBuilder::new();
					sb.append_str("JADX ");
					sb.append_str(level_name);
					sb.append_str(": ");
					sb.append(v);
					sb.build()
				})
			})
			.collect();
		// JAVA: `.sorted()` on String: natural order (`compareTo`), stable.
		list.sort_by(|a, b| a.java_cmp(b));
		// JAVA: `Collectors.toList()` -> ArrayList.
		JList::from(list)
	}

	/// Java `public Map<CommentsLevel, Set<String>> getComments()`: returns the internal map
	/// (live view), so a reference.
	pub fn get_comments(&self) -> &crate::java::util::EnumMap<CommentsLevel, HashSet<JStr>> {
		&self.comments
	}

	/// Java `public IJadxAttrType<JadxCommentsAttr> getAttrType()`: `return AType.JADX_COMMENTS;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::JADX_COMMENTS
	}

	/// Java `public String toString()`:
	/// `"JadxCommentsAttr{\n " + Utils.listToString(comments.entrySet(), "\n ", e -> ...) + '}'`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("JadxCommentsAttr{\n ");
		let entries: JStr = utils::list_to_string_iterable_string_function(
			self.comments.iter(),
			&JStr::from("\n "),
			|(k, v)| {
				let mut e = JStrBuilder::new();
				e.append(&k.to_jstring());
				e.append_str(": \n -> ");
				e.append(&utils::list_to_string_iterable_string_function(
					v.iter(),
					&JStr::from("\n -> "),
					|s: &JStr| s.clone(),
				));
				e.build()
			},
		);
		sb.append(&entries);
		sb.append_char(u16::from(b'}'));
		sb.build()
	}
}

impl IJadxAttribute for JadxCommentsAttr {
	/// Java `@Override public IJadxAttrType<JadxCommentsAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		JadxCommentsAttr::get_attr_type(self)
	}

	/// Inherited `IJadxAttribute.toAttrString()` default: `this.toString()`, which this class
	/// overrides (`to_jstring`).
	fn to_attr_string(&self) -> JStr {
		self.to_jstring()
	}
}

/// Java `Object.getClass()` for this class.
impl crate::java::JavaObject for JadxCommentsAttr {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.attributes.nodes.JadxCommentsAttr"
	}
}

/// Core attribute view (`ir/context.rs` `Attr`): `IJadxAttribute.toAttrString()` ->
/// `this.toString()`; no IR to render, so the cx is unused.
impl Attr for JadxCommentsAttr {
	fn trace(&self, _m: &mut crate::ir::sweep::Marker) {}
	fn to_attr_string_cx(&self, _cx: &Ctx<'_>) -> JStr {
		self.to_jstring()
	}
}

crate::java_to_string_no_cx!(JadxCommentsAttr);

impl std::fmt::Display for JadxCommentsAttr {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
