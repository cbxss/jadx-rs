// Ported from jadx-core/src/main/java/jadx/core/export/GradleInfoStorage.java

/// Java `class GradleInfoStorage`: flag holder. Java keeps one mutable instance (`RootNode.gradleInfoStorage`)
/// that is aliased: `NonFinalResIdsVisitor` and `UsageInfo`/`BinaryXMLParser` write it, `AndroidGradleGenerator`
/// reads it. It must therefore never be copied; the owner (`RootNode`) holds it as `ir::Shared<GradleInfoStorage>`
/// and every alias clones the handle (`get()` for reads and writes, `ptr_eq` = Java `==`).
#[derive(Debug)]
pub struct GradleInfoStorage {
	vector_path_data: bool,
	vector_fill_type: bool,
	use_apache_http_legacy: bool,
	non_final_res_ids: bool,
}

impl GradleInfoStorage {
	/// Java default constructor: every boolean field is `false`.
	pub fn new() -> GradleInfoStorage {
		GradleInfoStorage {
			vector_path_data: false,
			vector_fill_type: false,
			use_apache_http_legacy: false,
			non_final_res_ids: false,
		}
	}

	pub fn is_vector_path_data(&self) -> bool {
		self.vector_path_data
	}

	pub fn set_vector_path_data(&mut self, vector_path_data: bool) {
		self.vector_path_data = vector_path_data;
	}

	pub fn is_vector_fill_type(&self) -> bool {
		self.vector_fill_type
	}

	pub fn set_vector_fill_type(&mut self, vector_fill_type: bool) {
		self.vector_fill_type = vector_fill_type;
	}

	pub fn is_use_apache_http_legacy(&self) -> bool {
		self.use_apache_http_legacy
	}

	pub fn set_use_apache_http_legacy(&mut self, use_apache_http_legacy: bool) {
		self.use_apache_http_legacy = use_apache_http_legacy;
	}

	pub fn is_non_final_res_ids(&self) -> bool {
		self.non_final_res_ids
	}

	pub fn set_non_final_res_ids(&mut self, non_final_res_ids: bool) {
		self.non_final_res_ids = non_final_res_ids;
	}
}
