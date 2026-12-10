//! `System.err` is a `PrintStream`: a print to a closed stderr is lost and nothing else happens.

#![cfg(unix)]

use std::process::{Command, Stdio};

use jadx_java::java::exceptions::{install_panic_hook, throw, RUNTIME_EXCEPTION};
use jadx_java::java::util::concurrent::Thread;
use jadx_java::java::{JStr, JavaThrowable};

/// Set in the re-run of this test binary that has the closed stderr.
const CHILD: &str = "JADX_RS_CLOSED_STDERR_CHILD";

/// An exception that escapes a thread with no handler is printed as `Exception in thread ...`.
/// When stderr is a pipe nobody reads, the thread still just ends, as in Java (the process used
/// to abort).
#[test]
fn uncaught_exception_in_thread_with_closed_stderr() {
	if std::env::var_os(CHILD).is_some() {
		// As the CLI does first thing; without it `throw` installs a hook that prints every throw.
		install_panic_hook();
		let thread = Thread::new_runnable_string(
			Box::new(|| {
				throw(JavaThrowable::new(&RUNTIME_EXCEPTION, "boom"));
			}),
			JStr::from("worker"),
		);
		thread.start();
		thread.join().unwrap();
		return;
	}
	// This test again, in a child whose stderr has lost its reader: every write to it fails with
	// EPIPE. `--nocapture` so that the test harness does not keep the print away from stderr.
	let (reader, writer) = std::io::pipe().unwrap();
	drop(reader);
	let status = Command::new(std::env::current_exe().unwrap())
		.args(["--exact", "uncaught_exception_in_thread_with_closed_stderr", "--nocapture"])
		.env(CHILD, "1")
		.stdout(Stdio::null())
		.stderr(writer)
		.status()
		.unwrap();
	assert!(status.success(), "{status:?}");
}
