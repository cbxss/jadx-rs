// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/utils/DisasmUtils.java

//! `public class DisasmUtils` (static utility, no instances).
//!
//! `LOG` (`LoggerFactory.getLogger(DisasmUtils.class)`) → `tracing::error!` with the same text
//! (PORTING.md "External libraries": slf4j → tracing).

use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use jadx_core::core::utils::utils::get_stack_trace_throwable;
use jadx_java::java::exceptions::{java_try, throw, EXCEPTION, IO_EXCEPTION};
use jadx_java::java::file::files;
use jadx_java::java::file::path::JPath;
use jadx_java::java::io::{ByteArrayOutputStream, InputStream};
use jadx_java::java::{JResult, JStr, JavaThrowable};

use crate::ext::raung_disasm::RaungDisasm;

pub fn get(bytes: &[i8]) -> JStr {
	use_raung(bytes)
}

fn use_raung(bytes: &[i8]) -> JStr {
	// JAVA: RaungDisasm.create().executeForBytes(bytes) — stand-in (PORTING.md 19n, divergence)
	let bytes_u8: Vec<u8> = bytes.iter().map(|&b| b as u8).collect();
	RaungDisasm::create().execute_for_bytes(&bytes_u8)
}

/// `Process.getInputStream()` of the spawned `javap`: reads the child's stdout pipe.
struct ProcessPipeInputStream {
	stdout: Option<ChildStdout>,
}

jadx_java::java_object!(ProcessPipeInputStream, "java.lang.ProcessImpl$ProcessPipeInputStream");

impl InputStream for ProcessPipeInputStream {
	fn read(&mut self) -> JResult<i32> {
		let Some(stdout) = self.stdout.as_mut() else {
			return Ok(-1);
		};
		let mut b = [0u8; 1];
		loop {
			match stdout.read(&mut b) {
				Ok(0) => return Ok(-1),
				Ok(_) => return Ok(b[0] as i32),
				Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
				Err(e) => return Err(JavaThrowable::new(&IO_EXCEPTION, e.to_string())),
			}
		}
	}
}

/// Use javap as a temporary disassembler for java bytecode
/// Don't remove! Useful for debug.
fn use_system_java_p(bytes: &[i8]) -> JStr {
	let result = java_try(|| {
		let mut tmp_cls: Option<PathBuf> = None;
		let body = java_try(|| {
			tmp_cls = Some(files::create_temp_file(&JStr::from("jadx"), &JStr::from(".class"))?);
			let tmp = tmp_cls.as_ref().unwrap();
			// JAVA: Files.write(tmpCls, bytes, StandardOpenOption.WRITE, StandardOpenOption.TRUNCATE_EXISTING);
			// the file was just created, so the extra CREATE of `files::write` changes nothing.
			files::write(tmp, bytes)?;
			// JAVA: Runtime.getRuntime().exec(new String[] { "javap", "-constants", "-v", "-p", "-c", path })
			let mut process: Child = Command::new("javap")
				.args(["-constants", "-v", "-p", "-c"])
				.arg(tmp.to_absolute_path().to_jstring().to_string())
				// Runtime.exec: stdin, stdout and stderr are all pipes (stderr is never read, as in Java)
				.stdin(Stdio::piped())
				.stdout(Stdio::piped())
				.stderr(Stdio::piped())
				.spawn()
				.map_err(|e| JavaThrowable::new(&IO_EXCEPTION, format!("Cannot run program \"javap\": {}", e)))?;
			// JAVA: process.waitFor(2, TimeUnit.SECONDS); (boolean result ignored)
			let deadline = Instant::now() + Duration::from_secs(2);
			loop {
				match process.try_wait() {
					Ok(Some(_)) => break,
					Ok(None) => {
						if Instant::now() >= deadline {
							break;
						}
						std::thread::sleep(Duration::from_millis(10));
					}
					Err(_) => break,
				}
			}
			let mut in_ = ProcessPipeInputStream { stdout: process.stdout.take() };
			input_stream_to_string(&mut in_)
		});
		// JAVA: finally { if (tmpCls != null) Files.delete(tmpCls); } — a delete error replaces the body's outcome
		if let Some(tmp) = &tmp_cls {
			files::delete(tmp)?;
		}
		body
	});
	match result {
		Ok(s) => s,
		Err(e) => {
			// JAVA: catch (Exception e): non-Exception throwables (Errors) propagate.
			if !e.is_instance_of(&EXCEPTION) {
				throw(e);
			}
			tracing::error!("Java class disasm error\n{}", get_stack_trace_throwable(&e));
			JStr::from("error")
		}
	}
}

pub fn input_stream_to_string(in_: &mut dyn InputStream) -> JResult<JStr> {
	let mut out = ByteArrayOutputStream::new();
	let mut buf = vec![0i8; 8 * 1024];
	loop {
		let r = in_.read_byte_arr(&mut buf)?;
		if r == -1 {
			break;
		}
		out.write_byte_arr_int_int(&buf, 0, r);
	}
	Ok(out.to_jstring())
}
