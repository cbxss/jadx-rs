// Ported from jadx-core/src/main/java/jadx/api/plugins/pass/impl/SimpleAfterLoadPass.java

use crate::api::jadx_decompiler::JadxDecompiler;
use crate::api::plugins::pass::impl_::simple_jadx_pass_info::SimpleJadxPassInfo;
use crate::api::plugins::pass::jadx_pass::JadxPass;
use crate::api::plugins::pass::jadx_pass_info::JadxPassInfo;
use crate::api::plugins::pass::types::jadx_after_load_pass::{JadxAfterLoadPass, TYPE};
use crate::api::plugins::pass::types::jadx_pass_type::JadxPassType;
use crate::ir::Shared;
use crate::java::JStr;

/// Java `public class SimpleAfterLoadPass implements JadxAfterLoadPass`.
/// Value class (TYPES.tsv: `value`, `identity` equality): no `PartialEq` is declared.
pub struct SimpleAfterLoadPass {
	/// Java `private final JadxPassInfo info`: returned as is by `get_info`, so it is a stored
	/// `Shared` handle (PORTING.md: identity interface, `get_info` returns `Shared<dyn JadxPassInfo>`).
	info: Shared<dyn JadxPassInfo>,
	/// Java `private final Consumer<JadxDecompiler> init`: `init.accept(decompiler)`.
	init: Box<dyn Fn(&JadxDecompiler)>,
}

impl SimpleAfterLoadPass {
	/// Java `public SimpleAfterLoadPass(String name, Consumer<JadxDecompiler> init)`.
	pub fn new(name: JStr, init: Box<dyn Fn(&JadxDecompiler)>) -> SimpleAfterLoadPass {
		let info: Shared<dyn JadxPassInfo> =
			Shared::new(SimpleJadxPassInfo::new_string(name)).upcast(|a| a as _);
		SimpleAfterLoadPass { info, init }
	}
}

impl JadxPass for SimpleAfterLoadPass {
	/// Java `public JadxPassInfo getInfo()`: `return info;` (the same object on every call).
	fn get_info(&self) -> Shared<dyn JadxPassInfo> {
		self.info.clone()
	}

	/// Java default `JadxAfterLoadPass.getPassType()`: `return TYPE;`.
	fn get_pass_type(&self) -> JadxPassType {
		TYPE.clone()
	}

	/// Java `instanceof JadxAfterLoadPass` downcast hook.
	fn as_after_load_pass(&self) -> Option<&dyn JadxAfterLoadPass> {
		Some(self)
	}
}

impl JadxAfterLoadPass for SimpleAfterLoadPass {
	/// Java `public void init(JadxDecompiler decompiler)`: `init.accept(decompiler);`.
	fn init(&self, decompiler: &JadxDecompiler) {
		(self.init)(decompiler)
	}
}
