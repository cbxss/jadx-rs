// Ported from jadx-core/src/main/java/jadx/api/data/impl/JadxCodeData.java

use crate::api::data::i_code_comment::ICodeComment;
use crate::api::data::i_code_data::ICodeData;
use crate::api::data::i_code_rename::ICodeRename;
use crate::ir::Shared;
use crate::java::JList;

/// Java `public class JadxCodeData implements ICodeData`.
///
/// TYPES.tsv: scope `value`, equality `identity` (no `equals`/`hashCode` override), so no
/// `PartialEq`; callers hold it as `Shared<dyn ICodeData>` and compare with `ptr_eq`.
/// OWNERSHIP.tsv: `comments` is `List<ICodeComment>` (empty by default) and `renames` is
/// `List<ICodeRename>` (empty by default), both owned by value. `ICodeComment` has identity
/// equality (empty Rust column in TYPES.tsv), so its elements are `Shared` handles. `ICodeRename`
/// elements are `Shared` handles too, matching `ICodeData::get_renames` (visitors such as
/// `CodeRenameVisitor` alias the same element objects, like Java's `clsRenamesMap`).
///
/// Both fields are `JList` (not `Vec`) so that the default `Collections.emptyList()` keeps its
/// `UnsupportedOperationException` on mutation, and so that a list handed to `set_*` keeps its
/// Java list class.
pub struct JadxCodeData {
	/// Java `private List<ICodeComment> comments = Collections.emptyList();`
	comments: JList<Shared<dyn ICodeComment>>,
	/// Java `private List<ICodeRename> renames = Collections.emptyList();`
	renames: JList<Shared<dyn ICodeRename>>,
}

impl JadxCodeData {
	/// Java implicit default constructor (field initializers `Collections.emptyList()`).
	pub fn new() -> JadxCodeData {
		JadxCodeData {
			comments: JList::empty_list(),
			renames: JList::empty_list(),
		}
	}

	/// Java `getComments()`: a live view of the internal list, returned as a slice
	/// (PORTING.md "Lists returned by getters").
	pub fn get_comments(&self) -> &[Shared<dyn ICodeComment>] {
		&self.comments
	}

	/// Java `getComments()` for callers that mutate the returned list (e.g.
	/// `getCodeData().getComments().add(..)` in TestCodeCommentStyle). Returns the owned field, so
	/// `add` on the default list throws UOE like Java.
	pub fn get_comments_mut(&mut self) -> &mut JList<Shared<dyn ICodeComment>> {
		&mut self.comments
	}

	/// Java `setComments(List<ICodeComment> comments)`: stores the caller's list by reference, so
	/// the list is taken by value.
	pub fn set_comments(&mut self, comments: JList<Shared<dyn ICodeComment>>) {
		self.comments = comments;
	}

	/// Java `getRenames()`: a live view of the internal list, returned as a slice.
	pub fn get_renames(&self) -> &[Shared<dyn ICodeRename>] {
		&self.renames
	}

	/// Java `getRenames()` for callers that mutate the returned list (e.g.
	/// `getCodeData().getRenames().add(..)` in IntegrationTest). Returns the owned field, so `add`
	/// on the default list throws UOE like Java.
	pub fn get_renames_mut(&mut self) -> &mut JList<Shared<dyn ICodeRename>> {
		&mut self.renames
	}

	/// Java `setRenames(List<ICodeRename> renames)`: stores the caller's list by reference, so the
	/// list is taken by value.
	pub fn set_renames(&mut self, renames: JList<Shared<dyn ICodeRename>>) {
		self.renames = renames;
	}

	/// Java `isEmpty()`.
	pub fn is_empty(&self) -> bool {
		self.comments.is_empty() && self.renames.is_empty()
	}
}

impl ICodeData for JadxCodeData {
	fn get_comments(&self) -> &[Shared<dyn ICodeComment>] {
		JadxCodeData::get_comments(self)
	}

	fn get_renames(&self) -> &[Shared<dyn ICodeRename>] {
		JadxCodeData::get_renames(self)
	}

	fn is_empty(&self) -> bool {
		JadxCodeData::is_empty(self)
	}
}
