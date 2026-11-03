// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeSearchVarInfo.java

use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::visitors::typeinference::i_type_constraint::ITypeConstraint;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::{Shared, SsaVarId};
use crate::java::{JList, JStr, JStrBuilder};

/// Java `private ArgType currentType`: either null, the candidate at an index of
/// `candidate_types` (what `reset`/`nextType` store, held as the index instead of a copy), or a
/// type set from outside (`setCurrentType`/`markResolved`). `candidate_types` is never replaced
/// while a `Candidate` index points into it: every `setCandidateTypes` call is preceded by a
/// `setCurrentType`/`markResolved` on the same info (TypeSearch.fillTypeCandidates).
enum CurrentType {
	None,
	Candidate(u32),
	Explicit(ArgType),
}

/// Java `public class TypeSearchVarInfo` (value type, identity equality).
pub struct TypeSearchVarInfo {
	var: SsaVarId,
	type_resolved: bool,
	current_type: CurrentType,
	candidate_types: Option<JList<ArgType>>,
	current_index: i32,
	constraints: Option<JList<Shared<dyn ITypeConstraint>>>,
}

impl TypeSearchVarInfo {
	pub fn new(var: SsaVarId) -> TypeSearchVarInfo {
		TypeSearchVarInfo {
			var,
			type_resolved: false,
			current_type: CurrentType::None,
			candidate_types: None,
			current_index: -1,
			constraints: None,
		}
	}

	pub fn mark_resolved(&mut self, type_: ArgType) {
		self.current_type = CurrentType::Explicit(type_);
		self.type_resolved = true;
		self.candidate_types = Some(JList::empty_list());
	}

	pub fn reset(&mut self) {
		if self.type_resolved {
			return;
		}
		self.current_index = 0;
		let candidate_types = self.candidate_types.as_ref().expect("NPE: TypeSearchVarInfo.candidateTypes");
		// JAVA: candidateTypes.get(0) throws IndexOutOfBoundsException on an empty list
		let _ = &candidate_types[0];
		self.current_type = CurrentType::Candidate(0);
	}

	/// Switch `currentType` to next candidate
	///
	/// Returns true - if this is the first candidate
	pub fn next_type(&mut self) -> bool {
		if self.type_resolved {
			return false;
		}
		let candidate_types = self.candidate_types.as_ref().expect("NPE: TypeSearchVarInfo.candidateTypes");
		let len = candidate_types.len() as i32;
		// JAVA: `% len` throws ArithmeticException for len == 0; Rust's `%` panics likewise
		self.current_index = self.current_index.wrapping_add(1) % len;
		// JAVA: currentType = candidateTypes.get(currentIndex)
		self.current_type = CurrentType::Candidate(self.current_index as u32);
		self.current_index == 0
	}

	pub fn get_var(&self) -> SsaVarId {
		self.var
	}

	pub fn is_type_resolved(&self) -> bool {
		self.type_resolved
	}

	pub fn set_type_resolved(&mut self, type_resolved: bool) {
		self.type_resolved = type_resolved;
	}

	/// Java `getCurrentType()` (None = null).
	#[inline]
	pub fn get_current_type(&self) -> Option<&ArgType> {
		match &self.current_type {
			CurrentType::None => None,
			CurrentType::Candidate(i) => {
				Some(&self.candidate_types.as_ref().expect("NPE: TypeSearchVarInfo.candidateTypes")[*i as usize])
			}
			CurrentType::Explicit(t) => Some(t),
		}
	}

	pub fn set_current_type(&mut self, current_type: ArgType) {
		self.current_type = CurrentType::Explicit(current_type);
	}

	/// Java returns the stored list (null before it is set; no Java caller reads it then).
	pub fn get_candidate_types(&self) -> &JList<ArgType> {
		self.candidate_types.as_ref().expect("NPE: TypeSearchVarInfo.candidateTypes")
	}

	pub fn set_candidate_types(&mut self, candidate_types: JList<ArgType>) {
		self.candidate_types = Some(candidate_types);
	}

	/// Java returns the stored list (null before it is set; no Java caller reads it then).
	pub fn get_constraints(&self) -> &JList<Shared<dyn ITypeConstraint>> {
		self.constraints.as_ref().expect("NPE: TypeSearchVarInfo.constraints")
	}

	/// Mutable twin of `getConstraints()` (`TypeSearch.addConstraint` adds to the returned list).
	pub fn get_constraints_mut(&mut self) -> &mut JList<Shared<dyn ITypeConstraint>> {
		self.constraints.as_mut().expect("NPE: TypeSearchVarInfo.constraints")
	}

	pub fn set_constraints(&mut self, constraints: JList<Shared<dyn ITypeConstraint>>) {
		self.constraints = Some(constraints);
	}

	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&SSAVar::to_short_string(cx, self.var));
		if self.type_resolved {
			sb.append_str(", resolved type: ").append(&arg_type_to_string(self.get_current_type()));
		} else {
			sb.append_str(", currentType=").append(&arg_type_to_string(self.get_current_type()));
			sb.append_str(", candidateTypes=").append(&candidate_types_to_string(&self.candidate_types));
			sb.append_str(", constraints=").append(&constraints_to_string(cx, &self.constraints));
		}
		sb.build()
	}
}

impl JavaToString for TypeSearchVarInfo {
	/// Java `public String toString()`.
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

/// `String.valueOf(ArgType)`: "null" for null.
fn arg_type_to_string(t: Option<&ArgType>) -> JStr {
	match t {
		Some(t) => t.to_jstring(),
		None => JStr::from("null"),
	}
}

/// `AbstractCollection.toString()` of `List<ArgType>` (or "null").
fn candidate_types_to_string(list: &Option<JList<ArgType>>) -> JStr {
	let Some(list) = list else {
		return JStr::from("null");
	};
	let mut sb = JStrBuilder::new();
	sb.append_char('[' as u16);
	for (i, t) in list.iter().enumerate() {
		if i != 0 {
			sb.append_str(", ");
		}
		sb.append(&t.to_jstring());
	}
	sb.append_char(']' as u16);
	sb.build()
}

/// `AbstractCollection.toString()` of `List<ITypeConstraint>` (or "null").
fn constraints_to_string(cx: &Ctx<'_>, list: &Option<JList<Shared<dyn ITypeConstraint>>>) -> JStr {
	let Some(list) = list else {
		return JStr::from("null");
	};
	// JAVA: each element's toString() (AbstractTypeConstraint.toString, inherited by the anonymous
	// constraints in TypeSearch)
	crate::java::fmt::collection_to_string(list.iter(), |c| c.get_ref().java_to_string(cx))
}
