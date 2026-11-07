//! `jadx-rs` binary: Java `jadx.cli.JadxCLI.main(String[])`.

use jadx_java::java::JStr;

/// The port allocates many short-lived objects (Java has a bump allocator + young-gen GC);
/// mimalloc handles that pattern much faster than the system allocator. Output is unaffected.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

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
	// StackOverflowError budget for unbounded recursion (PORTING.md 26 B1).
	jadx_java::java::stack::enter_thread();
	// logback configures itself on first use (logback.xml); install the stand-in first.
	jadx_cli::ext::logging::init();
	// ServiceLoader registry: META-INF/services of the plugin jars on Java's classpath, in
	// jadx-cli/build.gradle.kts runtimeOnly order. java-convert and smali-input are not ported
	// (PORTING.md "External libraries", DIVERGENCES.md): the CLI runs as Java jadx does with
	// those two jars absent.
	jadx_dex_input::register_services();
	jadx_java_input::register_services();
	jadx_rename_mappings::register_services();
	jadx_kotlin_metadata::register_services();
	jadx_kotlin_source_debug_extension::register_services();
	jadx_xapk_input::register_services();
	jadx_aab_input::register_services();
	jadx_apkm_input::register_services();
	jadx_apks_input::register_services();
	// JVM decodes argv with the platform charset, replacing undecodable bytes (never fails).
	let mut args: Vec<JStr> = std::env::args_os().skip(1).map(|a| JStr::from(a.to_string_lossy().as_ref())).collect();
	// jadx-rs only: hidden `--test-args <file>` for the Java test bridge (tools/test-bridge).
	if let Some(spec) = jadx_cli::cli::test_args::extract(&mut args) {
		std::process::exit(jadx_cli::cli::test_args::run(&args, &spec));
	}
	jadx_cli::cli::jadx_cli::main(&args);
}
