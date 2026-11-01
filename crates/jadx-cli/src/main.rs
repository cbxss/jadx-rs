//! `jadx-rs` binary: Java `jadx.cli.JadxCLI.main(String[])`.

use jadx_java::java::JStr;

fn main() {
	// Java throws unwind as panics; only non-Java panics keep the default report.
	jadx_java::java::exceptions::install_panic_hook();
	// logback configures itself on first use (logback.xml); install the stand-in first.
	jadx_cli::ext::logging::init();
	// ServiceLoader registry: META-INF/services of the plugin jars on Java's classpath.
	jadx_dex_input::register_services();
	let mut args: Vec<JStr> = std::env::args().skip(1).map(|a| JStr::from(a.as_str())).collect();
	// jadx-rs only: hidden `--test-args <file>` for the Java test bridge (tools/test-bridge).
	if let Some(fields) = jadx_cli::cli::test_args::extract(&mut args) {
		let mut apply = |a: &mut jadx_core::api::jadx_args::JadxArgs| jadx_cli::cli::test_args::apply(&fields, a);
		let r = jadx_cli::cli::jadx_cli::execute_string_arr_consumer(&args, Some(&mut apply));
		std::process::exit(r);
	}
	jadx_cli::cli::jadx_cli::main(&args);
}
