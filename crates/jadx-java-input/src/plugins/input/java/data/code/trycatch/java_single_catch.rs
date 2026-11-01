// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/trycatch/JavaSingleCatch.java

use jadx_java::java::JStr;

/// Java `public class JavaSingleCatch`.
#[derive(Clone, Debug)]
pub struct JavaSingleCatch {
	handler: i32,
	type_: Option<JStr>,
}

impl JavaSingleCatch {
	/// Java `public JavaSingleCatch(int handler, @Nullable String type)`.
	pub fn new(handler: i32, type_: Option<JStr>) -> JavaSingleCatch {
		JavaSingleCatch { handler, type_ }
	}

	/// Java `public int getHandler()`.
	pub fn get_handler(&self) -> i32 {
		self.handler
	}

	/// Java `public @Nullable String getType()`.
	pub fn get_type(&self) -> Option<&JStr> {
		self.type_.as_ref()
	}
}
