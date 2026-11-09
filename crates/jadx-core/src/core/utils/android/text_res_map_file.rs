// Ported from jadx-core/src/main/java/jadx/core/utils/android/TextResMapFile.java

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::Path;

use crate::core::utils::exceptions::jadx_runtime_exception::new_string_throwable;
use crate::java::exceptions::{
	java_try, throw, JavaThrowable, ACCESS_DENIED_EXCEPTION, EXCEPTION, FILE_SYSTEM_EXCEPTION, IO_EXCEPTION,
	MALFORMED_INPUT_EXCEPTION, NO_SUCH_FILE_EXCEPTION,
};
use crate::java::io::{new_string, BufferedReader, Charset};
use crate::java::util::HashMap;
use crate::java::{Integer, JList, JStr, JStrBuilder};

/// `private static final int SPLIT_POS = 8;`
const SPLIT_POS: i32 = 8;

/// `strerror(errno)`: std's Display minus the `" (os error N)"` suffix (the JDK's reason text).
fn error_string(e: &std::io::Error) -> String {
	let s = e.to_string();
	match s.rfind(" (os error ") {
		Some(i) => s[..i].to_string(),
		None => s,
	}
}

/// Map an `IOException` raised by a Rust stream call (no path involved) to its Java exception.
fn io_exception(e: std::io::Error) -> JavaThrowable {
	JavaThrowable::new(&IO_EXCEPTION, error_string(&e))
}

/// Map an error from opening `path` (`Files.newInputStream` / `Files.write`) to the
/// `java.nio.file` exception the JDK raises (`UnixException.translateToIOException(file, null)`):
/// ENOENT -> `NoSuchFileException(path)`, EACCES -> `AccessDeniedException(path)`, any other errno
/// -> `FileSystemException(path, null, reason)` whose message is `"<path>: <reason>"`.
fn path_exception(e: std::io::Error, path: &Path) -> JavaThrowable {
	let file = path.display().to_string();
	// Match the raw errno (ENOENT = 2, EACCES = 13), not ErrorKind: std folds EPERM into
	// PermissionDenied, but the JDK maps EPERM to a plain FileSystemException.
	const ENOENT: i32 = 2;
	const EACCES: i32 = 13;
	match e.raw_os_error() {
		Some(ENOENT) => JavaThrowable::new(&NO_SUCH_FILE_EXCEPTION, file),
		Some(EACCES) => JavaThrowable::new(&ACCESS_DENIED_EXCEPTION, file),
		Some(_) => JavaThrowable::new(&FILE_SYSTEM_EXCEPTION, format!("{}: {}", file, error_string(&e))),
		None => JavaThrowable::new(&IO_EXCEPTION, error_string(&e)),
	}
}

/// `public static Map<Integer, String> read(InputStream is)`
///
/// Overload `read(InputStream)` → `read_input_stream` (OVERLOADS.tsv). The stream is taken by value:
/// Java's try-with-resources closes it (through the `BufferedReader`), which is the drop here.
pub fn read_input_stream(mut is: impl Read) -> HashMap<i32, JStr> {
	match java_try(|| {
		// new BufferedReader(new InputStreamReader(is, UTF_8)): UTF-8 decoding, malformed input
		// replaced with U+FFFD as the JDK decoder does (whole input decoded up front).
		let mut bytes: Vec<u8> = Vec::new();
		is.read_to_end(&mut bytes).map_err(io_exception)?;
		let signed: Vec<i8> = bytes.iter().map(|&b| b as i8).collect();
		let text = new_string(&signed, Charset::UTF_8);
		let mut br = BufferedReader::from_jstr(&text);
		let mut res_map: HashMap<i32, JStr> = HashMap::new();
		// JAVA: while (true) { String line = br.readLine(); if (line == null) break; parseLine(resMap, line); }
		loop {
			let line: Option<JStr> = br.read_line()?;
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
	let id: i32 = Integer::parse_int_radix(&line.substring(0, SPLIT_POS), 16);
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
		let input = File::open(res_map_file).map_err(|e| path_exception(e, res_map_file))?;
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
		let mut out = BufWriter::new(File::create(res_map_file).map_err(|e| path_exception(e, res_map_file))?);
		for line in &lines {
			// Each line is followed by the line separator; the UTF-8 encoder reports lone surrogates.
			let s = match String::from_utf16(&line.as_utf16()) {
				Ok(s) => s,
				Err(_) => return Err(JavaThrowable::new(&MALFORMED_INPUT_EXCEPTION, "Input length = 1")),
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
