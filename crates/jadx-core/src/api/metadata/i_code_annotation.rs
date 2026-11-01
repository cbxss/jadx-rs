// Ported from jadx-core/src/main/java/jadx/api/metadata/ICodeAnnotation.java

use std::any::Any;

use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;

/// Java `interface ICodeAnnotation`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`). Its
/// TYPES.tsv row has equality `identity|java` and an empty Rust column, so a stored reference to
/// an `ICodeAnnotation` is `Shared<dyn ICodeAnnotation>` (PORTING.md rule 9).
/// The only method reads no IR and no fields of the object beyond what the implementor stores,
/// so it takes `&self`.
///
/// `Any` is a supertrait so that Java's casts of an annotation to its concrete type
/// (`(ClassNode) ann`, `ann instanceof ICodeNodeRef`, ...) become `Shared::downcast::<T>(|a| a)`
/// (see `crates/jadx-java/src/shared.rs`). Implementors of root-node kinds (`ClassNode`,
/// `MethodNode`, `FieldNode`, `PackageNode`) are stored in the `Shared<dyn ICodeAnnotation>` the
/// way their own ported files define; Java's `ann.toString()` on a concrete implementor is that
/// type's `JavaToString`.
pub trait ICodeAnnotation: Any {
	/// Java `AnnType getAnnType()`.
	fn get_ann_type(&self) -> AnnType;

	/// Java `ann.getClass().getName()` for the implementor, used where Java concatenates
	/// `ann.getClass()` into a message (`"class " + name`, JadxDecompiler.java:637). Each
	/// implementor returns its literal Java FQN, e.g. `jadx.api.metadata.annotations.NodeEnd`.
	fn java_class_name(&self) -> &'static str;
}

/// Java `enum ICodeAnnotation.AnnType` (nested in the interface, so it lives in the same file).
/// Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnnType {
	CLASS,
	FIELD,
	METHOD,
	PKG,
	VAR,
	VAR_REF,
	DECLARATION,
	OFFSET,
	/// class or method body end
	END,
}

impl JavaEnum for AnnType {
	const VALUES: &'static [Self] = &[
		AnnType::CLASS,
		AnnType::FIELD,
		AnnType::METHOD,
		AnnType::PKG,
		AnnType::VAR,
		AnnType::VAR_REF,
		AnnType::DECLARATION,
		AnnType::OFFSET,
		AnnType::END,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl AnnType {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			AnnType::CLASS => "CLASS",
			AnnType::FIELD => "FIELD",
			AnnType::METHOD => "METHOD",
			AnnType::PKG => "PKG",
			AnnType::VAR => "VAR",
			AnnType::VAR_REF => "VAR_REF",
			AnnType::DECLARATION => "DECLARATION",
			AnnType::OFFSET => "OFFSET",
			AnnType::END => "END",
		}
	}

	/// Java `Enum.toString()` (not overridden in AnnType, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

crate::java_to_string_no_cx!(AnnType);
