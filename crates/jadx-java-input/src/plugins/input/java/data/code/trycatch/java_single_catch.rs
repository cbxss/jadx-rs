// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/trycatch/JavaSingleCatch.java

use jadx_java::java::JStr;

/// `public class JavaSingleCatch`: one exception-table entry (handler offset + catch type).
#[derive(Debug, Clone)]
pub struct JavaSingleCatch {
	handler: i32,
	// JAVA: `@Nullable String type` -> `Option<JStr>` (null = catch-all / `finally`).
	r#type: Option<JStr>,
}

impl JavaSingleCatch {
	/// `public JavaSingleCatch(int handler, @Nullable String type)`
	pub fn new(handler: i32, r#type: Option<JStr>) -> Self {
		Self { handler, r#type }
	}

	/// `public int getHandler()`
	pub fn get_handler(&self) -> i32 {
		self.handler
	}

	/// `public @Nullable String getType()`
	pub fn get_type(&self) -> Option<&JStr> {
		self.r#type.as_ref()
	}
}
