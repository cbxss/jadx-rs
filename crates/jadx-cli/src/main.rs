//! `jadx-rs` binary: Java `jadx.cli.JadxCLI.main(String[])`.

use jadx_java::java::JStr;

fn main() {
	// logback configures itself on first use (logback.xml); install the stand-in first.
	jadx_cli::ext::logging::init();
	let args: Vec<JStr> = std::env::args().skip(1).map(|a| JStr::from(a.as_str())).collect();
	jadx_cli::cli::jadx_cli::main(&args);
}
