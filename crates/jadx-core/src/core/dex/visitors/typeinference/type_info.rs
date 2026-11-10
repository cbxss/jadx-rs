// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeInfo.java

use crate::core::dex::instructions::args::arg_type::{ArgType, UNKNOWN};
use crate::core::dex::visitors::typeinference::i_type_bound::TypeBoundKey;
use crate::ir::context::Ctx;
use crate::java::jstr::{JStr, JStrBuilder};
use crate::java::thin_vec::ThinVec;

/// Java `public class TypeInfo`: the current type of a variable plus the bounds collected for it.
/// Value class (identity equality, TYPES.tsv), so no `PartialEq`/`JavaHash`.
pub struct TypeInfo {
	/// Java `private ArgType type = ArgType.UNKNOWN;`
	type_: ArgType,
	/// Java `private final Set<ITypeBound> bounds = new LinkedHashSet<>();`
	/// (bound objects shared across TypeInfos; stored as `TypeBounds`, PORTING.md 23 M4.)
	bounds: TypeBounds,
}

// Layout check (PORTING.md 23 M4, §35 R2): `TypeBounds` is one pointer (`ThinVec`, 8 B) instead of
// an `IndexSet` (M4 had a 24 B `Vec`).
const _: () = assert!(std::mem::size_of::<TypeInfo>() == 16);

/// Java `LinkedHashSet<ITypeBound>` as used by `TypeInfo.bounds`: insertion order plus
/// `equals`-based de-duplication, stored as a vector with a linear `equals` scan on insert
/// (PORTING.md 23 M4). A variable holds only a handful of bounds, so the scan is cheaper than
/// hashing and the storage is a third of an `IndexSet`. `TypeBoundKey`'s `Hash` is consistent with
/// its `Eq` (the bound classes' `equals`/`hashCode` read only final fields), so de-duplication is
/// the same as the hash set's.
///
/// PORTING.md §35 R2: a `ThinVec` (8 B, no block while empty). When a class is parked after all of
/// its passes (`Unit::release_parked_bounds`), the bounds of its bodies are freed and the set is
/// marked released: nothing reads bounds after the passes (Java keeps them until the body is
/// unloaded, but only passes read them), and a read of a released set panics with
/// "released bounds: ", which `java_try` re-raises (a port bug, never a Java exception).
#[derive(Default)]
pub struct TypeBounds(ThinVec<TypeBoundKey>);

impl Clone for TypeBounds {
	fn clone(&self) -> Self {
		TypeBounds(self.live().clone())
	}
}

impl TypeBounds {
	/// The vector, checked not released.
	#[inline]
	fn live(&self) -> &ThinVec<TypeBoundKey> {
		if self.0.is_released() {
			released_read();
		}
		&self.0
	}

	#[inline]
	fn live_mut(&mut self) -> &mut ThinVec<TypeBoundKey> {
		if self.0.is_released() {
			released_read();
		}
		&mut self.0
	}

	/// Not Java (PORTING.md §35 R2): free the bounds of a parked body and mark the set released.
	pub fn release(&mut self) {
		self.0 = ThinVec::released();
	}

	/// Whether `release` ran (sweep tracing skips a released set).
	pub fn is_released(&self) -> bool {
		self.0.is_released()
	}

	/// Java `Set.add(e)`: appends `e` unless an equal element is present; returns whether it was added.
	pub fn insert(&mut self, key: TypeBoundKey) -> bool {
		let v = self.live_mut();
		if v.contains(&key) {
			return false;
		}
		// Most vars hold 1-3 bounds: grow one slot at a time up to 4, then by doubling.
		let cap = v.capacity();
		if v.len() == cap && cap < 4 {
			v.reserve_exact(1);
		}
		v.push(key);
		true
	}

	/// Java `Set.clear()`.
	pub fn clear(&mut self) {
		self.live_mut().clear();
	}

	/// Java `Set.size()`.
	pub fn len(&self) -> usize {
		self.live().len()
	}

	/// Java `Set.isEmpty()`.
	pub fn is_empty(&self) -> bool {
		self.live().is_empty()
	}

	/// Java `Set.iterator()`: insertion order.
	pub fn iter(&self) -> std::slice::Iter<'_, TypeBoundKey> {
		self.live().iter()
	}

	/// The elements in insertion order.
	pub fn as_slice(&self) -> &[TypeBoundKey] {
		self.live()
	}
}

/// A read of a released `TypeBounds` (PORTING.md §35 R2).
#[cold]
#[inline(never)]
fn released_read() -> ! {
	panic!("released bounds: type bounds of a parked body were read after its class was parked (PORTING.md §35 R2)");
}

impl<'a> IntoIterator for &'a TypeBounds {
	type Item = &'a TypeBoundKey;
	type IntoIter = std::slice::Iter<'a, TypeBoundKey>;
	fn into_iter(self) -> Self::IntoIter {
		self.iter()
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

	/// Not Java (PORTING.md §35 R2): see `TypeBounds::release`.
	pub fn release_bounds(&mut self) {
		self.bounds.release();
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
		// A released set (PORTING.md §35 R2) holds nothing; the sweep that follows the release frees
		// what only the bounds reached.
		if self.bounds.is_released() {
			return;
		}
		for b in self.bounds.iter() {
			b.0.get_ref().trace(m);
		}
	}
}

#[cfg(test)]
mod r2_tests {
	use super::TypeBounds;

	/// The panic message of a read of a released set, which `java_try` must re-raise (a port bug,
	/// never a Java exception a `catch` could swallow).
	fn reraised_msg(f: impl FnOnce() + std::panic::UnwindSafe) -> String {
		let r = std::panic::catch_unwind(|| {
			let _ = crate::java::exceptions::java_try(|| {
				f();
				Ok(())
			});
		});
		let p = r.expect_err("read of released bounds must not be caught by java_try");
		p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()
	}

	#[test]
	fn r2_released_bounds_fail_the_run() {
		assert_eq!(std::mem::size_of::<TypeBounds>(), 8);
		let mut b = TypeBounds::default();
		assert!(b.is_empty() && !b.is_released());
		b.release();
		assert!(b.is_released());
		for read in [0, 1, 2, 3] {
			let mut b2 = TypeBounds::default();
			b2.release();
			let msg = reraised_msg(std::panic::AssertUnwindSafe(move || match read {
				0 => {
					b2.len();
				}
				1 => {
					b2.iter().count();
				}
				2 => {
					let _ = b2.clone();
				}
				_ => b2.clear(),
			}));
			assert!(msg.starts_with("released bounds: "), "{msg}");
		}
	}
}
