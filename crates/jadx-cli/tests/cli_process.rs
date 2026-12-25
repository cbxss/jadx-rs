//! Checks of the `jadx-rs` process itself (not Java tests): the version it prints, and that a
//! closed stdout is not an error.

use std::path::Path;
use std::process::{Command, Output, Stdio};

fn jadx_rs() -> Command {
	Command::new(env!("CARGO_BIN_EXE_jadx-rs"))
}

fn text(bytes: &[u8]) -> String {
	String::from_utf8_lossy(bytes).into_owned()
}

/// Not Java (DIVERGENCES.md, `--version`): a build that is not stamped with `JADX_VERSION` prints
/// the jadx-rs release version where Java prints `dev`.
#[test]
fn version_is_the_release_version() {
	if option_env!("JADX_VERSION").is_some() {
		return; // a stamped build prints its stamp
	}
	let version = jadx_rs().arg("--version").output().unwrap();
	assert!(version.status.success(), "{version:?}");
	assert_eq!(text(&version.stdout), concat!(env!("CARGO_PKG_VERSION"), "\n"));

	let help = jadx_rs().arg("--help").output().unwrap();
	assert!(help.status.success(), "{help:?}");
	let header = concat!("jadx - dex to java decompiler, version: ", env!("CARGO_PKG_VERSION"), "\n");
	assert!(text(&help.stdout).contains(header), "{}", text(&help.stdout));
}

/// Runs `jadx-rs` with a stdout nobody reads any more, as after `jadx-rs ... | head` once
/// `head` has exited: every write to it fails with `EPIPE`. The read end is closed before the
/// process starts, so the result does not depend on timing.
#[cfg(unix)]
fn run_with_closed_stdout(args: &[&str]) -> Output {
	let (reader, writer) = std::io::pipe().unwrap();
	drop(reader);
	jadx_rs().args(args).stdout(writer).stderr(Stdio::piped()).output().unwrap()
}

/// Java's `System.out` is a `PrintStream`, which ignores failed writes: jadx carries on and
/// exits normally when its stdout is closed.
#[cfg(unix)]
#[test]
fn closed_stdout_is_ignored() {
	for args in [&["--help"][..], &["--version"]] {
		let out = run_with_closed_stdout(args);
		assert!(out.status.success(), "{args:?}: {out:?}");
		assert_eq!(text(&out.stderr), "", "{args:?}");
	}
}

/// As above for a decompile, which logs and prints the progress line: the output is still written.
#[cfg(unix)]
#[test]
fn closed_stdout_does_not_stop_a_decompile() {
	let input = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/resources/samples/hello.dex");
	let out_dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("closed-stdout-decompile");
	let _ = std::fs::remove_dir_all(&out_dir);
	let out = run_with_closed_stdout(&["-d", out_dir.to_str().unwrap(), input.to_str().unwrap()]);
	assert!(out.status.success(), "{out:?}");
	assert_eq!(text(&out.stderr), "");
	let java = out_dir.join("sources/defpackage/HelloWorld.java");
	assert!(text(&std::fs::read(&java).unwrap()).contains("System.out.println(\"Hello, World\");"));
	std::fs::remove_dir_all(&out_dir).unwrap();
}

/// A lambda whose creating method is a synthetic static accessor of another class (Scala 3 emits
/// them) is inlined into that accessor's caller, so its body is generated from another top class.
/// `LambdaOwner.class` is compiled from `LambdaOwner.java` with `ACC_SYNTHETIC` then set on the
/// `accessor$*` methods; `LambdaUser.expected` is the output of Java jadx 6b3116f. A process
/// run, because only the CLI's batch save drops the bodies of an already generated class
/// (`LambdaOwner` here), and the lambda bodies must survive that (`inlined_lambda_bodies`).
#[test]
fn lambda_of_another_class_is_inlined() {
	let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/resources/samples/inlined-lambda");
	let out_dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("inlined-lambda");
	let _ = std::fs::remove_dir_all(&out_dir);
	let out = jadx_rs()
		.args(["-j", "1", "-d"])
		.arg(&out_dir)
		.args(["LambdaHelper.class", "LambdaOwner.class", "LambdaUser.class"].map(|name| samples.join(name)))
		.output()
		.unwrap();
	assert!(out.status.success(), "{out:?}");
	let java = std::fs::read(out_dir.join("sources/defpackage/LambdaUser.java")).unwrap();
	assert_eq!(text(&java), include_str!("resources/samples/inlined-lambda/LambdaUser.expected"));
	std::fs::remove_dir_all(&out_dir).unwrap();
}

/// Every file under `dir`, by relative path.
fn read_tree(dir: &Path) -> std::collections::BTreeMap<std::path::PathBuf, Vec<u8>> {
	let mut files = std::collections::BTreeMap::new();
	let mut dirs = vec![dir.to_path_buf()];
	while let Some(d) = dirs.pop() {
		for entry in std::fs::read_dir(&d).unwrap() {
			let path = entry.unwrap().path();
			if path.is_dir() {
				dirs.push(path);
			} else {
				files.insert(path.strip_prefix(dir).unwrap().to_path_buf(), std::fs::read(&path).unwrap());
			}
		}
	}
	files
}

/// Not Java (`jadx_core::ir::process_record`): a class that was already generated is not processed
/// again when another class needs it. The code and the exit code are the same as with Java's
/// second run (`JADX_REPROCESS=1`).
#[test]
fn processing_classes_once_gives_the_same_code() {
	let inputs_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/inputs");
	let mut inputs: Vec<_> = read_tree(&inputs_dir)
		.into_keys()
		.filter(|p| p.extension().is_some_and(|e| e == "dex"))
		.map(|p| inputs_dir.join(p))
		.collect();
	inputs.sort();
	assert!(inputs.len() > 100, "{} inputs", inputs.len());

	let run = |name: &str, reprocess: &str| {
		let out_dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
		let _ = std::fs::remove_dir_all(&out_dir);
		let out = jadx_rs()
			.env("JADX_REPROCESS", reprocess)
			.args(["-j", "1", "--show-bad-code", "-d"])
			.arg(&out_dir)
			.args(&inputs)
			.output()
			.unwrap();
		(out.status.code(), read_tree(&out_dir))
	};
	let (once_code, once) = run("process-once", "0");
	let (twice_code, twice) = run("process-twice", "1");
	assert_eq!(once_code, twice_code);
	assert!(once.len() > 100, "{} files", once.len());
	assert!(once.keys().eq(twice.keys()), "different files");
	for (path, code) in &once {
		assert!(*code == twice[path], "different code: {}", path.display());
	}
}
