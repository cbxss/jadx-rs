// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/StackMapTableAttr.java

use std::sync::{Arc, LazyLock};

use jadx_java::java::util::HashMap;

use crate::plugins::input::java::data::attributes::stack::stack_frame::StackFrame;

/// Java `public class StackMapTableAttr implements IJavaAttribute`.
pub struct StackMapTableAttr {
	map: HashMap<i32, StackFrame>,
}

/// Java `public static final StackMapTableAttr EMPTY = new StackMapTableAttr(Collections.emptyMap())`.
pub static EMPTY: LazyLock<Arc<StackMapTableAttr>> = LazyLock::new(|| Arc::new(StackMapTableAttr::new(HashMap::new())));

impl StackMapTableAttr {
	/// Java `public StackMapTableAttr(Map<Integer, StackFrame> map)`.
	pub fn new(map: HashMap<i32, StackFrame>) -> StackMapTableAttr {
		StackMapTableAttr { map }
	}

	/// Java `public @Nullable StackFrame getFor(int offset)`.
	pub fn get_for(&self, offset: i32) -> Option<&StackFrame> {
		self.map.get(&offset)
	}
}
