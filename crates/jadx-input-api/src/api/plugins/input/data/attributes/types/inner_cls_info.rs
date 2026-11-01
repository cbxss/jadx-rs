// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/attributes/types/InnerClsInfo.java

use std::fmt;

use jadx_java::java::{JStr, JStrBuilder};

use crate::api::plugins::input::data::access_flags;
use crate::api::plugins::input::data::access_flags_scope::AccessFlagsScope;

/// Java `public class InnerClsInfo`.
///
/// Value class (TYPES.tsv: scope `value`, equality `identity`); no `equals`/`hashCode` override,
/// so no `PartialEq` is derived. Fields per OWNERSHIP.tsv: all `final`; `@Nullable String outerCls`
/// / `name` -> `Option<JStr>`, `int accessFlags` -> `i32`. `innerCls` is `Option<JStr>` too: the
/// dex input passes `null` for it on the method and field paths (`DexAnnotationsConvert.forMethod`
/// / `forField` call `appendAnnotations(null, ..)`, which reaches `new InnerClsInfo(cls, ..)`), so
/// the value is nullable in practice (overrides.tsv row for `InnerClsInfo.innerCls`).
pub struct InnerClsInfo {
	inner_cls: Option<JStr>,
	outer_cls: Option<JStr>,
	name: Option<JStr>,
	access_flags: i32,
}

impl InnerClsInfo {
	/// Java `public InnerClsInfo(String innerCls, @Nullable String outerCls, @Nullable String name,
	/// int accessFlags)`.
	pub fn new(
		inner_cls: Option<JStr>,
		outer_cls: Option<JStr>,
		name: Option<JStr>,
		access_flags: i32,
	) -> InnerClsInfo {
		InnerClsInfo {
			inner_cls,
			outer_cls,
			name,
			access_flags,
		}
	}

	/// Java `public String getInnerCls()`.
	pub fn get_inner_cls(&self) -> Option<&JStr> {
		self.inner_cls.as_ref()
	}

	/// Java `public @Nullable String getOuterCls()`.
	pub fn get_outer_cls(&self) -> Option<&JStr> {
		self.outer_cls.as_ref()
	}

	/// Java `public @Nullable String getName()`.
	pub fn get_name(&self) -> Option<&JStr> {
		self.name.as_ref()
	}

	/// Java `public int getAccessFlags()`.
	pub fn get_access_flags(&self) -> i32 {
		self.access_flags
	}

	/// Java `public String toString()`.
	///
	/// String concatenation of a `null` field prints `"null"`; the fields are read directly
	/// (not through the getters), as Java does.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("InnerCls{");
		match &self.inner_cls {
			Some(s) => {
				sb.append(s);
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.append_str(", outerCls=");
		match &self.outer_cls {
			Some(s) => {
				sb.append(s);
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.append_str(", name=");
		match &self.name {
			Some(s) => {
				sb.append(s);
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.append_str(", accessFlags=");
		sb.append(&access_flags::format(
			self.access_flags,
			AccessFlagsScope::CLASS,
		));
		sb.append_char('}' as u16);
		sb.build()
	}
}

impl fmt::Display for InnerClsInfo {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
