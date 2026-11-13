//! Rust ports of Java jadx JUnit unit tests (tests of Java internals that the
//! integration test bridge cannot run). One module per JUnit class.

/// Tests that load or close a `JadxDecompiler` take this lock for their whole run. The decompiler
/// keeps its temp directories in process-wide statics (`FileUtils` temp root, `TempFilesGetter`),
/// and `close()` deletes them, so two decompilers in one process must not overlap. JUnit runs
/// these tests one after another; the Rust test harness runs them in parallel threads.
pub(crate) fn decompiler_test_lock() -> std::sync::MutexGuard<'static, ()> {
	static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
	LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

mod res_name_utils_test;
mod primitive_conversions_tests;
mod signature_parser_test;
mod select_from_duplicates_test;
mod res_xml_gen_test;
mod type_compare_test;
mod pass_merge_test;
mod test_if_condition;
mod test_get_better_class_name;
mod attribute_storage_test;
mod jadx_args_validator_out_dirs_test;
mod immutable_list_test;
mod name_mapper_test;
mod string_utils_test;
mod arg_type_test;
mod jadx_decompiler_test;
mod functional_name_mapper_test;
mod test_get_better_resource_name;
mod version_comparator_test;
mod type_utils_test;
mod access_info_test;
mod template_file_test;
mod test_usage_apache_http_client;
mod jadx_classpath_test;
mod jadx_visitors_order_test;
mod vector_drawables_use_support_library;
mod test_non_final_res_ids;
mod test_apache_http_client;
mod optional_target_sdk_version;
mod illegal_chars_for_gradle_wrapper;
mod values_parser_test;
mod test_better_name;
mod utils_type_utils_test;
mod log_utils_test;
mod verify_required_version_test;
mod jadx_security_test;
mod type_bound_to_string_test;
