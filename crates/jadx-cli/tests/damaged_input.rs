//! Damaged input files, run through the `jadx-rs` process (not Java tests). Java jadx reports what
//! it can't read as comments in the output and decompiles the rest, so one bad class must not stop
//! the run.
//!
//! The classes are compiled from the `.java` files next to them (`javac -g --release 11`), then
//! one spot is changed:
//! - `BadField.class`: the descriptor of `value` is `?` instead of `I`, so loading the class fails.
//! - `Names.class`: the `LocalVariableTable` entry of `value` has name index 0.
//!
//! The `.expected` files are the output of Java jadx 6b3116f without the stack frame lines.

use std::path::Path;
use std::process::Command;

/// A process run, because only the CLI's batch save enables the drop of completed bodies, which
/// looks at every class first (`anonymous_ctor_ancestors`), also at one that failed to load.
#[test]
fn damaged_classes_do_not_stop_the_run() {
	let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/resources/samples/damaged");
	let out_dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("damaged-classes");
	let _ = std::fs::remove_dir_all(&out_dir);
	let out = Command::new(env!("CARGO_BIN_EXE_jadx-rs"))
		.args(["-j", "1", "-d"])
		.arg(&out_dir)
		.args(["BadField.class", "Names.class"].map(|name| samples.join(name)))
		.output()
		.unwrap();
	// Java exits with 3 too: finished with errors
	assert_eq!(out.status.code(), Some(3), "{out:?}");
	for (name, expected) in [
		("BadField", include_str!("resources/samples/damaged/BadField.expected")),
		("Names", include_str!("resources/samples/damaged/Names.expected")),
	] {
		let java = std::fs::read(out_dir.join(format!("sources/defpackage/{name}.java"))).unwrap();
		assert_eq!(String::from_utf8_lossy(&java), expected, "{name}");
	}
	std::fs::remove_dir_all(&out_dir).unwrap();
}

/// Java uses one `BinaryXMLParser` for all XML files, also after a file that failed. In
/// `xml-after-failure.apk`, `first.xml` ends inside an open element with a resource map of size 0
/// (`new int[-2]`), so the parser still has that element open when it starts `second.xml`, which is
/// fine by itself: Java then closes it after the XML header.
#[test]
fn xml_parser_state_survives_a_failed_file() {
	let input = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/resources/samples/damaged/xml-after-failure.apk");
	let out_dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("xml-after-failure");
	let _ = std::fs::remove_dir_all(&out_dir);
	let out =
		Command::new(env!("CARGO_BIN_EXE_jadx-rs")).args(["-j", "1", "-d"]).arg(&out_dir).arg(&input).output().unwrap();
	assert!(out.status.success(), "{out:?}");
	let read = |name: &str| std::fs::read_to_string(out_dir.join("resources/res/xml").join(name)).unwrap();
	let first = read("first.xml");
	assert!(first.starts_with("Error decode xml\njava.lang.NegativeArraySizeException: -2"), "{first}");
	assert_eq!(
		read("second.xml"),
		"<?xml version=\"1.0\" encoding=\"utf-8\"?>>\n<second xmlns:android=\"http://schemas.android.com/apk/res/android\"/>\n"
	);
	std::fs::remove_dir_all(&out_dir).unwrap();
}
