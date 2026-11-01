//! `jadx-rs` binary: Java `jadx.cli.JadxCLI.main(String[])`.

use jadx_java::java::JStr;

/// Native stack for the thread running the JVM `main` body (reserved lazily by the OS).
/// The Java code relies on catching `StackOverflowError` at many sites (DepthTraversal,
/// ProcessClass, MethodGen.addRegionInsns, ...); a Rust stack overflow aborts the process
/// instead, so deep recursion gets a large stack (PORTING.md / DIVERGENCES.md: large-stack threads).
const JAVA_MAIN_STACK: usize = 1 << 30;

fn main() {
	// Java throws unwind as panics; only non-Java panics keep the default report.
	jadx_java::java::exceptions::install_panic_hook();
	// Thread named "main" so Thread.currentThread().getName() matches the JVM main thread.
	let handle = std::thread::Builder::new()
		.name("main".into())
		.stack_size(JAVA_MAIN_STACK)
		.spawn(real_main)
		.expect("spawn main thread");
	if let Err(p) = handle.join() {
		std::panic::resume_unwind(p);
	}
}

fn real_main() {
	// logback configures itself on first use (logback.xml); install the stand-in first.
	jadx_cli::ext::logging::init();
	// ServiceLoader registry: META-INF/services of the plugin jars on Java's classpath.
	jadx_dex_input::register_services();
	// jadx-cli `runtimeOnly(project(":jadx-plugins:jadx-java-input"))` (also a jadx-core test dependency).
	jadx_java_input::register_services();
	let mut args: Vec<JStr> = std::env::args().skip(1).map(|a| JStr::from(a.as_str())).collect();
	// jadx-rs only: hidden `--test-args <file>` for the Java test bridge (tools/test-bridge).
	if let Some(spec) = jadx_cli::cli::test_args::extract(&mut args) {
		std::process::exit(jadx_cli::cli::test_args::run(&args, &spec));
	}
	// jadx-cli's `runtimeOnly(project(":jadx-plugins:jadx-kotlin-metadata"))`; registered after the
	// test bridge branch because jadx-core's tests (the bridge's reference) run without it.
	jadx_core::plugins::kotlin::metadata::register_services();
	jadx_cli::cli::jadx_cli::main(&args);
}
