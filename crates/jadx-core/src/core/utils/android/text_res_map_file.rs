// Ported from jadx-core/src/main/java/jadx/core/utils/android/TextResMapFile.java

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::Path;

use crate::core::utils::exceptions::jadx_runtime_exception::new_string_throwable;
use crate::java::exceptions::{java_try, throw, JavaThrowable, EXCEPTION, IO_EXCEPTION};
use crate::java::util::HashMap;
use crate::java::{JList, JStr, JStrBuilder};

/// `private static final int SPLIT_POS = 8;`
const SPLIT_POS: i32 = 8;

/// Map an `IOException` raised by the Rust I/O call to the Java exception it stands for.
///
/// `NotFound` / `PermissionDenied` stand for `java.nio.file.NoSuchFileException` /
/// `AccessDeniedException` (raised by `Files.newInputStream` and `Files.write`, message = path);
/// neither class is in the shared core yet, so those kinds are a todo rather than a guessed class.
fn io_exception(e: std::io::Error) -> JavaThrowable {
	match e.kind() {
		std::io::ErrorKind::NotFound => todo!(
			"TextResMapFile.java:43,57: needs crate::java::exceptions::NO_SUCH_FILE_EXCEPTION (java.nio.file.NoSuchFileException, message = the path)"
		),
		std::io::ErrorKind::PermissionDenied => todo!(
			"TextResMapFile.java:43,57: needs crate::java::exceptions::ACCESS_DENIED_EXCEPTION (java.nio.file.AccessDeniedException, message = the path)"
		),
		_ => JavaThrowable::new(&IO_EXCEPTION, e.to_string()),
	}
}

/// `public static Map<Integer, String> read(InputStream is)`
///
/// Overload `read(InputStream)` → `read_input_stream` (OVERLOADS.tsv). The stream is taken by value:
/// Java's try-with-resources closes it (through the `BufferedReader`), which is the drop here.
#[allow(unused_variables)] // `text` is consumed by the pending `BufferedReader` todo below
pub fn read_input_stream(mut is: impl Read) -> HashMap<i32, JStr> {
	match java_try(|| {
		// new BufferedReader(new InputStreamReader(is, UTF_8)): UTF-8 decoding with replacement.
		let mut bytes: Vec<u8> = Vec::new();
		is.read_to_end(&mut bytes).map_err(io_exception)?;
		let text = JStr::from(String::from_utf8_lossy(&bytes).into_owned());
		let mut res_map: HashMap<i32, JStr> = HashMap::new();
		// JAVA: while (true) { String line = br.readLine(); if (line == null) break; parseLine(resMap, line); }
		loop {
			let line: Option<JStr> = todo!(
				"TextResMapFile.java:24: needs crate::java::io::BufferedReader::read_line over the decoded text (java.io.BufferedReader.readLine: a line ends at \\n, \\r or \\r\\n; None at end of input)"
			);
			let Some(line) = line else { break };
			parse_line(&mut res_map, &line);
		}
		Ok(res_map)
	}) {
		Ok(res_map) => res_map,
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			throw(new_string_throwable(Some(JStr::from("Failed to read res-map file")), Some(e)))
		}
		Err(e) => throw(e),
	}
}

/// `private static void parseLine(Map<Integer, String> resMap, String line)`
fn parse_line(res_map: &mut HashMap<i32, JStr>, line: &JStr) {
	// JAVA: int id = Integer.parseInt(line.substring(0, SPLIT_POS), 16);
	let id: i32 = todo!(
		"TextResMapFile.java:37: needs crate::java::Integer::parse_int(&line.substring(0, SPLIT_POS), 16) (Integer.parseInt radix 16: optional leading '+' or '-'; NumberFormatException text \"For input string: \\\"<s>\\\" under radix 16\")"
	);
	// JAVA: String name = line.substring(SPLIT_POS + 1);
	let name = line.substring_from(SPLIT_POS + 1);
	// JAVA: resMap.put(id, name);
	res_map.insert(id, name);
}

/// `public static Map<Integer, String> read(Path resMapFile)`
///
/// Overload `read(Path)` → `read_path` (OVERLOADS.tsv). Its catch-all wraps the inner
/// `JadxRuntimeException` from `read(in)` a second time, as Java does.
pub fn read_path(res_map_file: &Path) -> HashMap<i32, JStr> {
	match java_try(|| {
		// try (InputStream in = Files.newInputStream(resMapFile)) { return read(in); }
		let input = File::open(res_map_file).map_err(io_exception)?;
		Ok(read_input_stream(input))
	}) {
		Ok(res_map) => res_map,
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			throw(new_string_throwable(Some(JStr::from("Failed to read res-map file")), Some(e)))
		}
		Err(e) => throw(e),
	}
}

/// `public static void write(Path resMapFile, Map<Integer, String> inputResMap)`
pub fn write(res_map_file: &Path, input_res_map: &HashMap<i32, JStr>) {
	match java_try(|| {
		// JAVA: Map<Integer, String> resMap = new TreeMap<>(inputResMap);
		let res_map: BTreeMap<i32, &JStr> = input_res_map.iter().map(|(k, v)| (*k, v)).collect();
		// JAVA: List<String> lines = new ArrayList<>(resMap.size());
		let mut lines: JList<JStr> = JList::with_capacity(res_map.len());
		for (key, value) in &res_map {
			// JAVA: lines.add(String.format("%08x=%s", entry.getKey(), entry.getValue()));
			let mut sb = JStrBuilder::new();
			sb.append_str(&format!("{:08x}=", key));
			sb.append(value);
			lines.add(sb.build());
		}
		// JAVA: Files.write(resMapFile, lines, StandardCharsets.UTF_8);
		// Files.write opens (creates or truncates) the target before any line is encoded, so an
		// encoding failure leaves the file created and holding the lines written before it. The
		// BufWriter flushes its buffer on drop, including when a line fails below, as Java's
		// try-with-resources close does. Divergence: Java's 8192-char buffer boundaries decide the
		// exact cut; here the cut is at the line boundary.
		let mut out = BufWriter::new(File::create(res_map_file).map_err(io_exception)?);
		for line in &lines {
			// Each line is followed by the line separator; the UTF-8 encoder reports lone surrogates.
			let s = match String::from_utf16(line.as_utf16()) {
				Ok(s) => s,
				Err(_) => todo!(
					"TextResMapFile.java:57: needs crate::java::exceptions::MALFORMED_INPUT_EXCEPTION (java.nio.charset.MalformedInputException, message \"Input length = 1\", parent IO_EXCEPTION) for a lone surrogate in a line"
				),
			};
			out.write_all(s.as_bytes()).map_err(io_exception)?;
			out.write_all(b"\n").map_err(io_exception)?;
		}
		out.flush().map_err(io_exception)?;
		Ok(())
	}) {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			throw(new_string_throwable(Some(JStr::from("Failed to write res-map file")), Some(e)))
		}
		Err(e) => throw(e),
	}
}
