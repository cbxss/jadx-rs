// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/variables/UsePlace.java

use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_region;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::RegionId;
use crate::java::hash::{identity_hash_stand_in, objects_hash};
use crate::java::{JStr, JStrBuilder};

/// Java `public class UsePlace`.
///
/// Value type (TYPES.tsv: scope `value`, equality `java`). Both fields are `final` and never null
/// (OWNERSHIP.tsv `UsePlace.region` / `UsePlace.block`): `region` is an `IRegion`, which is a
/// body-scope arena object addressed by `RegionId`; `block` is an `IBlock`, the `BlockRef` ref-enum.
///
/// Java `equals` and `toString` read the region and block through the body, so they take `cx`
/// (PORTING.md "Value classes": `cx` only when reading IR). That rules out `PartialEq`, so the
/// Java `equals`/`hashCode`/`toString` are `java_equals` / `hash_code` / `to_jstring`.
#[derive(Clone, Debug)]
pub struct UsePlace {
	pub region: RegionId,
	pub block: BlockRef,
}

impl UsePlace {
	/// Java `public UsePlace(IRegion region, IBlock block)`.
	pub fn new(region: RegionId, block: BlockRef) -> UsePlace {
		UsePlace { region, block }
	}

	/// Java `public IRegion getRegion()`.
	pub fn get_region(&self) -> RegionId {
		self.region
	}

	/// Java `public IBlock getBlock()`. Returns a clone of the handle (same arena object).
	pub fn get_block(&self) -> BlockRef {
		self.block.clone()
	}

	/// Java `equals(Object o)`. The `o` parameter is typed `&UsePlace`: the Java `o == null` and
	/// `getClass() != o.getClass()` checks are for a raw `Object` and cannot fail for a typed
	/// argument.
	///
	/// `Objects.equals(region, usePlace.region)` is `RegionId` identity: `AbstractRegion` does not
	/// override `equals`, so Java uses `Object.equals` (identity). `Objects.equals(block, ..)` calls
	/// `BlockRef`'s Java `equals`, which is per variant (`BlockNode` compares `cid`, `InsnContainer`
	/// is identity).
	pub fn java_equals(&self, cx: &Ctx<'_>, o: &UsePlace) -> bool {
		if std::ptr::eq(self, o) {
			return true;
		}
		self.region == o.region && BlockRef::java_equals(cx, self.block.clone(), o.block.clone())
	}

	/// Java `hashCode()`: `Objects.hash(region, block)` = `Arrays.hashCode(new Object[]{region, block})`.
	///
	// JAVA-NONDET: `region.hashCode()` is `Object.hashCode` (identity, not overridden by
	// AbstractRegion), which varies per run. The region's ID index stands in for it
	// (`identity_hash_stand_in`). No `UsePlace` is hashed into output, so this stays inside the
	// divergence entry for identity hashes.
	pub fn hash_code(&self, cx: &Ctx<'_>) -> i32 {
		objects_hash(&[
			identity_hash_stand_in(self.region.0 as usize),
			BlockRef::hash_code(cx, self.block.clone()),
		])
	}

	/// Java `toString()`: `"UsePlace{region=" + region + ", block=" + block + '}'`.
	/// Both operands are `Object` concatenations, so the implementors' `toString` is used.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("UsePlace{region=");
		// Java `"" + region` on an `IRegion`: dispatches to the concrete region kind's `toString()`.
		sb.append(&i_region::to_jstring(cx, self.region));
		sb.append_str(", block=");
		sb.append(&BlockRef::to_jstring(cx, self.block.clone()));
		sb.append_char(u16::from(b'}'));
		sb.build()
	}
}

/// Java `Object.toString()` on a `UsePlace` held generically (`"" + obj`, `Utils.listToString`).
impl JavaToString for UsePlace {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
