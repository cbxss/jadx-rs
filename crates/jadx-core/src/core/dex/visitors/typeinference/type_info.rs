// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeInfo.java

use crate::core::dex::instructions::args::arg_type::{ArgType, UNKNOWN};
use crate::core::dex::visitors::typeinference::i_type_bound::TypeBoundKey;
use crate::ir::context::Ctx;
use crate::java::jstr::{JStr, JStrBuilder};

/// Java `public class TypeInfo`: the current type of a variable plus the bounds collected for it.
/// Value class (identity equality, TYPES.tsv), so no `PartialEq`/`JavaHash`.
pub struct TypeInfo {
	/// Java `private ArgType type = ArgType.UNKNOWN;`
	type_: ArgType,
	/// Java `private final Set<ITypeBound> bounds = new LinkedHashSet<>();`
	/// (bound objects shared across TypeInfos; stored as `TypeBounds`, PORTING.md 23 M4.)
	bounds: TypeBounds,
}

// Layout check (PORTING.md 23 M4): `TypeBounds` is a plain `Vec` (24 B) instead of an `IndexSet`.
const _: () = assert!(std::mem::size_of::<TypeInfo>() == 32);

/// Java `LinkedHashSet<ITypeBound>` as used by `TypeInfo.bounds`: insertion order plus
/// `equals`-based de-duplication, stored as a `Vec` with a linear `equals` scan on insert
/// (PORTING.md 23 M4). A variable holds only a handful of bounds, so the scan is cheaper than
/// hashing and the storage is a third of an `IndexSet`. `TypeBoundKey`'s `Hash` is consistent with
/// its `Eq` (the bound classes' `equals`/`hashCode` read only final fields), so de-duplication is
/// the same as the hash set's.
#[derive(Clone, Default)]
pub struct TypeBounds(Vec<TypeBoundKey>);

impl TypeBounds {
	/// Java `Set.add(e)`: appends `e` unless an equal element is present; returns whether it was added.
	pub fn insert(&mut self, key: TypeBoundKey) -> bool {
		if self.0.contains(&key) {
			return false;
		}
		// Most vars hold 1-3 bounds: grow one slot at a time up to 4, then by doubling (`Vec`'s
		// own first growth jumps straight to 4 slots).
		let cap = self.0.capacity();
		if self.0.len() == cap && cap < 4 {
			self.0.reserve_exact(1);
		}
		self.0.push(key);
		true
	}

	/// Java `Set.clear()`.
	pub fn clear(&mut self) {
		self.0.clear();
	}

	/// Java `Set.size()`.
	pub fn len(&self) -> usize {
		self.0.len()
	}

	/// Java `Set.isEmpty()`.
	pub fn is_empty(&self) -> bool {
		self.0.is_empty()
	}

	/// Java `Set.iterator()`: insertion order.
	pub fn iter(&self) -> std::slice::Iter<'_, TypeBoundKey> {
		self.0.iter()
	}

	/// The elements in insertion order.
	pub fn as_slice(&self) -> &[TypeBoundKey] {
		&self.0
	}
}

impl<'a> IntoIterator for &'a TypeBounds {
	type Item = &'a TypeBoundKey;
	type IntoIter = std::slice::Iter<'a, TypeBoundKey>;
	fn into_iter(self) -> Self::IntoIter {
		self.0.iter()
	}
}

impl TypeInfo {
	/// Java implicit default constructor with the field initializers above.
	pub fn new() -> TypeInfo {
		TypeInfo {
			type_: (*UNKNOWN).clone(),
			bounds: TypeBounds::default(),
		}
	}

	/// Java `@NotNull public ArgType getType()`.
	pub fn get_type(&self) -> &ArgType {
		&self.type_
	}

	/// Java `public void setType(ArgType type)`.
	pub fn set_type(&mut self, type_: ArgType) {
		self.type_ = type_;
	}

	/// Java `public Set<ITypeBound> getBounds()`: the internal set, returned by reference
	/// (PORTING.md "getter returning an internal list").
	pub fn get_bounds(&self) -> &TypeBounds {
		&self.bounds
	}

	/// `_mut` twin of `get_bounds`: callers add bounds to the returned set.
	pub fn get_bounds_mut(&mut self) -> &mut TypeBounds {
		&mut self.bounds
	}

	/// Java `@Override public String toString()`:
	/// `"TypeInfo{type=" + type + ", bounds=" + bounds + '}'`. The set is rendered through
	/// `AbstractCollection.toString()` (`"[e1, e2, ...]"`), and each bound's `toString()` renders
	/// other objects, so this takes `cx`; `&mut` because the dynamic bounds' `toString()` call
	/// `getType()` (see `ITypeBound::java_to_string_cx`).
	pub fn to_jstring(&self, cx: &mut Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("TypeInfo{type=");
		sb.append(&self.type_.to_jstring());
		sb.append_str(", bounds=");
		// Java `AbstractCollection.toString()`: "[e1, e2, ...]".
		sb.append_char(u16::from(b'['));
		for (i, bound) in self.bounds.iter().enumerate() {
			if i != 0 {
				sb.append_str(", ");
			}
			sb.append(&bound.to_jstring(cx));
		}
		sb.append_char(u16::from(b']'));
		sb.append_char(u16::from(b'}'));
		sb.build()
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for TypeInfo {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		for b in self.bounds.iter() {
			b.0.get_ref().trace(m);
		}
	}
}
