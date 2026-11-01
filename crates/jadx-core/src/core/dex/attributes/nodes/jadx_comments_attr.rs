// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/JadxCommentsAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::api::comments_level::CommentsLevel;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::ir::context::Attr;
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
/// non-null, `EnumMap`). Iteration order of an `EnumMap` is ordinal order. The EnumMap type is not
/// yet in the shared core (`crate::java::util`), so every body that builds or iterates the map is a
/// `todo!` (see the report's guide_gaps).
pub struct JadxCommentsAttr {
	comments: crate::java::util::EnumMap<CommentsLevel, HashSet<JStr>>,
}

impl JadxCommentsAttr {
	/// Java implicit no-arg constructor: field initializer `new EnumMap<>(CommentsLevel.class)`.
	pub fn new() -> JadxCommentsAttr {
		JadxCommentsAttr {
			comments: todo!(
				"JadxCommentsAttr.java:31: needs crate::java::util::EnumMap::new (EnumMap<>(CommentsLevel.class))"
			),
		}
	}

	/// Java `public void add(CommentsLevel level, String comment)`:
	/// `comments.computeIfAbsent(level, l -> new HashSet<>()).add(comment);`
	pub fn add_comments_level_string(&mut self, level: CommentsLevel, comment: JStr) {
		let _ = (level, comment);
		todo!(
			"JadxCommentsAttr.java:34-36: needs crate::java::util::EnumMap::compute_if_absent for computeIfAbsent(level, l -> new HashSet<>()).add(comment)"
		)
	}

	/// Java `public List<String> formatAndFilter(CommentsLevel level)`.
	pub fn format_and_filter(&self, level: CommentsLevel) -> JList<JStr> {
		if level == CommentsLevel::NONE || level == CommentsLevel::USER_ONLY {
			return JList::empty_list();
		}
		todo!(
			"JadxCommentsAttr.java:38-52: needs crate::java::util::EnumMap iteration; stream: filter(e -> e.getKey().filter(level)), flatMap to \"JADX \" + level name + \": \" + v, sorted() by java_cmp, collect to ArrayList"
		)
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
		let entries: JStr = todo!(
			"JadxCommentsAttr.java:82-86: needs crate::java::util::EnumMap entrySet iteration for Utils.listToString(entries, \"\\n \", e -> e.getKey() + \": \\n -> \" + Utils.listToString(e.getValue(), \"\\n -> \"))"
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

/// Core attribute view (`ir/context.rs` `Attr`): no IR to render, so the default
/// `to_attr_string_cx` applies.
impl Attr for JadxCommentsAttr {}

crate::java_to_string_no_cx!(JadxCommentsAttr);

impl std::fmt::Display for JadxCommentsAttr {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
