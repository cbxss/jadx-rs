//! `jadx-rs` binary: Java `jadx.cli.JadxCLI.main(String[])`.

use jadx_java::java::JStr;

fn main() {
	// Java throws unwind as panics; only non-Java panics keep the default report.
	jadx_java::java::exceptions::install_panic_hook();
	// logback configures itself on first use (logback.xml); install the stand-in first.
	jadx_cli::ext::logging::init();
	// ServiceLoader registry: META-INF/services of the plugin jars on Java's classpath.
	jadx_dex_input::register_services();
	let args: Vec<JStr> = std::env::args().skip(1).map(|a| JStr::from(a.as_str())).collect();
	jadx_cli::cli::jadx_cli::main(&args);
}
