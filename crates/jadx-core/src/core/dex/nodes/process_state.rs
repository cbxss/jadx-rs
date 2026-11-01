// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/ProcessState.java

use crate::java::util::JavaEnum;
use crate::java::JStr;

/// Java `enum ProcessState`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProcessState {
	NOT_LOADED,
	LOADED,
	PROCESS_STARTED,
	PROCESS_COMPLETE,
	GENERATED_AND_UNLOADED,
}

impl JavaEnum for ProcessState {
	const VALUES: &'static [Self] = &[
		ProcessState::NOT_LOADED,
		ProcessState::LOADED,
		ProcessState::PROCESS_STARTED,
		ProcessState::PROCESS_COMPLETE,
		ProcessState::GENERATED_AND_UNLOADED,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl ProcessState {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			ProcessState::NOT_LOADED => "NOT_LOADED",
			ProcessState::LOADED => "LOADED",
			ProcessState::PROCESS_STARTED => "PROCESS_STARTED",
			ProcessState::PROCESS_COMPLETE => "PROCESS_COMPLETE",
			ProcessState::GENERATED_AND_UNLOADED => "GENERATED_AND_UNLOADED",
		}
	}

	/// Java `Enum.toString()` (not overridden in ProcessState, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}

	/// Java `public boolean isProcessComplete()`.
	pub fn is_process_complete(self) -> bool {
		self == ProcessState::PROCESS_COMPLETE || self == ProcessState::GENERATED_AND_UNLOADED
	}
}

crate::java_to_string_no_cx!(ProcessState);
