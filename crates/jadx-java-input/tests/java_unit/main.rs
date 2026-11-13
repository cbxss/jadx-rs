//! Rust ports of Java jadx-java-input JUnit unit tests. One module per JUnit class; test names are
//! the snake_case Java method names, each with a doc comment "Java: <class>#<method>".

/// Tests that load or close a `JadxDecompiler` take this lock for their whole run. The decompiler
/// keeps its temp directories in process-wide statics (`FileUtils` temp root, `TempFilesGetter`),
/// and `close()` deletes them, so two decompilers in one process must not overlap. JUnit runs
/// these tests one after another; the Rust test harness runs them in parallel threads.
pub(crate) fn decompiler_test_lock() -> std::sync::MutexGuard<'static, ()> {
	static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
	LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

mod descriptor_parser_test;
mod modified_utf8_decoder_test;
mod custom_load_test;
