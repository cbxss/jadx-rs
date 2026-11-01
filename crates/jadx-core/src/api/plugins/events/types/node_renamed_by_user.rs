// Ported from jadx-core/src/main/java/jadx/api/plugins/events/types/NodeRenamedByUser.java

use std::any::Any;

use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::api::plugins::events::i_jadx_event::IJadxEvent;
use crate::api::plugins::events::jadx_event_type::JadxEventType;
use crate::api::plugins::events::jadx_events::NODE_RENAMED_BY_USER;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::Shared;
use crate::java::{JStr, JStrBuilder};

/// Java `public class NodeRenamedByUser implements IJadxEvent`.
///
/// Value class with `identity` equality (TYPES.tsv): no `PartialEq` is declared.
/// `node` is `ICodeNodeRef` (TYPES.tsv `ref-enum` -> `CodeNodeRef`), final and never null.
/// `renameNode` is `@Nullable Object`; the only writer in the whole repository is jadx-gui
/// `RenameDialog`, which passes its `JRenameNode` (a jadx-gui type, out of jadx-core scope), so
/// the OBJECT_TYPE enum cannot be enumerated here and the value is held as an erased `Shared`
/// handle (see the `rename_node` field doc).
pub struct NodeRenamedByUser {
	node: CodeNodeRef,
	old_name: JStr,
	new_name: JStr,
	/// Java `private @Nullable Object renameNode` — "Optional JRenameNode instance".
	/// `Option` because Java defaults it to null. The concrete type is the jadx-gui
	/// `JRenameNode` (out of jadx-core scope); held as an erased `Shared` handle (`Send + Sync`:
	/// the event is sent to the events thread pool).
	rename_node: Option<Shared<dyn Any + Send + Sync>>,
	/// Java `private boolean resetName = false` — "Request reset name to original".
	reset_name: bool,
}

impl NodeRenamedByUser {
	/// Java `public NodeRenamedByUser(ICodeNodeRef node, String oldName, String newName)`.
	pub fn new(node: CodeNodeRef, old_name: JStr, new_name: JStr) -> NodeRenamedByUser {
		NodeRenamedByUser {
			node,
			old_name,
			new_name,
			rename_node: None,
			reset_name: false,
		}
	}

	/// Java `public ICodeNodeRef getNode()`.
	pub fn get_node(&self) -> &CodeNodeRef {
		&self.node
	}

	/// Java `public String getOldName()`.
	pub fn get_old_name(&self) -> &JStr {
		&self.old_name
	}

	/// Java `public String getNewName()`.
	pub fn get_new_name(&self) -> &JStr {
		&self.new_name
	}

	/// Java `public Object getRenameNode()`. `None` is Java's null.
	pub fn get_rename_node(&self) -> Option<&Shared<dyn Any + Send + Sync>> {
		self.rename_node.as_ref()
	}

	/// Java `public void setRenameNode(Object renameNode)`. `None` is Java's null.
	pub fn set_rename_node(&mut self, rename_node: Option<Shared<dyn Any + Send + Sync>>) {
		self.rename_node = rename_node;
	}

	/// Java `public boolean isResetName()`.
	pub fn is_reset_name(&self) -> bool {
		self.reset_name
	}

	/// Java `public void setResetName(boolean resetName)`.
	pub fn set_reset_name(&mut self, reset_name: bool) {
		self.reset_name = reset_name;
	}

	/// Java `public JadxEventType<NodeRenamedByUser> getType()`: returns
	/// `JadxEvents.NODE_RENAMED_BY_USER`. The constant is a shared `JadxEventType` handle, so the
	/// clone keeps identity (PORTING.md: value types compared with `==`).
	pub fn get_type(&self) -> Shared<JadxEventType> {
		(*NODE_RENAMED_BY_USER).clone()
	}

	/// Java `public String toString()`:
	/// `"NodeRenamedByUser{" + node + ", '" + oldName + "' -> '" + newName + '\'' + (resetName ?
	/// ", reset name" : "") + '}'`. Renders `node`, which needs the root, so it takes `cx`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let node_str = self.node.to_jstring(&*cx.root);
		let mut sb = JStrBuilder::new();
		sb.append_str("NodeRenamedByUser{")
			.append(&node_str)
			.append_str(", '")
			.append(&self.old_name)
			.append_str("' -> '")
			.append(&self.new_name)
			.append_char('\'' as u16);
		if self.reset_name {
			sb.append_str(", reset name");
		}
		sb.append_char('}' as u16);
		sb.build()
	}
}

impl JavaToString for NodeRenamedByUser {
	/// `"" + obj` on a `NodeRenamedByUser` -> `toString()`.
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

impl IJadxEvent for NodeRenamedByUser {
	/// Java `JadxEventType<NodeRenamedByUser> getType()` (see `get_type` above).
	fn get_type(&self) -> Shared<JadxEventType> {
		NodeRenamedByUser::get_type(self)
	}
}
