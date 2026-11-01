// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/impl/DebugInfo.java

use jadx_java::java::util::HashMap;
use jadx_java::java::{JStr, JStrBuilder};

use crate::api::plugins::input::data::i_debug_info::IDebugInfo;
use crate::api::plugins::input::data::i_local_var::ILocalVar;

/// Java `public class DebugInfo implements IDebugInfo`.
///
/// Value class (TYPES.tsv: scope `value`, equality `identity`); no `equals`/`hashCode` override,
/// so no `PartialEq` is derived. Fields per OWNERSHIP.tsv, both `private final`:
/// `Map<Integer, Integer> sourceLineMap` -> `jadx_java::java::util::HashMap<i32, i32>`,
/// `List<ILocalVar> localVars` -> `Vec<ILocalVar>` (boxed trait objects, since `ILocalVar` is a
/// trait with open implementors).
/// Java stores the constructor's collections by reference; the Rust port takes ownership of them
/// (PORTING.md "caller-supplied list stored by reference"). The parser builds both and hands them
/// over, so no caller relies on the aliasing.
pub struct DebugInfo {
	source_line_map: HashMap<i32, i32>,
	local_vars: Vec<Box<dyn ILocalVar>>,
}

impl DebugInfo {
	/// Java `public DebugInfo(Map<Integer, Integer> sourceLineMap, List<ILocalVar> localVars)`.
	pub fn new(source_line_map: HashMap<i32, i32>, local_vars: Vec<Box<dyn ILocalVar>>) -> DebugInfo {
		DebugInfo {
			source_line_map,
			local_vars,
		}
	}

	/// Java `public String toString()`:
	/// `"DebugInfo{lines=" + sourceLineMap + ", localVars=" + localVars + '}'`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("DebugInfo{lines=");
		// Java: AbstractMap.toString() of Map<Integer, Integer>, iterated in Java's HashMap order.
		sb.append_char('{' as u16);
		let mut first = true;
		for (key, value) in self.source_line_map.iter() {
			if !first {
				sb.append_str(", ");
			}
			first = false;
			sb.append_str(&key.to_string())
				.append_char('=' as u16)
				.append_str(&value.to_string());
		}
		sb.append_char('}' as u16);
		sb.append_str(", localVars=");
		// Java: AbstractCollection.toString() of List<ILocalVar>: "[" + String.valueOf(e) joined by
		// ", " + "]". Each element's toString is the implementor's override (DexLocalVar.toString,
		// DexLocalVar.java:112-117), exposed by `ILocalVar::to_jstring`.
		sb.append_char('[' as u16);
		for (i, local_var) in self.local_vars.iter().enumerate() {
			if i > 0 {
				sb.append_str(", ");
			}
			let local_var_text: JStr = local_var.to_jstring();
			sb.append(&local_var_text);
		}
		sb.append_char(']' as u16);
		sb.append_char('}' as u16);
		sb.build()
	}
}

impl IDebugInfo for DebugInfo {
	/// Java `public Map<Integer, Integer> getSourceLineMapping()`.
	fn get_source_line_mapping(&self) -> &HashMap<i32, i32> {
		&self.source_line_map
	}

	/// Java `public List<ILocalVar> getLocalVars()`.
	fn get_local_vars(&self) -> &[Box<dyn ILocalVar>] {
		&self.local_vars
	}

	/// Not a Java member; see `IDebugInfo::into_local_vars`. Moves the owned list out, after the
	/// source line map has been read by the caller.
	fn into_local_vars(self: Box<Self>) -> Vec<Box<dyn ILocalVar>> {
		self.local_vars
	}
}
