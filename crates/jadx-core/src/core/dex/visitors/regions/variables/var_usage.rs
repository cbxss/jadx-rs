// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/variables/VarUsage.java

use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::visitors::regions::variables::use_place::UsePlace;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::ids::SsaVarId;
use crate::java::{JList, JStr, JStrBuilder};

/// Java `class VarUsage` (package-private; ported `pub` for the sibling visitors).
///
/// Value type (TYPES.tsv scope `value`, equality `identity`): held by value inside the owning
/// `IndexMap<SsaVarId, VarUsage>` of `CollectUsageRegionVisitor`. Never compared with `equals`.
///
/// Fields per OWNERSHIP.tsv:
/// - `VarUsage.var`: `SSAVar` (final, null check) -> `Option<SsaVarId>` (body scope).
/// - `VarUsage.assigns`: `List<UsePlace>` (concrete `ArrayList`) -> `JList<UsePlace>`. OWNERSHIP.tsv's
///   `Vec<UsePlace>` entry is overridden by the PORTING.md ArrayList/List -> `JList<T>` rule (modCount,
///   UOE on unmodifiable lists); the generated table is not hand-edited.
/// - `VarUsage.uses`: `List<UsePlace>` (concrete `ArrayList`) -> `JList<UsePlace>`, same override.
#[derive(Debug)]
pub struct VarUsage {
	var: Option<SsaVarId>,
	assigns: JList<UsePlace>,
	uses: JList<UsePlace>,
}

impl VarUsage {
	/// Java `VarUsage(SSAVar var)`: `assigns` and `uses` are `new ArrayList<>(3)`.
	pub fn new(var: Option<SsaVarId>) -> VarUsage {
		VarUsage {
			var,
			assigns: JList::with_capacity(3),
			uses: JList::with_capacity(3),
		}
	}

	/// Java `public SSAVar getVar()`.
	pub fn get_var(&self) -> Option<SsaVarId> {
		self.var
	}

	/// Java `public List<UsePlace> getAssigns()`: live view of the internal list.
	pub fn get_assigns(&self) -> &JList<UsePlace> {
		&self.assigns
	}

	/// Mutable twin of `getAssigns()` for callers that add to the returned list.
	pub fn get_assigns_mut(&mut self) -> &mut JList<UsePlace> {
		&mut self.assigns
	}

	/// Java `public List<UsePlace> getUses()`: live view of the internal list.
	pub fn get_uses(&self) -> &JList<UsePlace> {
		&self.uses
	}

	/// Mutable twin of `getUses()` for callers that add to the returned list.
	pub fn get_uses_mut(&mut self) -> &mut JList<UsePlace> {
		&mut self.uses
	}

	/// Java `@Override public String toString()`:
	/// `'{' + (var == null ? "-" : var.toShortString()) + ", a:" + assigns + ", u:" + uses + '}'`.
	/// Takes `cx` because `SSAVar.toShortString` and the `UsePlace` elements render IR.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_char(b'{' as u16);
		match self.var {
			None => {
				sb.append_str("-");
			}
			Some(var) => {
				sb.append(&SSAVar::to_short_string(cx, var));
			}
		}
		sb.append_str(", a:");
		sb.append(&use_place_list_to_jstring(cx, &self.assigns));
		sb.append_str(", u:");
		sb.append(&use_place_list_to_jstring(cx, &self.uses));
		sb.append_char(b'}' as u16);
		sb.build()
	}
}

/// Java `AbstractCollection.toString()` for an `ArrayList<UsePlace>`: `"[" + elements joined by ", " + "]"`,
/// each element rendered with its own `toString()`. The "(this Collection)" self-reference case cannot
/// occur here because the elements are `UsePlace`, never the list itself.
fn use_place_list_to_jstring(cx: &Ctx<'_>, list: &JList<UsePlace>) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append_char(b'[' as u16);
	for (i, e) in list.iter().enumerate() {
		if i != 0 {
			sb.append_str(", ");
		}
		sb.append(&e.java_to_string(cx));
	}
	sb.append_char(b']' as u16);
	sb.build()
}

/// `public class VarUsage` used as a `T` inside another structure (`JavaToString` contract).
impl JavaToString for VarUsage {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
