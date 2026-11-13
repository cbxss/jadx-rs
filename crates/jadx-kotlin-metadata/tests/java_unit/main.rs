//! Rust ports of the Java/Kotlin jadx-kotlin-metadata JUnit tests. One module per JUnit class; test
//! names are the snake_case Java method names, each with a doc comment "Java: <class>#<method>".

/// Tests that load or close a `JadxDecompiler` take this lock for their whole run. The decompiler
/// keeps its temp directories in process-wide statics (`FileUtils` temp root, `TempFilesGetter`),
/// and `close()` deletes them, so two decompilers in one process must not overlap. JUnit runs
/// these tests one after another; the Rust test harness runs them in parallel threads.
pub(crate) fn decompiler_test_lock() -> std::sync::MutexGuard<'static, ()> {
	static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
	LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

mod test_kotlin_metadata;
mod test_java_parser;
