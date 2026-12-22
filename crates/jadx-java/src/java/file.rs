//! `java.io.File`, `java.nio.file` (`Path` / `Paths` / `Files`, the file exception classes,
//! `FileVisitor`) and `java.security.MessageDigest` (MD5 only), over `std::fs` / `std::path`.
//! Unix (UnixFileSystem / UnixPath) semantics only.
//!
//! Re-exported by `java/mod.rs` / `java/nio.rs` as:
//! - `java::io::File` (this module's `File`, plus `UNCHECKED_IO_EXCEPTION`, `IO_ERROR`),
//! - `java::nio::file` = [`path`] (Java `Path` is `std::path::PathBuf` / `&Path`; its Java methods
//!   are the [`path::JPath`] extension trait; `Path.of` / `Paths.get` are [`path::path_of`] /
//!   [`path::paths_get`]),
//! - `java::nio::files` = [`files`] (`Files.*` as free functions taking `&Path`),
//! - `java::security` = [`security`].
//!
//! Strings: a `File` keeps its Java path string (`JStr`, normalized like `UnixFileSystem.normalize`).
//! A `Path` holds bytes: `Path.of` encodes UTF-8 and throws `InvalidPathException` for NUL or a
//! lone surrogate (as UnixPath does); `Path.toString()` decodes UTF-8 with U+FFFD replacement.
//! `File` operations on a path containing a lone surrogate use `?` for it (the JNU encoder's
//! replacement); a path containing NUL is "invalid" (operations return false / 0, canonicalization
//! throws `IOException("Invalid file path")`), as in the JDK.
//!
//! Known divergences: the temp directory is `std::env::temp_dir()` (honors `TMPDIR`; Java's
//! `java.io.tmpdir` defaults to `/tmp`); `user.dir` is read once at first use, not at JVM start;
//! `BasicFileAttributes` parameters of `FileVisitor` are omitted (no port reads them).

use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, Once};

use super::exceptions::{ThrowableClass, ERROR};
use super::jstr::JStr;
use super::{JResult, JavaThrowable};

/// `java.io.UncheckedIOException extends RuntimeException`.
pub use crate::java::exceptions::UNCHECKED_IO_EXCEPTION;
/// `java.io.IOError extends Error`.
pub static IO_ERROR: ThrowableClass = ThrowableClass { name: "java.io.IOError", parent: Some(&ERROR) };

// ---------------------------------------------------------------------------------------------
// shared helpers
// ---------------------------------------------------------------------------------------------

const SLASH: u16 = b'/' as u16;

/// `System.getProperty("user.dir")` (read once).
static USER_DIR: LazyLock<Option<Vec<u8>>> =
	LazyLock::new(|| std::env::current_dir().ok().map(|p| p.into_os_string().into_vec()));

fn user_dir_jstr() -> JStr {
	match &*USER_DIR {
		Some(b) => bytes_to_jstr(b),
		None => super::exceptions::throw(JavaThrowable::new(&IO_ERROR, "java.io.IOException: user.dir unavailable")),
	}
}

fn bytes_to_jstr(b: &[u8]) -> JStr {
	JStr::from(String::from_utf8_lossy(b).into_owned())
}

fn bytes_to_pathbuf(b: Vec<u8>) -> PathBuf {
	PathBuf::from(OsString::from_vec(b))
}

/// UTF-16 -> UTF-8; a lone surrogate is `None` (strict) or `?` (lossy).
fn utf16_to_utf8(units: &[u16], strict: bool) -> Option<Vec<u8>> {
	let mut out = String::with_capacity(units.len());
	for r in char::decode_utf16(units.iter().copied()) {
		match r {
			Ok(c) => out.push(c),
			Err(_) if strict => return None,
			Err(_) => out.push('?'),
		}
	}
	Some(out.into_bytes())
}

/// PORTING.md §32 D5: `utf16_to_utf8` of a string's units; a LATIN1 string is encoded from its
/// bytes (no widened copy). Same bytes (no LATIN1 unit is a surrogate).
fn jstr_to_utf8(s: &JStr, strict: bool) -> Option<Vec<u8>> {
	match s.units() {
		crate::java::JStrUnits::Latin1(b) => {
			let mut out = Vec::with_capacity(b.len());
			for &c in b {
				if c < 0x80 {
					out.push(c);
				} else {
					out.push(0xC0 | (c >> 6));
					out.push(0x80 | (c & 0x3F));
				}
			}
			Some(out)
		}
		crate::java::JStrUnits::Utf16(u) => utf16_to_utf8(u, strict),
	}
}

/// Collapse redundant `/` and drop a trailing `/` (root `/` kept): `UnixFileSystem.normalize` and
/// the normalization half of `UnixPath.normalizeAndCheck`.
fn normalize_slashes<T: Copy + PartialEq>(s: &[T], slash: T) -> Vec<T> {
	let mut out: Vec<T> = Vec::with_capacity(s.len());
	for &c in s {
		if c == slash && out.last() == Some(&slash) {
			continue;
		}
		out.push(c);
	}
	if out.len() > 1 && out.last() == Some(&slash) {
		out.pop();
	}
	out
}

// ---------------------------------------------------------------------------------------------
// java.io.File
// ---------------------------------------------------------------------------------------------

/// `java.io.File`: an immutable abstract pathname. `==` is `File.equals` (path string equality on
/// Unix), `java_hash` is `File.hashCode`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct File {
	path: JStr,
}

impl File {
	fn from_normalized(path: Vec<u16>) -> File {
		File { path: JStr::from_utf16(&path) }
	}

	fn normalize(s: &JStr) -> Vec<u16> {
		normalize_slashes(&s.as_utf16(), SLASH)
	}

	/// `UnixFileSystem.resolve(String parent, String child)` on normalized strings.
	fn resolve(parent: &[u16], child: &[u16]) -> Vec<u16> {
		if child.is_empty() {
			return parent.to_vec();
		}
		let parent_is_root = parent == [SLASH];
		let mut out = parent.to_vec();
		if child[0] == SLASH {
			if parent_is_root {
				return child.to_vec();
			}
		} else if !parent_is_root {
			out.push(SLASH);
		}
		out.extend_from_slice(child);
		out
	}

	/// `new File(String pathname)`.
	pub fn new(pathname: &JStr) -> File {
		File::from_normalized(File::normalize(pathname))
	}

	/// `new File(String pathname)` (OVERLOADS spelling).
	pub fn new_string(pathname: &JStr) -> File {
		File::new(pathname)
	}

	/// `new File(File parent, String child)` with a non-null parent.
	pub fn new_file_string(parent: &File, child: &JStr) -> File {
		let child = File::normalize(child);
		if parent.path.is_empty() {
			File::from_normalized(File::resolve(&[SLASH], &child))
		} else {
			File::from_normalized(File::resolve(&parent.path.as_utf16(), &child))
		}
	}

	/// `new File(String parent, String child)` with a non-null parent.
	pub fn new_string_string(parent: &JStr, child: &JStr) -> File {
		let child = File::normalize(child);
		if parent.is_empty() {
			File::from_normalized(File::resolve(&[SLASH], &child))
		} else {
			File::from_normalized(File::resolve(&File::normalize(parent), &child))
		}
	}

	/// `Path.toFile()`: `new File(path.toString())`.
	pub fn from_path(path: &Path) -> File {
		File::new(&path::JPath::to_jstring(path))
	}

	/// `getPath()`.
	pub fn get_path(&self) -> JStr {
		self.path.clone()
	}

	/// `toString()` (= `getPath()`).
	pub fn to_jstring(&self) -> JStr {
		self.path.clone()
	}

	fn prefix_length(&self) -> i32 {
		if self.path.units().first() == Some(SLASH) { 1 } else { 0 }
	}

	/// `getName()`.
	pub fn get_name(&self) -> JStr {
		let index = self.path.last_index_of_char(SLASH);
		let prefix_length = self.prefix_length();
		if index < prefix_length {
			return self.path.substring_from(prefix_length);
		}
		self.path.substring_from(index + 1)
	}

	/// `getParent()`.
	pub fn get_parent(&self) -> Option<JStr> {
		let index = self.path.last_index_of_char(SLASH);
		let prefix_length = self.prefix_length();
		if index < prefix_length {
			if prefix_length > 0 && self.path.len_utf16() as i32 > prefix_length {
				return Some(self.path.substring(0, prefix_length));
			}
			return None;
		}
		Some(self.path.substring(0, index))
	}

	/// `getParentFile()`.
	pub fn get_parent_file(&self) -> Option<File> {
		self.get_parent().map(|p| File { path: p })
	}

	/// `isAbsolute()`.
	pub fn is_absolute(&self) -> bool {
		self.prefix_length() != 0
	}

	/// `getAbsolutePath()` (relative paths resolve against `user.dir`).
	pub fn get_absolute_path(&self) -> JStr {
		if self.is_absolute() {
			return self.path.clone();
		}
		let ud = user_dir_jstr();
		JStr::from_utf16(&File::resolve(&ud.as_utf16(), &self.path.as_utf16()))
	}

	/// `getAbsoluteFile()`.
	pub fn get_absolute_file(&self) -> File {
		File::new(&self.get_absolute_path())
	}

	/// `getCanonicalPath()` (throws IOException).
	pub fn get_canonical_path(&self) -> JResult<JStr> {
		if self.is_invalid() {
			return Err(JavaThrowable::new(&super::exceptions::IO_EXCEPTION, "Invalid file path"));
		}
		let abs = self.get_absolute_path();
		let bytes = jstr_to_utf8(&abs, false).unwrap_or_default();
		Ok(bytes_to_jstr(&canonicalize_bytes(&bytes)))
	}

	/// `getCanonicalFile()` (throws IOException).
	pub fn get_canonical_file(&self) -> JResult<File> {
		Ok(File::new(&self.get_canonical_path()?))
	}

	/// `File.isInvalid()`: NUL in the path.
	fn is_invalid(&self) -> bool {
		self.path.index_of_char(0) >= 0
	}

	/// The OS path, `None` when invalid.
	pub(crate) fn os_path(&self) -> Option<PathBuf> {
		if self.is_invalid() {
			return None;
		}
		let b = jstr_to_utf8(&self.path, false).unwrap_or_default();
		// Java's native code resolves "" against nothing: every op on "" fails like a missing file.
		Some(bytes_to_pathbuf(b))
	}

	fn metadata(&self) -> Option<std::fs::Metadata> {
		let p = self.os_path()?;
		if p.as_os_str().is_empty() {
			return None;
		}
		std::fs::metadata(p).ok()
	}

	/// `exists()`.
	pub fn exists(&self) -> bool {
		self.metadata().is_some()
	}

	/// `isDirectory()`.
	pub fn is_directory(&self) -> bool {
		self.metadata().is_some_and(|m| m.is_dir())
	}

	/// `isFile()`.
	pub fn is_file(&self) -> bool {
		self.metadata().is_some_and(|m| m.is_file())
	}

	/// `length()`: 0 when missing or on error.
	pub fn length(&self) -> i64 {
		self.metadata().map_or(0, |m| m.len() as i64)
	}

	/// `lastModified()`: millis, 0 when missing or on error.
	pub fn last_modified(&self) -> i64 {
		self.metadata().and_then(|m| m.modified().ok()).map_or(0, files::system_time_to_millis)
	}

	/// `mkdir()`.
	pub fn mkdir(&self) -> bool {
		match self.os_path() {
			Some(p) if !p.as_os_str().is_empty() => std::fs::create_dir(p).is_ok(),
			_ => false,
		}
	}

	/// `mkdirs()`.
	pub fn mkdirs(&self) -> bool {
		if self.exists() {
			return false;
		}
		if self.mkdir() {
			return true;
		}
		let canon_file = match self.get_canonical_file() {
			Ok(f) => f,
			Err(_) => return false,
		};
		match canon_file.get_parent_file() {
			Some(parent) => (parent.mkdirs() || parent.exists()) && canon_file.mkdir(),
			None => false,
		}
	}

	/// `delete()`: unlink, or rmdir for an (empty) directory.
	pub fn delete(&self) -> bool {
		let p = match self.os_path() {
			Some(p) if !p.as_os_str().is_empty() => p,
			_ => return false,
		};
		match std::fs::symlink_metadata(&p) {
			Ok(m) if m.is_dir() => std::fs::remove_dir(&p).is_ok(),
			Ok(_) => std::fs::remove_file(&p).is_ok(),
			Err(_) => false,
		}
	}

	/// `deleteOnExit()`: deleted (`File.delete()`, reverse registration order) when the process
	/// exits through `exit` / return from `main`. No-op for an invalid path.
	pub fn delete_on_exit(&self) {
		if self.is_invalid() {
			return;
		}
		delete_on_exit_hook::add(self.path.clone());
	}

	/// `toPath()` (unchecked InvalidPathException).
	pub fn to_path(&self) -> PathBuf {
		path::path_of(&self.path)
	}

	/// `File.hashCode()` (Unix): `path.hashCode() ^ 1234321`.
	pub fn java_hash(&self) -> i32 {
		self.path.java_hash() ^ 1234321
	}

	/// `compareTo(File)`: path string order.
	pub fn compare_to(&self, other: &File) -> std::cmp::Ordering {
		self.path.java_cmp(&other.path)
	}
}

impl super::hash::JavaHash for File {
	fn java_hash(&self) -> i32 {
		File::java_hash(self)
	}
}

impl std::fmt::Display for File {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		std::fmt::Display::fmt(&self.path, f)
	}
}

impl std::fmt::Debug for File {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "File({:?})", self.path)
	}
}

/// JDK `canonicalize_md.c`: realpath of the whole path, else of the longest prefix that resolves
/// with the rest appended; then `.` / `..` collapsed textually.
fn canonicalize_bytes(abs: &[u8]) -> Vec<u8> {
	let p = bytes_to_pathbuf(abs.to_vec());
	if let Ok(r) = std::fs::canonicalize(&p) {
		return r.into_os_string().into_vec();
	}
	let mut end = abs.len();
	while let Some(i) = abs[..end].iter().rposition(|&c| c == b'/') {
		if i == 0 {
			break;
		}
		end = i;
		let prefix = bytes_to_pathbuf(abs[..end].to_vec());
		if let Ok(r) = std::fs::canonicalize(&prefix) {
			let mut out = r.into_os_string().into_vec();
			out.extend_from_slice(&abs[end..]);
			return collapse(&out);
		}
	}
	collapse(abs)
}

/// Remove `.` names and resolve `..` names textually in an absolute path.
fn collapse(p: &[u8]) -> Vec<u8> {
	let mut names: Vec<&[u8]> = Vec::new();
	for name in p.split(|&c| c == b'/') {
		match name {
			b"" | b"." => {}
			b".." => {
				names.pop();
			}
			n => names.push(n),
		}
	}
	let mut out = Vec::with_capacity(p.len());
	for n in &names {
		out.push(b'/');
		out.extend_from_slice(n);
	}
	if out.is_empty() {
		out.push(b'/');
	}
	out
}

mod delete_on_exit_hook {
	use super::*;

	static FILES: Mutex<Vec<JStr>> = Mutex::new(Vec::new());
	static INSTALL: Once = Once::new();

	unsafe extern "C" {
		fn atexit(cb: extern "C" fn()) -> std::ffi::c_int;
	}

	extern "C" fn run_hook() {
		let files = match FILES.lock() {
			Ok(mut g) => std::mem::take(&mut *g),
			Err(_) => return,
		};
		for f in files.iter().rev() {
			File::new(f).delete();
		}
	}

	/// `DeleteOnExitHook.add`: a `LinkedHashSet` (first registration keeps its position).
	pub(super) fn add(path: JStr) {
		INSTALL.call_once(|| {
			// SAFETY: registering a plain `extern "C" fn()` with libc's atexit.
			unsafe {
				atexit(run_hook);
			}
		});
		let mut g = FILES.lock().unwrap_or_else(|e| e.into_inner());
		if !g.contains(&path) {
			g.push(path);
		}
	}

	#[cfg(test)]
	pub(super) fn run_now() {
		run_hook();
	}
}

// ---------------------------------------------------------------------------------------------
// java.nio.file
// ---------------------------------------------------------------------------------------------

/// `java.nio.file`: `Path` operations on `std::path::Path`, `Path.of` / `Paths.get`, exception
/// classes, `FileVisitor` / `FileVisitResult`, `FileTime`.
pub mod path {
	use std::cmp::Ordering;
	use std::path::{Path, PathBuf};

	use super::super::exceptions::{throw, ThrowableClass, ILLEGAL_ARGUMENT_EXCEPTION, IO_EXCEPTION};
	use super::super::jstr::JStr;
	use super::super::{JResult, JavaThrowable};
	use super::{bytes_to_jstr, bytes_to_pathbuf, normalize_slashes, utf16_to_utf8, File, OsStrExt, USER_DIR};

	/// `java.nio.file.InvalidPathException extends IllegalArgumentException`.
	pub use crate::java::exceptions::INVALID_PATH_EXCEPTION;
	/// `java.nio.file.FileSystemException extends IOException`.
	pub use crate::java::exceptions::FILE_SYSTEM_EXCEPTION;
	pub use crate::java::exceptions::NO_SUCH_FILE_EXCEPTION;
	pub use crate::java::exceptions::FILE_ALREADY_EXISTS_EXCEPTION;
	pub use crate::java::exceptions::ACCESS_DENIED_EXCEPTION;
	pub use crate::java::exceptions::DIRECTORY_NOT_EMPTY_EXCEPTION;
	pub use crate::java::exceptions::NOT_DIRECTORY_EXCEPTION;
	pub static FILE_SYSTEM_LOOP_EXCEPTION: ThrowableClass =
		ThrowableClass { name: "java.nio.file.FileSystemLoopException", parent: Some(&FILE_SYSTEM_EXCEPTION) };

	/// `new InvalidPathException(input, reason)`: message `"<reason>: <input>"`.
	fn invalid_path(input: &JStr, reason: &str) -> ! {
		throw(JavaThrowable::new(&INVALID_PATH_EXCEPTION, JStr::from(format!("{}: ", reason)).concat(input)))
	}

	/// `FileSystemException.getMessage()`.
	pub(crate) fn fs_exception(
		class: &'static ThrowableClass,
		file: Option<&Path>,
		other: Option<&Path>,
		reason: Option<&str>,
	) -> JavaThrowable {
		if file.is_none() && other.is_none() {
			return match reason {
				Some(r) => JavaThrowable::new(class, r),
				None => JavaThrowable::without_message(class),
			};
		}
		let mut s = String::new();
		if let Some(f) = file {
			s.push_str(&String::from_utf8_lossy(f.as_os_str().as_bytes()));
		}
		if let Some(o) = other {
			s.push_str(" -> ");
			s.push_str(&String::from_utf8_lossy(o.as_os_str().as_bytes()));
		}
		if let Some(r) = reason {
			s.push_str(": ");
			s.push_str(r);
		}
		JavaThrowable::new(class, s)
	}

	// errno values differ between platforms (ENOTEMPTY is 39 on Linux, 66 on macOS).
	pub(crate) const ENOENT: i32 = libc::ENOENT;
	pub(crate) const EACCES: i32 = libc::EACCES;
	pub(crate) const EEXIST: i32 = libc::EEXIST;
	pub(crate) const EXDEV: i32 = libc::EXDEV;
	pub(crate) const ENOTDIR: i32 = libc::ENOTDIR;
	pub(crate) const EISDIR: i32 = libc::EISDIR;
	pub(crate) const ENOTEMPTY: i32 = libc::ENOTEMPTY;
	pub(crate) const ELOOP: i32 = libc::ELOOP;

	/// `strerror(errno)` (std's Display minus the `" (os error N)"` suffix).
	pub(crate) fn error_string(e: &std::io::Error) -> String {
		let s = e.to_string();
		match s.rfind(" (os error ") {
			Some(i) => s[..i].to_string(),
			None => s,
		}
	}

	/// `UnixException.translateToIOException(file, other)`.
	pub(crate) fn translate(e: &std::io::Error, file: &Path, other: Option<&Path>) -> JavaThrowable {
		match e.raw_os_error() {
			Some(EACCES) => fs_exception(&ACCESS_DENIED_EXCEPTION, Some(file), other, None),
			Some(ENOENT) => fs_exception(&NO_SUCH_FILE_EXCEPTION, Some(file), other, None),
			Some(EEXIST) => fs_exception(&FILE_ALREADY_EXISTS_EXCEPTION, Some(file), other, None),
			Some(ELOOP) => fs_exception(
				&FILE_SYSTEM_EXCEPTION,
				Some(file),
				other,
				Some(&format!("{} or unable to access attributes of symbolic link", error_string(e))),
			),
			Some(_) => fs_exception(&FILE_SYSTEM_EXCEPTION, Some(file), other, Some(&error_string(e))),
			None => JavaThrowable::new(&IO_EXCEPTION, error_string(e)),
		}
	}

	/// `Path.of(String)` / `Paths.get(String)`: UnixPath normalization (redundant and trailing `/`
	/// removed); unchecked InvalidPathException for NUL or an unmappable (lone surrogate) char.
	pub fn path_of(s: &JStr) -> PathBuf {
		if s.index_of_char(0) >= 0 {
			invalid_path(s, "Nul character not allowed");
		}
		let norm = normalize_slashes(&s.as_utf16(), b'/' as u16);
		match utf16_to_utf8(&norm, true) {
			Some(b) => bytes_to_pathbuf(b),
			None => invalid_path(s, "Malformed input or input contains unmappable characters"),
		}
	}

	/// `Paths.get(String)` (= `Path.of`).
	pub fn paths_get(s: &JStr) -> PathBuf {
		path_of(s)
	}

	/// The UnixPath byte form of a std path (redundant / trailing `/` removed).
	pub(crate) fn unix_bytes(p: &Path) -> Vec<u8> {
		normalize_slashes(p.as_os_str().as_bytes(), b'/')
	}

	/// Name elements of a normalized UnixPath (`""` has one empty name, `/` none).
	fn names(b: &[u8]) -> Vec<&[u8]> {
		if b.is_empty() {
			return vec![b];
		}
		let body = if b[0] == b'/' { &b[1..] } else { b };
		if body.is_empty() {
			return Vec::new();
		}
		body.split(|&c| c == b'/').collect()
	}

	fn join_names(absolute: bool, names: &[&[u8]]) -> Vec<u8> {
		let mut out = Vec::new();
		if absolute {
			out.push(b'/');
		}
		for (i, n) in names.iter().enumerate() {
			if i > 0 {
				out.push(b'/');
			}
			out.extend_from_slice(n);
		}
		out
	}

	/// UnixPath `resolve` on byte forms.
	pub(crate) fn resolve_bytes(base: &[u8], other: &[u8]) -> Vec<u8> {
		if other.first() == Some(&b'/') {
			return other.to_vec();
		}
		if other.is_empty() {
			return base.to_vec();
		}
		if base.is_empty() {
			return other.to_vec();
		}
		let mut out = base.to_vec();
		if out != b"/" {
			out.push(b'/');
		}
		out.extend_from_slice(other);
		out
	}

	/// `java.nio.file.Path` instance methods on `std::path::Path` (UnixPath semantics: `.` and
	/// `..` names are kept until `normalize()`, unlike std's component iteration).
	pub trait JPath {
		/// `toString()`.
		fn to_jstring(&self) -> JStr;
		/// `getFileName()` (null for `/`).
		fn get_file_name(&self) -> Option<PathBuf>;
		/// `getParent()` (null for `/` and single-name relative paths).
		fn get_parent(&self) -> Option<PathBuf>;
		/// `getRoot()`.
		fn get_root(&self) -> Option<PathBuf>;
		/// `getNameCount()`.
		fn get_name_count(&self) -> i32;
		/// `resolve(String)` (unchecked InvalidPathException).
		fn resolve(&self, other: &JStr) -> PathBuf;
		/// `resolve(Path)`.
		fn resolve_path(&self, other: &Path) -> PathBuf;
		/// `toAbsolutePath()` (unchecked IOError when `user.dir` is unavailable).
		fn to_absolute_path(&self) -> PathBuf;
		/// `normalize()`.
		fn normalize(&self) -> PathBuf;
		/// `startsWith(Path)`: name-wise, same root-ness.
		fn java_starts_with(&self, other: &Path) -> bool;
		/// `equals(Object)`: byte equality of the normalized forms.
		fn java_equals(&self, other: &Path) -> bool;
		/// `compareTo(Path)`: unsigned byte order of the normalized forms.
		fn compare_to(&self, other: &Path) -> Ordering;
		/// `toFile()`.
		fn to_file(&self) -> File;
		/// `relativize(Path)` (UnixPath; unchecked IllegalArgumentException when exactly one of
		/// the paths is absolute).
		fn relativize(&self, other: &Path) -> PathBuf;
		/// `toRealPath(LinkOption...)`: `follow_links == false` is `LinkOption.NOFOLLOW_LINKS`.
		fn to_real_path(&self, follow_links: bool) -> JResult<PathBuf>;
	}

	impl JPath for Path {
		fn to_jstring(&self) -> JStr {
			bytes_to_jstr(&unix_bytes(self))
		}

		fn get_file_name(&self) -> Option<PathBuf> {
			let b = unix_bytes(self);
			let ns = names(&b);
			let last = ns.last()?;
			Some(bytes_to_pathbuf(last.to_vec()))
		}

		fn get_parent(&self) -> Option<PathBuf> {
			let b = unix_bytes(self);
			let ns = names(&b);
			if ns.is_empty() {
				return None;
			}
			let absolute = b.first() == Some(&b'/');
			if ns.len() == 1 {
				return if absolute { Some(PathBuf::from("/")) } else { None };
			}
			Some(bytes_to_pathbuf(join_names(absolute, &ns[..ns.len() - 1])))
		}

		fn get_root(&self) -> Option<PathBuf> {
			if self.as_os_str().as_bytes().first() == Some(&b'/') { Some(PathBuf::from("/")) } else { None }
		}

		fn get_name_count(&self) -> i32 {
			names(&unix_bytes(self)).len() as i32
		}

		fn resolve(&self, other: &JStr) -> PathBuf {
			self.resolve_path(&path_of(other))
		}

		fn resolve_path(&self, other: &Path) -> PathBuf {
			bytes_to_pathbuf(resolve_bytes(&unix_bytes(self), &unix_bytes(other)))
		}

		fn to_absolute_path(&self) -> PathBuf {
			let b = unix_bytes(self);
			if b.first() == Some(&b'/') {
				return bytes_to_pathbuf(b);
			}
			match &*USER_DIR {
				Some(ud) => bytes_to_pathbuf(resolve_bytes(&normalize_slashes(ud, b'/'), &b)),
				None => throw(JavaThrowable::new(
					&super::IO_ERROR,
					"java.io.IOException: Unable to get working directory",
				)),
			}
		}

		fn normalize(&self) -> PathBuf {
			let b = unix_bytes(self);
			let absolute = b.first() == Some(&b'/');
			let mut out: Vec<&[u8]> = Vec::new();
			for n in names(&b) {
				match n {
					b"" | b"." => {}
					b".." => {
						if out.last().is_some_and(|l| *l != b"..") {
							out.pop();
						} else if !absolute {
							out.push(n);
						}
					}
					_ => out.push(n),
				}
			}
			bytes_to_pathbuf(join_names(absolute, &out))
		}

		fn java_starts_with(&self, other: &Path) -> bool {
			let a = unix_bytes(self);
			let b = unix_bytes(other);
			if (a.first() == Some(&b'/')) != (b.first() == Some(&b'/')) {
				return false;
			}
			if b.is_empty() {
				return a.is_empty();
			}
			let (na, nb) = (names(&a), names(&b));
			nb.len() <= na.len() && na.iter().zip(nb.iter()).all(|(x, y)| x == y)
		}

		fn java_equals(&self, other: &Path) -> bool {
			unix_bytes(self) == unix_bytes(other)
		}

		fn compare_to(&self, other: &Path) -> Ordering {
			unix_bytes(self).cmp(&unix_bytes(other))
		}

		fn to_file(&self) -> File {
			File::from_path(self)
		}

		fn relativize(&self, other: &Path) -> PathBuf {
			let this_bytes = unix_bytes(self);
			let obj_bytes = unix_bytes(other);
			if this_bytes == obj_bytes {
				return PathBuf::new();
			}
			// can only relativize paths of the same type
			let this_abs = this_bytes.first() == Some(&b'/');
			if this_abs != (obj_bytes.first() == Some(&b'/')) {
				throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "'other' is different type of Path"));
			}
			// this path is the empty path
			if this_bytes.is_empty() {
				return bytes_to_pathbuf(obj_bytes);
			}
			let has_dot_or_dot_dot = |b: &[u8]| names(b).iter().any(|n| *n == b"." || *n == b"..");
			let (base, child) = if has_dot_or_dot_dot(&this_bytes) || has_dot_or_dot_dot(&obj_bytes) {
				(unix_bytes(&self.normalize()), unix_bytes(&other.normalize()))
			} else {
				(this_bytes.clone(), obj_bytes.clone())
			};
			let base_names = names(&base);
			let child_names = names(&child);
			let base_count = base_names.len();
			let child_count = child_names.len();
			// skip matching names
			let n = base_count.min(child_count);
			let mut i = 0;
			while i < n {
				if base_names[i] != child_names[i] {
					break;
				}
				i += 1;
			}
			// remaining elements in child
			let child_remaining: Vec<u8> =
				if i == child_count { Vec::new() } else { join_names(false, &child_names[i..child_count]) };
			let is_child_empty = child_remaining.is_empty();
			// matched all of base
			if i == base_count {
				return bytes_to_pathbuf(child_remaining);
			}
			// the remainder of base cannot contain ".."
			let base_remaining = join_names(false, &base_names[i..base_count]);
			if has_dot_or_dot_dot(&base_remaining) {
				throw(JavaThrowable::new(
					&ILLEGAL_ARGUMENT_EXCEPTION,
					format!(
						"Unable to compute relative  path from {} to {}",
						bytes_to_jstr(&this_bytes),
						bytes_to_jstr(&obj_bytes)
					),
				));
			}
			// if the base remaining is the empty path then we are done
			if base_remaining.is_empty() {
				return bytes_to_pathbuf(child_remaining);
			}
			// number of ".." needed
			let dotdots = names(&base_remaining).len();
			if dotdots == 0 {
				return bytes_to_pathbuf(child_remaining);
			}
			let mut result: Vec<&[u8]> = vec![b".."; dotdots];
			if !is_child_empty {
				// "../child", "../../child" etc
				result.push(&child_remaining);
			}
			bytes_to_pathbuf(join_names(false, &result))
		}

		fn to_real_path(&self, follow_links: bool) -> JResult<PathBuf> {
			let absolute = self.to_absolute_path();
			if follow_links {
				// realpath(absolute), errors rethrown against `this`
				return std::fs::canonicalize(&absolute).map_err(|e| translate(&e, self, None));
			}
			// if not resolving links then eliminate "." and also ".."
			// where the previous element is not a link.
			let abs_bytes = unix_bytes(&absolute);
			let mut result: Vec<&[u8]> = Vec::new(); // names under fs.rootDirectory()
			for element in names(&abs_bytes) {
				// eliminate "."
				if element == b"." {
					continue;
				}
				// cannot eliminate ".." if previous element is a link
				if element == b".." {
					let result_path = bytes_to_pathbuf(join_names(true, &result));
					let attrs = std::fs::symlink_metadata(&result_path)
						.map_err(|e| translate(&e, &result_path, None))?;
					if !attrs.file_type().is_symlink() {
						// result.getParent(), or the root directory when null
						result.pop();
						continue;
					}
				}
				result.push(element);
			}
			let result_path = bytes_to_pathbuf(join_names(true, &result));
			// check whether file exists (without following links)
			std::fs::symlink_metadata(&result_path).map_err(|e| translate(&e, &result_path, None))?;
			Ok(result_path)
		}
	}

	/// `java.nio.file.FileVisitResult`.
	#[allow(non_camel_case_types)]
	#[derive(Debug, Clone, Copy, PartialEq, Eq)]
	pub enum FileVisitResult {
		CONTINUE,
		TERMINATE,
		SKIP_SUBTREE,
		SKIP_SIBLINGS,
	}

	/// `java.nio.file.FileVisitor<Path>`; the defaults are `SimpleFileVisitor`'s. Exceptions are
	/// IOExceptions (`Err`); an `Err` aborts `Files.walkFileTree` and is returned from it.
	pub trait FileVisitor {
		fn pre_visit_directory(&mut self, _dir: &Path) -> JResult<FileVisitResult> {
			Ok(FileVisitResult::CONTINUE)
		}
		fn visit_file(&mut self, _file: &Path) -> JResult<FileVisitResult> {
			Ok(FileVisitResult::CONTINUE)
		}
		fn visit_file_failed(&mut self, _file: &Path, exc: JavaThrowable) -> JResult<FileVisitResult> {
			Err(exc)
		}
		fn post_visit_directory(&mut self, _dir: &Path, exc: Option<JavaThrowable>) -> JResult<FileVisitResult> {
			match exc {
				Some(e) => Err(e),
				None => Ok(FileVisitResult::CONTINUE),
			}
		}
	}

	/// `java.nio.file.attribute.FileTime` (millisecond view only).
	#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
	pub struct FileTime {
		millis: i64,
	}

	impl FileTime {
		pub fn from_millis(millis: i64) -> FileTime {
			FileTime { millis }
		}
		/// `toMillis()`.
		pub fn to_millis(&self) -> i64 {
			self.millis
		}
	}
}

// ---------------------------------------------------------------------------------------------
// java.nio.file.Files
// ---------------------------------------------------------------------------------------------

/// `java.nio.file.Files` static methods. Default open options as in the JDK
/// (`write*`: CREATE, TRUNCATE_EXISTING, WRITE).
pub mod files {
	use std::fs;
	use std::hash::{BuildHasher, Hasher};
	use std::io::{Read, Write};
	use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
	use std::path::{Path, PathBuf};
	use std::sync::atomic::{AtomicU64, Ordering};
	use std::time::{SystemTime, UNIX_EPOCH};

	use super::super::exceptions::{throw, ILLEGAL_ARGUMENT_EXCEPTION, IO_EXCEPTION};
	use super::super::jstr::JStr;
	use super::super::{JResult, JavaThrowable};
	use super::path::{
		self, fs_exception, path_of, resolve_bytes, translate, unix_bytes, FileTime, FileVisitResult, FileVisitor,
		JPath, DIRECTORY_NOT_EMPTY_EXCEPTION, ENOTDIR, ENOTEMPTY, EEXIST, EISDIR, EXDEV, FILE_ALREADY_EXISTS_EXCEPTION,
		FILE_SYSTEM_LOOP_EXCEPTION, NOT_DIRECTORY_EXCEPTION, NO_SUCH_FILE_EXCEPTION,
	};
	use super::{bytes_to_pathbuf, jstr_to_utf8, OsStrExt, UNCHECKED_IO_EXCEPTION};

	/// `java.nio.charset.CharacterCodingException extends IOException`.
	pub use crate::java::exceptions::CHARACTER_CODING_EXCEPTION;
	/// `java.nio.charset.MalformedInputException` (message `"Input length = N"`).
	pub use crate::java::exceptions::MALFORMED_INPUT_EXCEPTION;
	/// `java.nio.charset.UnmappableCharacterException` (message `"Input length = N"`).
	pub use crate::java::exceptions::UNMAPPABLE_CHARACTER_EXCEPTION;

	pub(crate) fn system_time_to_millis(t: SystemTime) -> i64 {
		match t.duration_since(UNIX_EPOCH) {
			Ok(d) => d.as_millis() as i64,
			Err(e) => {
				let d = e.duration();
				// floor toward negative infinity, as FileTime.toMillis
				let ms = d.as_millis() as i64;
				if d.as_nanos() % 1_000_000 != 0 { -ms - 1 } else { -ms }
			}
		}
	}

	fn i8s(b: &[u8]) -> Vec<i8> {
		b.iter().map(|&x| x as i8).collect()
	}

	fn u8s(b: &[i8]) -> Vec<u8> {
		b.iter().map(|&x| x as u8).collect()
	}

	/// `Files.isDirectory(path)` (follows links; false on any error).
	pub fn is_directory(path: &Path) -> bool {
		!path.as_os_str().is_empty() && fs::metadata(path).is_ok_and(|m| m.is_dir())
	}

	/// `Files.isRegularFile(path)` (follows links; false on any error).
	pub fn is_regular_file(path: &Path) -> bool {
		!path.as_os_str().is_empty() && fs::metadata(path).is_ok_and(|m| m.is_file())
	}

	/// `Files.exists(path)` (follows links).
	pub fn exists(path: &Path) -> bool {
		!path.as_os_str().is_empty() && fs::metadata(path).is_ok()
	}

	/// `Files.isReadable(path)` (`UnixFileSystemProvider.isReadable`: `access(path, R_OK) == 0`;
	/// follows links, directories included, false on any error). An empty path is accessed as `.`
	/// (`UnixPath.getByteArrayForSysCalls`).
	pub fn is_readable(path: &Path) -> bool {
		unsafe extern "C" {
			fn access(path: *const std::ffi::c_char, mode: std::ffi::c_int) -> std::ffi::c_int;
		}
		const R_OK: std::ffi::c_int = 4;
		let mut bytes = unix_bytes(path);
		if bytes.is_empty() {
			bytes.push(b'.');
		}
		let Ok(c) = std::ffi::CString::new(bytes) else {
			return false;
		};
		// SAFETY: `c` is a valid NUL-terminated string that outlives the call.
		unsafe { access(c.as_ptr(), R_OK) == 0 }
	}

	/// `Files.size(path)`.
	pub fn size(path: &Path) -> JResult<i64> {
		fs::metadata(path).map(|m| m.len() as i64).map_err(|e| translate(&e, path, None))
	}

	/// `Files.getLastModifiedTime(path)` (follows links).
	pub fn get_last_modified_time(path: &Path) -> JResult<FileTime> {
		let m = fs::metadata(path).map_err(|e| translate(&e, path, None))?;
		let t = m.modified().map_err(|e| translate(&e, path, None))?;
		Ok(FileTime::from_millis(system_time_to_millis(t)))
	}

	/// `Files.delete(path)`: NoSuchFileException if missing, DirectoryNotEmptyException.
	pub fn delete(path: &Path) -> JResult<()> {
		if delete_if_exists(path)? {
			Ok(())
		} else {
			Err(fs_exception(&NO_SUCH_FILE_EXCEPTION, Some(path), None, None))
		}
	}

	/// `Files.deleteIfExists(path)`.
	pub fn delete_if_exists(path: &Path) -> JResult<bool> {
		let m = match fs::symlink_metadata(path) {
			Ok(m) => m,
			Err(e) if e.raw_os_error() == Some(path::ENOENT) => return Ok(false),
			Err(e) => return Err(translate(&e, path, None)),
		};
		let r = if m.is_dir() { fs::remove_dir(path) } else { fs::remove_file(path) };
		match r {
			Ok(()) => Ok(true),
			Err(e) if e.raw_os_error() == Some(path::ENOENT) => Ok(false),
			Err(e) if m.is_dir() && matches!(e.raw_os_error(), Some(EEXIST) | Some(ENOTEMPTY)) => {
				Err(fs_exception(&DIRECTORY_NOT_EMPTY_EXCEPTION, Some(path), None, None))
			}
			Err(e) => Err(translate(&e, path, None)),
		}
	}

	/// `Files.createFile(path)`: FileAlreadyExistsException when present.
	pub fn create_file(path: &Path) -> JResult<PathBuf> {
		create_file_mode(path, 0o666)?;
		Ok(path.to_path_buf())
	}

	fn create_file_mode(path: &Path, mode: u32) -> JResult<fs::File> {
		fs::OpenOptions::new()
			.write(true)
			.create_new(true)
			.mode(mode)
			.open(path)
			.map_err(|e| translate(&e, path, None))
	}

	/// `Files.createDirectory(path)`.
	pub fn create_directory(path: &Path) -> JResult<PathBuf> {
		create_directory_mode(path, 0o777)?;
		Ok(path.to_path_buf())
	}

	fn create_directory_mode(path: &Path, mode: u32) -> JResult<()> {
		fs::DirBuilder::new().mode(mode).create(path).map_err(|e| translate(&e, path, None))
	}

	fn random_u64() -> u64 {
		static COUNTER: AtomicU64 = AtomicU64::new(0);
		let mut h = std::collections::hash_map::RandomState::new().build_hasher();
		h.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
		h.write_u128(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
		h.write_u32(std::process::id());
		h.finish()
	}

	/// `TempFileHelper.generatePath`.
	fn generate_path(prefix: &JStr, suffix: &JStr, dir: &Path) -> PathBuf {
		let s = prefix.concat(&JStr::from(random_u64().to_string())).concat(suffix);
		let name = path_of(&s);
		if name.get_parent().is_some() || name.get_file_name().is_none() {
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "Invalid prefix or suffix"));
		}
		dir.resolve_path(&name)
	}

	/// `java.io.tmpdir` (see module docs: `std::env::temp_dir()`).
	fn tmpdir() -> PathBuf {
		bytes_to_pathbuf(unix_bytes(&std::env::temp_dir()))
	}

	/// `TempFileHelper.create`.
	fn create_temp(dir: Option<&Path>, prefix: &JStr, suffix: &JStr, directory: bool) -> JResult<PathBuf> {
		let dir = match dir {
			Some(d) => d.to_path_buf(),
			None => tmpdir(),
		};
		loop {
			let f = generate_path(prefix, suffix, &dir);
			let r = if directory { create_directory_mode(&f, 0o700) } else { create_file_mode(&f, 0o600).map(|_| ()) };
			match r {
				Ok(()) => return Ok(f),
				Err(e) if e.is_instance_of(&FILE_ALREADY_EXISTS_EXCEPTION) => continue,
				Err(e) => return Err(e),
			}
		}
	}

	/// `Files.createTempDirectory(String prefix)`.
	pub fn create_temp_directory(prefix: &JStr) -> JResult<PathBuf> {
		create_temp(None, prefix, &JStr::new(), true)
	}

	/// `Files.createTempDirectory(Path dir, String prefix)`.
	pub fn create_temp_directory_in(dir: &Path, prefix: &JStr) -> JResult<PathBuf> {
		create_temp(Some(dir), prefix, &JStr::new(), true)
	}

	/// `Files.createTempFile(String prefix, String suffix)` (`None` suffix -> `.tmp`).
	pub fn create_temp_file(prefix: &JStr, suffix: &JStr) -> JResult<PathBuf> {
		create_temp(None, prefix, suffix, false)
	}

	/// `Files.createTempFile(Path dir, String prefix, String suffix)`.
	pub fn create_temp_file_in(dir: &Path, prefix: &JStr, suffix: &JStr) -> JResult<PathBuf> {
		create_temp(Some(dir), prefix, suffix, false)
	}

	/// `Files.list(dir)`: opening fails with an IOException (`Err`, NotDirectoryException for a
	/// non-directory); an error while iterating is an `Err` item holding an UncheckedIOException.
	pub fn list(dir: &Path) -> JResult<Box<dyn Iterator<Item = JResult<PathBuf>>>> {
		let rd = open_dir(dir)?;
		let base = unix_bytes(dir);
		let dir = dir.to_path_buf();
		Ok(Box::new(rd.map(move |r| match r {
			Ok(de) => Ok(bytes_to_pathbuf(resolve_bytes(&base, de.file_name().as_bytes()))),
			Err(e) => Err(unchecked(translate(&e, &dir, None))),
		})))
	}

	fn open_dir(dir: &Path) -> JResult<fs::ReadDir> {
		let p: &Path = if dir.as_os_str().is_empty() { Path::new(".") } else { dir };
		fs::read_dir(p).map_err(|e| {
			if e.raw_os_error() == Some(ENOTDIR) {
				fs_exception(&NOT_DIRECTORY_EXCEPTION, Some(dir), None, None)
			} else {
				translate(&e, dir, None)
			}
		})
	}

	/// `new UncheckedIOException(cause)`.
	fn unchecked(cause: JavaThrowable) -> JavaThrowable {
		JavaThrowable::new(&UNCHECKED_IO_EXCEPTION, cause.to_string()).with_cause(cause)
	}

	// --- FileTreeWalker ---

	enum Ev {
		StartDir(PathBuf),
		Entry(PathBuf, Option<JavaThrowable>),
		EndDir(PathBuf, Option<JavaThrowable>),
	}

	struct Frame {
		dir: PathBuf,
		base: Vec<u8>,
		iter: fs::ReadDir,
		key: (u64, u64),
		skipped: bool,
	}

	struct Walker {
		follow_links: bool,
		stack: Vec<Frame>,
	}

	impl Walker {
		fn attrs(&self, file: &Path) -> JResult<fs::Metadata> {
			let p: &Path = if file.as_os_str().is_empty() { Path::new(".") } else { file };
			if self.follow_links {
				if let Ok(m) = fs::metadata(p) {
					return Ok(m);
				}
			}
			fs::symlink_metadata(p).map_err(|e| translate(&e, file, None))
		}

		fn visit(&mut self, entry: PathBuf) -> Ev {
			let attrs = match self.attrs(&entry) {
				Ok(a) => a,
				Err(e) => return Ev::Entry(entry, Some(e)),
			};
			if !attrs.is_dir() {
				return Ev::Entry(entry, None);
			}
			let key = (attrs.dev(), attrs.ino());
			if self.follow_links && self.stack.iter().any(|f| f.key == key) {
				let e = fs_exception(&FILE_SYSTEM_LOOP_EXCEPTION, Some(&entry), None, None);
				return Ev::Entry(entry, Some(e));
			}
			match open_dir(&entry) {
				Ok(iter) => {
					self.stack.push(Frame { base: unix_bytes(&entry), dir: entry.clone(), iter, key, skipped: false });
					Ev::StartDir(entry)
				}
				Err(e) => Ev::Entry(entry, Some(e)),
			}
		}

		fn next(&mut self) -> Option<Ev> {
			let top = self.stack.last_mut()?;
			if top.skipped {
				let f = self.stack.pop()?;
				return Some(Ev::EndDir(f.dir, None));
			}
			match top.iter.next() {
				None => {
					let f = self.stack.pop()?;
					Some(Ev::EndDir(f.dir, None))
				}
				Some(Err(e)) => {
					let f = self.stack.pop()?;
					let exc = translate(&e, &f.dir, None);
					Some(Ev::EndDir(f.dir, Some(exc)))
				}
				Some(Ok(de)) => {
					let entry = bytes_to_pathbuf(resolve_bytes(&top.base, de.file_name().as_bytes()));
					Some(self.visit(entry))
				}
			}
		}

		fn pop(&mut self) {
			self.stack.pop();
		}

		fn skip_remaining_siblings(&mut self) {
			if let Some(top) = self.stack.last_mut() {
				top.skipped = true;
			}
		}
	}

	/// `Files.walk(start, FileVisitOption.FOLLOW_LINKS)`: lazy, depth-first, `start` first. A
	/// failure on `start` is the `Err` of this call; later failures (including
	/// FileSystemLoopException) are `Err` items holding an UncheckedIOException.
	pub fn walk_follow_links(start: &Path) -> JResult<Box<dyn Iterator<Item = JResult<PathBuf>>>> {
		walk_impl(start, true)
	}

	/// `Files.walk(start)` (links not followed).
	pub fn walk(start: &Path) -> JResult<Box<dyn Iterator<Item = JResult<PathBuf>>>> {
		walk_impl(start, false)
	}

	fn walk_impl(start: &Path, follow_links: bool) -> JResult<Box<dyn Iterator<Item = JResult<PathBuf>>>> {
		let mut walker = Walker { follow_links, stack: Vec::new() };
		let first = match walker.visit(start.to_path_buf()) {
			Ev::StartDir(p) | Ev::Entry(p, None) => p,
			Ev::Entry(_, Some(e)) | Ev::EndDir(_, Some(e)) => return Err(e),
			Ev::EndDir(p, None) => p,
		};
		let mut first = Some(first);
		let mut failed = false;
		Ok(Box::new(std::iter::from_fn(move || {
			if let Some(f) = first.take() {
				return Some(Ok(f));
			}
			if failed {
				return None;
			}
			loop {
				match walker.next()? {
					Ev::Entry(_, Some(e)) | Ev::EndDir(_, Some(e)) => {
						failed = true;
						return Some(Err(unchecked(e)));
					}
					Ev::EndDir(_, None) => continue,
					Ev::StartDir(p) | Ev::Entry(p, None) => return Some(Ok(p)),
				}
			}
		})))
	}

	/// `Files.walkFileTree(start, visitor)` (no FOLLOW_LINKS, unlimited depth); returns `start`.
	pub fn walk_file_tree(start: &Path, visitor: &mut dyn FileVisitor) -> JResult<PathBuf> {
		let mut walker = Walker { follow_links: false, stack: Vec::new() };
		let mut ev = Some(walker.visit(start.to_path_buf()));
		while let Some(e) = ev {
			let result = match e {
				Ev::Entry(p, Some(exc)) => visitor.visit_file_failed(&p, exc)?,
				Ev::Entry(p, None) => visitor.visit_file(&p)?,
				Ev::StartDir(p) => {
					let r = visitor.pre_visit_directory(&p)?;
					if r == FileVisitResult::SKIP_SUBTREE || r == FileVisitResult::SKIP_SIBLINGS {
						walker.pop();
					}
					r
				}
				Ev::EndDir(p, exc) => visitor.post_visit_directory(&p, exc)?,
			};
			match result {
				FileVisitResult::CONTINUE | FileVisitResult::SKIP_SUBTREE => {}
				FileVisitResult::TERMINATE => break,
				FileVisitResult::SKIP_SIBLINGS => walker.skip_remaining_siblings(),
			}
			ev = walker.next();
		}
		Ok(start.to_path_buf())
	}

	// --- content ---

	fn read_bytes_raw(path: &Path) -> JResult<Vec<u8>> {
		let mut f = fs::File::open(path).map_err(|e| translate(&e, path, None))?;
		let mut buf = Vec::new();
		match f.read_to_end(&mut buf) {
			Ok(_) => Ok(buf),
			// JDK: read() on a directory fd throws a plain IOException
			Err(e) if e.raw_os_error() == Some(EISDIR) => Err(JavaThrowable::new(&IO_EXCEPTION, "Is a directory")),
			Err(e) => Err(JavaThrowable::new(&IO_EXCEPTION, path::error_string(&e))),
		}
	}

	/// `Files.readAllBytes(path)`.
	pub fn read_all_bytes(path: &Path) -> JResult<Vec<i8>> {
		Ok(i8s(&read_bytes_raw(path)?))
	}

	/// `Files.readString(path)` (UTF-8; malformed input -> MalformedInputException).
	pub fn read_string(path: &Path) -> JResult<JStr> {
		let bytes = read_bytes_raw(path)?;
		match String::from_utf8(bytes) {
			Ok(s) => Ok(JStr::from(s)),
			Err(e) => {
				let len = e.utf8_error().error_len().unwrap_or(1);
				Err(JavaThrowable::new(&MALFORMED_INPUT_EXCEPTION, format!("Input length = {}", len)))
			}
		}
	}

	fn write_raw(path: &Path, data: &[u8]) -> JResult<()> {
		write_chunks(path, |w| w(data)).map_err(|e| e.into_throwable(path))
	}

	/// Not Java: why [`write_plain`] / [`write_chunks`] failed, before it is a Java exception
	/// (so a thread that must not create Java objects can report it to one that may).
	#[derive(Debug)]
	pub enum WriteError {
		Open(std::io::Error),
		Write(std::io::Error),
	}

	impl WriteError {
		/// The exception `Files.write(path, ..)` throws for this error.
		pub fn into_throwable(self, path: &Path) -> JavaThrowable {
			match self {
				WriteError::Open(e) => translate(&e, path, None),
				WriteError::Write(e) => JavaThrowable::new(&IO_EXCEPTION, path::error_string(&e)),
			}
		}
	}

	/// Not Java: `write` that reports a failure as a plain [`WriteError`].
	pub fn write_plain(path: &Path, data: &[u8]) -> Result<(), WriteError> {
		write_chunks(path, |w| w(data))
	}

	/// Not Java: opens `path` as `Files.write` does and writes the pieces `fill` passes to its
	/// argument, in order.
	pub fn write_chunks(
		path: &Path,
		fill: impl FnOnce(&mut dyn FnMut(&[u8]) -> Result<(), WriteError>) -> Result<(), WriteError>,
	) -> Result<(), WriteError> {
		let mut f = fs::OpenOptions::new()
			.write(true)
			.create(true)
			.truncate(true)
			.open(path)
			.map_err(WriteError::Open)?;
		fill(&mut |data| f.write_all(data).map_err(WriteError::Write))
	}

	/// `Files.write(path, bytes)` (CREATE, TRUNCATE_EXISTING, WRITE).
	pub fn write(path: &Path, data: &[i8]) -> JResult<()> {
		// PORTING.md 31 a M2: the bytes are written as they are, without a full `u8` copy.
		// SAFETY: `i8` and `u8` have the same size, alignment and validity (every bit pattern).
		let bytes: &[u8] = unsafe { std::slice::from_raw_parts(data.as_ptr().cast::<u8>(), data.len()) };
		write_raw(path, bytes)
	}

	/// `Files.writeString(path, csq)` / `writeString(path, csq, UTF_8, ...)` (CREATE,
	/// TRUNCATE_EXISTING, WRITE); a lone surrogate -> UnmappableCharacterException before opening.
	pub fn write_string(path: &Path, csq: &JStr) -> JResult<()> {
		match jstr_to_utf8(csq, true) {
			Some(b) => write_raw(path, &b),
			None => Err(JavaThrowable::new(&UNMAPPABLE_CHARACTER_EXCEPTION, "Input length = 1")),
		}
	}

	/// `Files.newOutputStream(path)` (CREATE, TRUNCATE_EXISTING, WRITE): open errors are the NIO
	/// exceptions (`NoSuchFileException`, `AccessDeniedException`, `FileSystemException ... Is a
	/// directory`); writes after `close()` throw `ClosedChannelException`. Unbuffered, like the
	/// JDK's channel stream.
	pub fn new_output_stream(path: &Path) -> JResult<Box<dyn crate::java::io::OutputStream>> {
		let f = fs::OpenOptions::new()
			.write(true)
			.create(true)
			.truncate(true)
			.open(path)
			.map_err(|e| translate(&e, path, None))?;
		Ok(Box::new(ChannelOutputStream { file: Some(f) }))
	}

	/// `sun.nio.ch.ChannelOutputStream` over a `FileChannel`.
	struct ChannelOutputStream {
		file: Option<fs::File>,
	}

	impl ChannelOutputStream {
		fn write_all(&mut self, data: &[u8]) -> JResult<()> {
			let Some(f) = self.file.as_mut() else {
				return Err(JavaThrowable::without_message(&crate::java::nio::channels::CLOSED_CHANNEL_EXCEPTION));
			};
			f.write_all(data).map_err(|e| JavaThrowable::new(&IO_EXCEPTION, path::error_string(&e)))
		}
	}

	impl crate::java::io::OutputStream for ChannelOutputStream {
		fn write(&mut self, b: i32) -> JResult<()> {
			self.write_all(&[b as u8])
		}

		fn write_byte_arr_int_int(&mut self, b: &[i8], off: i32, len: i32) -> JResult<()> {
			crate::java::io::check_from_index_size(off, len, b.len() as i32);
			if len == 0 {
				return Ok(());
			}
			self.write_all(&u8s(&b[off as usize..(off + len) as usize]))
		}

		fn close(&mut self) -> JResult<()> {
			self.file = None;
			Ok(())
		}
	}

	/// `Files.copy(InputStream in, Path target, [REPLACE_EXISTING])`. `read` is the stream's
	/// `read(byte[])` (returns -1 at end). Returns the number of bytes copied.
	pub fn copy(
		read: &mut dyn FnMut(&mut [i8]) -> JResult<i32>,
		target: &Path,
		replace_existing: bool,
	) -> JResult<i64> {
		if replace_existing {
			delete_if_exists(target)?;
		}
		let mut out = create_file_mode(target, 0o666)?;
		let mut buf = vec![0i8; 8192];
		let mut n: i64 = 0;
		loop {
			let r = read(&mut buf)?;
			if r < 0 {
				break;
			}
			out.write_all(&u8s(&buf[..r as usize]))
				.map_err(|e| JavaThrowable::new(&IO_EXCEPTION, path::error_string(&e)))?;
			n += r as i64;
		}
		Ok(n)
	}

	/// `Files.copy(Path source, Path target, [REPLACE_EXISTING])` for regular files.
	pub fn copy_path(source: &Path, target: &Path, replace_existing: bool) -> JResult<PathBuf> {
		let data = read_bytes_raw(source)?;
		if !replace_existing && fs::symlink_metadata(target).is_ok() {
			return Err(fs_exception(&FILE_ALREADY_EXISTS_EXCEPTION, Some(target), None, None));
		}
		if replace_existing {
			delete_if_exists(target)?;
		}
		let mut out = create_file_mode(target, 0o666)?;
		out.write_all(&data).map_err(|e| JavaThrowable::new(&IO_EXCEPTION, path::error_string(&e)))?;
		Ok(target.to_path_buf())
	}

	/// `Files.move(source, target, [REPLACE_EXISTING])` (`UnixCopyFile.move`).
	pub fn move_(source: &Path, target: &Path, replace_existing: bool) -> JResult<PathBuf> {
		let src_attrs = fs::symlink_metadata(source).map_err(|e| translate(&e, source, None))?;
		if let Ok(t) = fs::symlink_metadata(target) {
			if t.dev() == src_attrs.dev() && t.ino() == src_attrs.ino() {
				return Ok(target.to_path_buf());
			}
			if !replace_existing {
				return Err(fs_exception(&FILE_ALREADY_EXISTS_EXCEPTION, Some(target), None, None));
			}
			let r = if t.is_dir() { fs::remove_dir(target) } else { fs::remove_file(target) };
			if let Err(e) = r {
				if t.is_dir() && matches!(e.raw_os_error(), Some(EEXIST) | Some(ENOTEMPTY)) {
					return Err(fs_exception(&DIRECTORY_NOT_EMPTY_EXCEPTION, Some(target), None, None));
				}
				return Err(translate(&e, target, None));
			}
		}
		match fs::rename(source, target) {
			Ok(()) => Ok(target.to_path_buf()),
			Err(e) if e.raw_os_error() == Some(EXDEV) && src_attrs.is_file() => {
				copy_path(source, target, false)?;
				delete(source)?;
				Ok(target.to_path_buf())
			}
			Err(e) if e.raw_os_error() == Some(EXDEV) => Err(fs_exception(
				&path::FILE_SYSTEM_EXCEPTION,
				Some(source),
				Some(target),
				Some(&path::error_string(&e)),
			)),
			Err(e) => Err(translate(&e, source, Some(target))),
		}
	}
}

// ---------------------------------------------------------------------------------------------
// java.security.MessageDigest
// ---------------------------------------------------------------------------------------------

/// `java.security`: `MessageDigest` (MD5 only).
pub mod security {
	use super::super::exceptions::{ThrowableClass, EXCEPTION};
	use super::super::jstr::JStr;
	use super::super::{JResult, JavaThrowable};

	/// `java.security.GeneralSecurityException extends Exception`.
	pub static GENERAL_SECURITY_EXCEPTION: ThrowableClass =
		ThrowableClass { name: "java.security.GeneralSecurityException", parent: Some(&EXCEPTION) };
	/// `java.security.NoSuchAlgorithmException extends GeneralSecurityException`.
	pub static NO_SUCH_ALGORITHM_EXCEPTION: ThrowableClass = ThrowableClass {
		name: "java.security.NoSuchAlgorithmException",
		parent: Some(&GENERAL_SECURITY_EXCEPTION),
	};

	/// `java.security.MessageDigest` (MD5).
	#[derive(Clone)]
	pub struct MessageDigest {
		state: [u32; 4],
		buf: Vec<u8>,
		len: u64,
	}

	const S: [u32; 64] = [
		7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14,
		20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6,
		10, 15, 21,
	];

	const INIT: [u32; 4] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476];

	fn k(i: usize) -> u32 {
		((i as f64 + 1.0).sin().abs() * 4294967296.0) as u32
	}

	impl MessageDigest {
		/// `MessageDigest.getInstance(algorithm)` (case-insensitive; only "MD5").
		pub fn get_instance(algorithm: &JStr) -> JResult<MessageDigest> {
			if algorithm.to_string_lossy().eq_ignore_ascii_case("MD5") && algorithm.len_utf16() == 3 {
				Ok(MessageDigest { state: INIT, buf: Vec::new(), len: 0 })
			} else {
				Err(JavaThrowable::new(
					&NO_SUCH_ALGORITHM_EXCEPTION,
					JStr::from("").concat(algorithm).concat(&JStr::from(" MessageDigest not available")),
				))
			}
		}

		/// `getAlgorithm()`.
		pub fn get_algorithm(&self) -> JStr {
			JStr::from("MD5")
		}

		/// `update(byte[])`.
		pub fn update(&mut self, data: &[i8]) {
			self.len = self.len.wrapping_add(data.len() as u64);
			self.buf.extend(data.iter().map(|&b| b as u8));
			let full = self.buf.len() / 64 * 64;
			let blocks: Vec<u8> = self.buf.drain(..full).collect();
			for chunk in blocks.chunks(64) {
				self.process(chunk);
			}
		}

		/// `update(byte)`.
		pub fn update_byte(&mut self, b: i8) {
			self.update(&[b]);
		}

		/// `digest()`: finishes and resets.
		pub fn digest(&mut self) -> Vec<i8> {
			let bit_len = self.len.wrapping_mul(8);
			let mut tail = std::mem::take(&mut self.buf);
			tail.push(0x80);
			while tail.len() % 64 != 56 {
				tail.push(0);
			}
			tail.extend_from_slice(&bit_len.to_le_bytes());
			for chunk in tail.chunks(64) {
				self.process(chunk);
			}
			let out: Vec<i8> = self.state.iter().flat_map(|w| w.to_le_bytes()).map(|b| b as i8).collect();
			self.reset();
			out
		}

		/// `digest(byte[])`: `update(input)` then `digest()`.
		pub fn digest_byte_arr(&mut self, input: &[i8]) -> Vec<i8> {
			self.update(input);
			self.digest()
		}

		/// `reset()`.
		pub fn reset(&mut self) {
			self.state = INIT;
			self.buf.clear();
			self.len = 0;
		}

		fn process(&mut self, chunk: &[u8]) {
			let m: Vec<u32> =
				chunk.chunks(4).map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]])).collect();
			let [mut a, mut b, mut c, mut d] = self.state;
			for i in 0..64 {
				let (f, g) = match i / 16 {
					0 => ((b & c) | (!b & d), i),
					1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
					2 => (b ^ c ^ d, (3 * i + 5) % 16),
					_ => (c ^ (b | !d), (7 * i) % 16),
				};
				let f2 = f.wrapping_add(a).wrapping_add(k(i)).wrapping_add(m[g]);
				a = d;
				d = c;
				c = b;
				b = b.wrapping_add(f2.rotate_left(S[i]));
			}
			self.state[0] = self.state[0].wrapping_add(a);
			self.state[1] = self.state[1].wrapping_add(b);
			self.state[2] = self.state[2].wrapping_add(c);
			self.state[3] = self.state[3].wrapping_add(d);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::files;
	use super::path::*;
	use super::security::MessageDigest;
	use super::*;
	use crate::java::exceptions::{java_try, IO_EXCEPTION};

	fn j(s: &str) -> JStr {
		JStr::from(s)
	}

	fn scratch() -> PathBuf {
		files::create_temp_directory(&j("jadx-file-test-")).unwrap()
	}

	#[test]
	fn file_names_and_parents() {
		let f = File::new(&j("a//b/c/"));
		assert_eq!(f.get_path(), "a/b/c");
		assert_eq!(f.get_name(), "c");
		assert_eq!(f.get_parent().unwrap(), "a/b");
		assert_eq!(File::new(&j("/")).get_name(), "");
		assert!(File::new(&j("/")).get_parent().is_none());
		assert_eq!(File::new(&j("/a")).get_parent().unwrap(), "/");
		assert!(File::new(&j("a")).get_parent_file().is_none());
		assert_eq!(File::new_file_string(&File::new(&j("")), &j("x")).get_path(), "/x");
		assert_eq!(File::new_file_string(&File::new(&j("/")), &j("x")).get_path(), "/x");
		assert_eq!(File::new_file_string(&File::new(&j("d")), &j("/x/")).get_path(), "d/x");
		assert_eq!(File::new_file_string(&File::new(&j("d")), &j("")).get_path(), "d");
		assert_eq!(File::new_string_string(&j("p/"), &j("q")).get_path(), "p/q");
		assert_eq!(File::new(&j("x")), File::new(&j("x/")));
		assert_eq!(File::new(&j("ab")).java_hash(), j("ab").java_hash() ^ 1234321);
		assert!(File::new(&j("rel")).get_absolute_path().starts_with(&j("/")));
	}

	#[test]
	fn file_ops() {
		let d = scratch();
		let base = File::from_path(&d);
		let sub = File::new_file_string(&base, &j("x/y/z"));
		assert!(!sub.exists());
		assert!(sub.mkdirs());
		assert!(!sub.mkdirs()); // already exists
		assert!(sub.is_directory());
		assert!(!File::new_file_string(&base, &j("x")).delete()); // not empty
		assert!(sub.delete());
		let bad = File::new(&j("a\u{0}b"));
		assert!(!bad.exists() && !bad.mkdirs() && !bad.delete());
		assert!(bad.get_canonical_file().unwrap_err().is_instance_of(&IO_EXCEPTION));
		let e = java_try(|| Ok(bad.to_path())).unwrap_err();
		assert!(e.is_instance_of(&INVALID_PATH_EXCEPTION));
		assert_eq!(e.get_message().unwrap().to_string_lossy(), "Nul character not allowed: a\u{0}b");
		// canonical of a non-existing tail
		let c = File::new_file_string(&base, &j("x/./nope/../q")).get_canonical_path().unwrap();
		assert!(c.ends_with(&j("/x/q")), "{}", c);
		let tmp = File::new_file_string(&base, &j("del"));
		std::fs::write(tmp.to_path(), b"1").unwrap();
		tmp.delete_on_exit();
		delete_on_exit_hook::run_now();
		assert!(!tmp.exists());
		assert!(files::delete_if_exists(&d.join("x/y")).unwrap());
		assert!(files::delete_if_exists(&d.join("x")).unwrap());
		files::delete(&d).unwrap();
	}

	#[test]
	fn path_semantics() {
		let p = path_of(&j("a//b/./c/"));
		assert_eq!(p.to_jstring(), "a/b/./c");
		assert_eq!(p.get_file_name().unwrap().to_jstring(), "c");
		assert_eq!(path_of(&j("/x/a/.")).get_parent().unwrap().to_jstring(), "/x/a");
		assert!(path_of(&j("/")).get_file_name().is_none());
		assert!(path_of(&j("a")).get_parent().is_none());
		assert_eq!(path_of(&j("/a")).get_parent().unwrap().to_jstring(), "/");
		assert_eq!(path_of(&j("a/..")).get_file_name().unwrap().to_jstring(), "..");
		assert_eq!(path_of(&j("")).get_file_name().unwrap().to_jstring(), "");
		assert_eq!(path_of(&j("a/b/../../..")).normalize().to_jstring(), "..");
		assert_eq!(path_of(&j("/../a/./b/..")).normalize().to_jstring(), "/a");
		assert_eq!(path_of(&j(".")).normalize().to_jstring(), "");
		assert_eq!(path_of(&j("a")).resolve(&j("/b")).to_jstring(), "/b");
		assert_eq!(path_of(&j("a")).resolve(&j("")).to_jstring(), "a");
		assert_eq!(path_of(&j("")).resolve(&j("b")).to_jstring(), "b");
		assert_eq!(path_of(&j("/")).resolve(&j("b")).to_jstring(), "/b");
		assert!(path_of(&j("/a/b")).java_starts_with(&path_of(&j("/a"))));
		assert!(!path_of(&j("/ab")).java_starts_with(&path_of(&j("/a"))));
		assert!(!path_of(&j("a/b")).java_starts_with(&path_of(&j("/a"))));
		assert!(path_of(&j("rel")).to_absolute_path().is_absolute());
		let lone = JStr::from_utf16(&[b'a' as u16, 0xD800]);
		let e = java_try(|| Ok(path_of(&lone))).unwrap_err();
		assert!(e.is_instance_of(&INVALID_PATH_EXCEPTION));
		let e = java_try(|| Ok(path_of(&j("a")).resolve(&j("\u{0}")))).unwrap_err();
		assert!(e.is_instance_of(&crate::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION));
		assert_eq!(path_of(&j("a")).compare_to(&path_of(&j("a/b"))), std::cmp::Ordering::Less);
	}

	#[test]
	fn files_ops() {
		let d = scratch();
		let f = d.resolve(&j("t.txt"));
		assert!(!files::exists(&f));
		files::write_string(&f, &j("héllo")).unwrap();
		assert_eq!(files::read_string(&f).unwrap(), "héllo");
		assert!(files::is_regular_file(&f) && !files::is_directory(&f));
		let e = files::create_file(&f).unwrap_err();
		assert!(e.is_instance_of(&FILE_ALREADY_EXISTS_EXCEPTION));
		assert_eq!(e.get_message().unwrap().to_string_lossy(), f.to_string_lossy());
		files::write(&f, &[0xC3u8 as i8, 0x28]).unwrap();
		let e = files::read_string(&f).unwrap_err();
		assert!(e.is_instance_of(&files::MALFORMED_INPUT_EXCEPTION) && e.is_instance_of(&IO_EXCEPTION));
		assert_eq!(files::read_all_bytes(&f).unwrap(), vec![0xC3u8 as i8, 0x28]);
		let lone = JStr::from_utf16(&[0xDC00]);
		assert!(files::write_string(&f, &lone).unwrap_err().is_instance_of(&files::UNMAPPABLE_CHARACTER_EXCEPTION));
		let e = files::read_all_bytes(&d).unwrap_err();
		assert!(e.is_instance_of(&IO_EXCEPTION));

		// copy from a "stream"
		let data: Vec<i8> = (0..20000).map(|i| i as i8).collect();
		let mut pos = 0usize;
		let mut read = |b: &mut [i8]| -> JResult<i32> {
			if pos >= data.len() {
				return Ok(-1);
			}
			let n = b.len().min(data.len() - pos);
			b[..n].copy_from_slice(&data[pos..pos + n]);
			pos += n;
			Ok(n as i32)
		};
		let g = d.resolve(&j("g.bin"));
		assert_eq!(files::copy(&mut read, &f, true).unwrap(), 20000);
		assert_eq!(files::read_all_bytes(&f).unwrap(), data);
		assert!(files::copy(&mut |_b: &mut [i8]| Ok(-1), &f, false).unwrap_err().is_instance_of(&FILE_ALREADY_EXISTS_EXCEPTION));

		// move
		let e = files::move_(&g, &f, true).unwrap_err();
		assert!(e.is_instance_of(&NO_SUCH_FILE_EXCEPTION));
		files::write(&g, &[1]).unwrap();
		assert!(files::move_(&g, &f, false).unwrap_err().is_instance_of(&FILE_ALREADY_EXISTS_EXCEPTION));
		files::move_(&g, &f, true).unwrap();
		assert!(!files::exists(&g));
		assert_eq!(files::read_all_bytes(&f).unwrap(), vec![1]);

		// delete
		assert!(files::delete(&g).unwrap_err().is_instance_of(&NO_SUCH_FILE_EXCEPTION));
		assert!(!files::delete_if_exists(&g).unwrap());
		assert!(files::delete(&d).unwrap_err().is_instance_of(&DIRECTORY_NOT_EMPTY_EXCEPTION));

		// list / walk / walkFileTree
		let sub = files::create_temp_directory_in(&d, &j("sub")).unwrap();
		let tf = files::create_temp_file_in(&sub, &j("p"), &j(".s")).unwrap();
		assert!(tf.to_jstring().ends_with(&j(".s")));
		let mut listed: Vec<PathBuf> = files::list(&d).unwrap().map(|r| r.unwrap()).collect();
		listed.sort();
		assert_eq!(listed.len(), 2);
		assert!(files::list(&f).err().unwrap().is_instance_of(&NOT_DIRECTORY_EXCEPTION));
		assert!(files::list(&g).err().unwrap().is_instance_of(&NO_SUCH_FILE_EXCEPTION));
		let walked: Vec<PathBuf> = files::walk_follow_links(&d).unwrap().map(|r| r.unwrap()).collect();
		assert_eq!(walked[0], d);
		assert_eq!(walked.len(), 4);
		assert!(files::walk_follow_links(&g).err().unwrap().is_instance_of(&NO_SUCH_FILE_EXCEPTION));
		std::os::unix::fs::symlink(&d, sub.join("loop")).unwrap();
		let r: Vec<JResult<PathBuf>> = files::walk_follow_links(&d).unwrap().collect();
		let err = r.into_iter().find_map(|x| x.err()).unwrap();
		assert!(err.is_instance_of(&UNCHECKED_IO_EXCEPTION));
		assert!(err.cause.as_ref().unwrap().is_instance_of(&FILE_SYSTEM_LOOP_EXCEPTION));

		struct Collect(Vec<PathBuf>, Vec<PathBuf>);
		impl FileVisitor for Collect {
			fn visit_file(&mut self, file: &Path) -> JResult<FileVisitResult> {
				self.0.push(file.to_path_buf());
				Ok(FileVisitResult::CONTINUE)
			}
			fn post_visit_directory(&mut self, dir: &Path, _e: Option<JavaThrowable>) -> JResult<FileVisitResult> {
				self.1.push(dir.to_path_buf());
				Ok(FileVisitResult::CONTINUE)
			}
		}
		let mut v = Collect(Vec::new(), Vec::new());
		files::walk_file_tree(&d, &mut v).unwrap();
		assert_eq!(v.0.len(), 3); // t.txt, temp file, symlink (not followed)
		assert_eq!(v.1.last().unwrap(), &d);
		for p in &v.0 {
			files::delete(p).unwrap();
		}
		for p in &v.1 {
			files::delete(p).unwrap();
		}
		assert!(!files::exists(&d));
		let e = java_try(|| files::create_temp_directory(&j("a/b"))).unwrap_err();
		assert!(e.is_instance_of(&crate::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION));
	}

	#[test]
	fn path_relativize() {
		let rel = |a: &str, b: &str| path_of(&j(a)).relativize(&path_of(&j(b))).to_jstring().to_string();
		assert_eq!(rel("/a/b", "/a/b/c/d"), "c/d");
		assert_eq!(rel("/a/b/c", "/a/x"), "../../x");
		assert_eq!(rel("a/b", "a/b"), "");
		assert_eq!(rel("", "x/y"), "x/y");
		assert_eq!(rel("a", ""), "..");
		assert_eq!(rel("a/b", "c"), "../../c");
		assert_eq!(rel("/a/./b", "/a/c/../d"), "../d");
		assert_eq!(rel("a/..", "b"), "b");
		assert_eq!(rel("/a/b", "/a"), "..");
		assert_eq!(rel("/", "/x/y"), "x/y");
		let e = java_try(|| Ok(rel("a/../..", "b"))).unwrap_err();
		assert!(e.is_instance_of(&crate::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION));
		assert_eq!(e.get_message().unwrap().to_string(), "Unable to compute relative  path from a/../.. to b");
		let e = java_try(|| Ok(rel("/a", "b"))).unwrap_err();
		assert_eq!(e.get_message().unwrap().to_string(), "'other' is different type of Path");
	}

	#[test]
	fn path_to_real_path_nofollow() {
		// resolved first: the temp dir itself may sit behind a link (macOS /var -> /private/var)
		let d = scratch().to_real_path(true).unwrap();
		let real = d.to_real_path(false).unwrap();
		files::create_directory(&d.resolve(&j("x"))).unwrap();
		files::create_directory(&d.resolve(&j("x/y"))).unwrap();
		std::os::unix::fs::symlink(d.resolve(&j("x/y")), d.resolve(&j("link"))).unwrap();
		// "." dropped, ".." pops a non-link name
		let p = d.resolve(&j("x/./y/../y"));
		assert_eq!(p.to_real_path(false).unwrap(), real.resolve(&j("x/y")));
		// links are not resolved, and ".." after a link is kept
		assert_eq!(d.resolve(&j("link")).to_real_path(false).unwrap(), real.resolve(&j("link")));
		assert_eq!(d.resolve(&j("link/..")).to_real_path(false).unwrap(), real.resolve(&j("link/..")));
		// follow_links resolves the link
		assert_eq!(d.resolve(&j("link")).to_real_path(true).unwrap(), real.resolve(&j("x/y")));
		// missing file: NoSuchFileException naming the result path
		let e = d.resolve(&j("x/./missing")).to_real_path(false).unwrap_err();
		assert!(e.is_instance_of(&NO_SUCH_FILE_EXCEPTION));
		assert_eq!(e.get_message().unwrap().to_string(), real.resolve(&j("x/missing")).to_jstring().to_string());
		std::fs::remove_dir_all(&d).unwrap();
	}

	#[test]
	fn md5() {
		let hex = |v: Vec<i8>| v.iter().map(|b| format!("{:02x}", *b as u8)).collect::<String>();
		let mut md = MessageDigest::get_instance(&j("md5")).unwrap();
		assert_eq!(hex(md.digest()), "d41d8cd98f00b204e9800998ecf8427e");
		md.update(&b"The quick brown fox jumps over the lazy dog".map(|b| b as i8));
		assert_eq!(hex(md.digest()), "9e107d9d372bb6826bd81d3542a419d6");
		let big: Vec<i8> = vec![b'a' as i8; 1000];
		md.update(&big[..63]);
		md.update(&big[63..]);
		let one = hex(md.digest());
		assert_eq!(one, hex(md.digest_byte_arr(&big)));
		assert_eq!(one, "cabe45dcc9ae5b66ba86600cca6b8ba8");
		assert!(MessageDigest::get_instance(&j("SHA-1"))
			.err()
			.unwrap()
			.is_instance_of(&super::security::NO_SUCH_ALGORITHM_EXCEPTION));
	}
}
