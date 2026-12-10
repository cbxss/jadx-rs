//! Java exceptions.
//!
//! - A Java method that declares `throws X` (checked) returns `JResult<T>`; `throw` → `return Err(..)`.
//! - Unchecked exceptions (RuntimeException and subclasses, Errors, and Rust panics standing in for
//!   NPE / IndexOutOfBounds / ClassCast) unwind: `throw(JavaThrowable::new(&CLASS, msg))`.
//! - A Java `try/catch` becomes `java_try(|| ...)`, which also catches unwinding throws, then a
//!   `match` on `e.is_instance_of(&CLASS)` in the Java catch order. Unmatched → `e.rethrow()`.
//! - Ported jadx exception classes (JadxRuntimeException, DecodeException, ...) are
//!   `pub static X: ThrowableClass` in their own ported file, with `parent` set to the Java superclass.

use std::fmt;
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};

use super::jstr::JStr;

/// A Java exception class: fully-qualified name and superclass.
#[derive(Debug)]
pub struct ThrowableClass {
	pub name: &'static str,
	pub parent: Option<&'static ThrowableClass>,
}

impl ThrowableClass {
	/// `getClass().getSimpleName()`.
	pub fn simple_name(&self) -> &'static str {
		self.name.rsplit(['.', '$']).next().unwrap_or(self.name)
	}

	pub fn is_subclass_of(&'static self, other: &ThrowableClass) -> bool {
		let mut c: Option<&'static ThrowableClass> = Some(self);
		while let Some(k) = c {
			if std::ptr::eq(k, other) {
				return true;
			}
			c = k.parent;
		}
		false
	}

	/// Checked = not a subclass of RuntimeException or Error.
	pub fn is_checked(&'static self) -> bool {
		!self.is_subclass_of(&RUNTIME_EXCEPTION) && !self.is_subclass_of(&ERROR)
	}
}

macro_rules! jclass {
	($id:ident, $name:literal, $parent:expr) => {
		pub static $id: ThrowableClass = ThrowableClass { name: $name, parent: $parent };
	};
}

jclass!(THROWABLE, "java.lang.Throwable", None);
jclass!(EXCEPTION, "java.lang.Exception", Some(&THROWABLE));
jclass!(ERROR, "java.lang.Error", Some(&THROWABLE));
jclass!(RUNTIME_EXCEPTION, "java.lang.RuntimeException", Some(&EXCEPTION));
jclass!(NULL_POINTER_EXCEPTION, "java.lang.NullPointerException", Some(&RUNTIME_EXCEPTION));
jclass!(CLASS_CAST_EXCEPTION, "java.lang.ClassCastException", Some(&RUNTIME_EXCEPTION));
jclass!(ARITHMETIC_EXCEPTION, "java.lang.ArithmeticException", Some(&RUNTIME_EXCEPTION));
jclass!(ILLEGAL_STATE_EXCEPTION, "java.lang.IllegalStateException", Some(&RUNTIME_EXCEPTION));
jclass!(ILLEGAL_ARGUMENT_EXCEPTION, "java.lang.IllegalArgumentException", Some(&RUNTIME_EXCEPTION));
jclass!(NUMBER_FORMAT_EXCEPTION, "java.lang.NumberFormatException", Some(&ILLEGAL_ARGUMENT_EXCEPTION));
jclass!(UNSUPPORTED_OPERATION_EXCEPTION, "java.lang.UnsupportedOperationException", Some(&RUNTIME_EXCEPTION));
jclass!(INDEX_OUT_OF_BOUNDS_EXCEPTION, "java.lang.IndexOutOfBoundsException", Some(&RUNTIME_EXCEPTION));
jclass!(ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION, "java.lang.ArrayIndexOutOfBoundsException", Some(&INDEX_OUT_OF_BOUNDS_EXCEPTION));
jclass!(STRING_INDEX_OUT_OF_BOUNDS_EXCEPTION, "java.lang.StringIndexOutOfBoundsException", Some(&INDEX_OUT_OF_BOUNDS_EXCEPTION));
jclass!(CONCURRENT_MODIFICATION_EXCEPTION, "java.util.ConcurrentModificationException", Some(&RUNTIME_EXCEPTION));
jclass!(NO_SUCH_ELEMENT_EXCEPTION, "java.util.NoSuchElementException", Some(&RUNTIME_EXCEPTION));
jclass!(IO_EXCEPTION, "java.io.IOException", Some(&EXCEPTION));
jclass!(INTERRUPTED_EXCEPTION, "java.lang.InterruptedException", Some(&EXCEPTION));
jclass!(STACK_OVERFLOW_ERROR, "java.lang.StackOverflowError", Some(&ERROR));
jclass!(OUT_OF_MEMORY_ERROR, "java.lang.OutOfMemoryError", Some(&ERROR));
jclass!(BOOTSTRAP_METHOD_ERROR, "java.lang.BootstrapMethodError", Some(&ERROR));
jclass!(NEGATIVE_ARRAY_SIZE_EXCEPTION, "java.lang.NegativeArraySizeException", Some(&RUNTIME_EXCEPTION));
jclass!(EMPTY_STACK_EXCEPTION, "java.util.EmptyStackException", Some(&RUNTIME_EXCEPTION));
jclass!(UNCHECKED_IO_EXCEPTION, "java.io.UncheckedIOException", Some(&RUNTIME_EXCEPTION));
jclass!(EOF_EXCEPTION, "java.io.EOFException", Some(&IO_EXCEPTION));
jclass!(FILE_NOT_FOUND_EXCEPTION, "java.io.FileNotFoundException", Some(&IO_EXCEPTION));
jclass!(FILE_SYSTEM_EXCEPTION, "java.nio.file.FileSystemException", Some(&IO_EXCEPTION));
jclass!(NO_SUCH_FILE_EXCEPTION, "java.nio.file.NoSuchFileException", Some(&FILE_SYSTEM_EXCEPTION));
jclass!(ACCESS_DENIED_EXCEPTION, "java.nio.file.AccessDeniedException", Some(&FILE_SYSTEM_EXCEPTION));
jclass!(FILE_ALREADY_EXISTS_EXCEPTION, "java.nio.file.FileAlreadyExistsException", Some(&FILE_SYSTEM_EXCEPTION));
jclass!(DIRECTORY_NOT_EMPTY_EXCEPTION, "java.nio.file.DirectoryNotEmptyException", Some(&FILE_SYSTEM_EXCEPTION));
jclass!(NOT_DIRECTORY_EXCEPTION, "java.nio.file.NotDirectoryException", Some(&FILE_SYSTEM_EXCEPTION));
jclass!(INVALID_PATH_EXCEPTION, "java.nio.file.InvalidPathException", Some(&ILLEGAL_ARGUMENT_EXCEPTION));
jclass!(CHARACTER_CODING_EXCEPTION, "java.nio.charset.CharacterCodingException", Some(&IO_EXCEPTION));
jclass!(MALFORMED_INPUT_EXCEPTION, "java.nio.charset.MalformedInputException", Some(&CHARACTER_CODING_EXCEPTION));
jclass!(UNMAPPABLE_CHARACTER_EXCEPTION, "java.nio.charset.UnmappableCharacterException", Some(&CHARACTER_CODING_EXCEPTION));

/// A thrown Java exception object.
#[derive(Debug, Clone)]
pub struct JavaThrowable {
	pub class: &'static ThrowableClass,
	pub message: Option<JStr>,
	pub cause: Option<Box<JavaThrowable>>,
}

pub type JResult<T> = Result<T, JavaThrowable>;

impl JavaThrowable {
	pub fn new(class: &'static ThrowableClass, message: impl Into<JStr>) -> JavaThrowable {
		JavaThrowable { class, message: Some(message.into()), cause: None }
	}

	pub fn without_message(class: &'static ThrowableClass) -> JavaThrowable {
		JavaThrowable { class, message: None, cause: None }
	}

	pub fn with_cause(mut self, cause: JavaThrowable) -> JavaThrowable {
		self.cause = Some(Box::new(cause));
		self
	}

	pub fn is_instance_of(&self, class: &ThrowableClass) -> bool {
		self.class.is_subclass_of(class)
	}

	/// `getMessage()`.
	pub fn get_message(&self) -> Option<&JStr> {
		self.message.as_ref()
	}

	/// Re-throw from a catch arm: checked → `Err`, unchecked → unwind (as Java would propagate it).
	pub fn rethrow<T>(self) -> JResult<T> {
		if self.class.is_checked() { Err(self) } else { throw(self) }
	}
}

/// `Throwable.toString()`: `<fqcn>` or `<fqcn>: <message>`.
impl fmt::Display for JavaThrowable {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match &self.message {
			Some(m) => write!(f, "{}: {}", self.class.name, m),
			None => f.write_str(self.class.name),
		}
	}
}

/// Throw an unchecked Java exception (unwinds). `track_caller`: a panic report names the throw site.
#[track_caller]
pub fn throw(t: JavaThrowable) -> ! {
	if !PANIC_HOOK_INSTALLED.load(Ordering::Relaxed) {
		install_describing_hook();
	}
	panic::panic_any(t)
}

/// Set by `install_panic_hook` (the CLI calls it first thing, so it never sees the hook below).
static PANIC_HOOK_INSTALLED: AtomicBool = AtomicBool::new(false);

/// For programs that never call `install_panic_hook` (test binaries, library users): the default
/// hook prints a `JavaThrowable` payload only as `Box<dyn Any>`. This hook prints the exception
/// (class, message, causes) instead and leaves every other panic to the previous hook.
///
/// It prints with `eprintln!` on purpose: the hook runs on every throw, caught or not, and the
/// test harness captures `eprintln!` output but not a direct write to stderr. The cost is that a
/// throw aborts the process when stderr is closed (a panic inside a panic hook).
#[cold]
fn install_describing_hook() {
	static ONCE: std::sync::Once = std::sync::Once::new();
	ONCE.call_once(|| {
		if PANIC_HOOK_INSTALLED.load(Ordering::Relaxed) {
			return;
		}
		let previous = panic::take_hook();
		panic::set_hook(Box::new(move |info| match info.payload().downcast_ref::<JavaThrowable>() {
			Some(t) => {
				let thread = std::thread::current();
				let name = thread.name().unwrap_or("<unnamed>");
				let mut s = format!("\nthread '{name}' panicked at ");
				match info.location() {
					Some(l) => s.push_str(&format!("{}:{}:{}", l.file(), l.line(), l.column())),
					None => s.push_str("<unknown>"),
				}
				s.push_str(&format!(":\nJava exception thrown: {t}"));
				let mut cause = t.cause.as_deref();
				while let Some(c) = cause {
					s.push_str(&format!("\nCaused by: {c}"));
					cause = c.cause.as_deref();
				}
				eprintln!("{s}");
			}
			None => previous(info),
		}));
	});
}

/// `throw new <CLASS>(msg)` for unchecked classes.
#[macro_export]
macro_rules! jthrow {
	($class:expr, $($fmt:tt)+) => {
		$crate::java::exceptions::throw($crate::java::JavaThrowable::new(&$class, format!($($fmt)+)))
	};
}

/// Run a Java `try` body. Returns `Err` for checked throws (`Err`) and for unwinding throws,
/// converting non-Java Rust panics to the Java exception they stand for.
///
/// Guard conflicts (`re-entrant Shared access …`, std `already borrowed` / `already mutably
/// borrowed`), reads of swept arena objects (`swept object: …`, PORTING.md 25 L1), of dropped
/// method bodies (`dropped body: …`, PORTING.md 27), of unpinned replaced bodies (`stale body
/// reference: …`) and of dropped arena generations (`GenArena: stale ID …`, PORTING.md 28 i) are port
/// bugs, never Java exceptions (PORTING.md 18g): they are re-raised with `resume_unwind` so no
/// Java catch block (including `catch (Throwable)`) can swallow them.
pub fn java_try<T>(body: impl FnOnce() -> JResult<T>) -> JResult<T> {
	let _depth = JavaTryDepth::enter();
	match panic::catch_unwind(AssertUnwindSafe(body)) {
		Ok(r) => r,
		Err(payload) => {
			if is_guard_conflict_panic(&*payload) {
				panic::resume_unwind(payload);
			}
			Err(from_panic(payload))
		}
	}
}

thread_local! {
	/// Not Java: how many `java_try` frames are active on this thread. The panic hook runs before
	/// unwinding, so a zero depth means the panic is not caught at all and must always be
	/// reported. (A non-zero depth says little: the top-level `java_try` in `jadx_cli::main`
	/// keeps it non-zero for nearly all main-thread work, so it is not the silencing criterion.)
	static JAVA_TRY_DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct JavaTryDepth;

impl JavaTryDepth {
	fn enter() -> JavaTryDepth {
		JAVA_TRY_DEPTH.with(|d| d.set(d.get() + 1));
		JavaTryDepth
	}
}

impl Drop for JavaTryDepth {
	fn drop(&mut self) {
		JAVA_TRY_DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
	}
}

/// Not Java: whether a panic hook invocation is for one of the port's explicit, intentional
/// Java runtime exception stand-ins (`expect("NPE: ...")`, `expect("NullPointerException: ...")`,
/// `panic!("<NamedJdkException>: ...")`) inside a `java_try`. Java prints nothing when such an
/// exception is thrown and caught, so neither does the port.
///
/// Ambiguous std panics (`Option::unwrap()` on `None`, slice/Vec index out of bounds, divide by
/// zero) are still mapped to Java exceptions by `from_panic`, but keep the default report: they
/// are usually port bugs, and the Rust file:line the default hook prints is the only clue
/// (`JavaThrowable` records no location). Guard conflicts and panics outside any `java_try`
/// also keep the default report.
fn is_caught_java_exception_panic(payload: &(dyn std::any::Any + Send)) -> bool {
	if JAVA_TRY_DEPTH.with(|d| d.get()) == 0 || is_guard_conflict_panic(payload) {
		return false;
	}
	let msg: &str = match payload.downcast_ref::<String>() {
		Some(s) => s.as_str(),
		None => match payload.downcast_ref::<&str>() {
			Some(s) => s,
			None => return false,
		},
	};
	is_explicit_java_exception_msg(msg)
}

/// Not Java: whether a panic message is an explicit Java exception stand-in written by the port
/// (`NPE...` or `<NamedJdkException>` / `<NamedJdkException>: ...`).
fn is_explicit_java_exception_msg(msg: &str) -> bool {
	msg.starts_with("NPE")
		|| NAMED_PANIC_CLASSES
			.iter()
			.any(|(name, _)| msg == *name || msg.strip_prefix(name).is_some_and(|r| r.starts_with(": ")))
}

/// Not Java: whether a panic payload is a port bug no Java catch may swallow: a borrow-guard
/// conflict (PORTING.md 18g), a read of a swept arena object (PORTING.md 25 L1), of a dropped
/// method body (PORTING.md 27), of an unpinned replaced body or of a dropped arena generation
/// (PORTING.md 28 i).
fn is_guard_conflict_panic(payload: &(dyn std::any::Any + Send)) -> bool {
	let msg: &str = match payload.downcast_ref::<String>() {
		Some(s) => s.as_str(),
		None => match payload.downcast_ref::<&str>() {
			Some(s) => s,
			None => return false,
		},
	};
	msg.starts_with("re-entrant Shared access")
		|| msg.contains("already borrowed")
		|| msg.contains("already mutably borrowed")
		// PORTING.md 25 L1: a read of an arena object a sweep freed (`ir/arena.rs` `swept_object`)
		// is a tracing hole in the port, never a Java exception: fail the run, not the class.
		|| msg.starts_with("swept object: ")
		// PORTING.md 27: a read of a body the K2 body drop freed (`ir/body_drop.rs`) is a hole in
		// the keep rules, never a Java exception: fail the run, not the class.
		|| msg.starts_with("dropped body: ")
		// PORTING.md 28 i: a `BodyRef` into a body that was replaced and not pinned (`ir/context.rs`
		// `body_at` / `with_body_at`), and an ID from a dropped `GenArena` generation (`ir/arena.rs`),
		// are invariant breaks of the port with no Java counterpart (a Java reference never goes
		// stale): fail the run, not the class.
		|| msg.starts_with("stale body reference: ")
		|| msg.starts_with("GenArena: stale ID ")
		// PORTING.md §35 R2: a read of type bounds freed when their class was parked
		// (`TypeBounds::release`): fail the run, not the class.
		|| msg.starts_with("released bounds: ")
		// PORTING.md §35 R3: the same for the dominance table of a parked body (`BlockDoms`).
		|| msg.starts_with("released dominance: ")
}

fn from_panic(payload: Box<dyn std::any::Any + Send>) -> JavaThrowable {
	let payload = match payload.downcast::<JavaThrowable>() {
		Ok(t) => return *t,
		Err(p) => p,
	};
	let msg = payload
		.downcast_ref::<String>()
		.cloned()
		.or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
		.unwrap_or_default();
	java_exception_for_panic_msg(&msg).unwrap_or_else(|| JavaThrowable::new(&RUNTIME_EXCEPTION, msg))
}

/// The Java runtime exception a Rust panic message stands for, if any.
fn java_exception_for_panic_msg(msg: &str) -> Option<JavaThrowable> {
	// Rust panics standing in for Java runtime exceptions (messages are approximations:
	// DIVERGENCES.md).
	if let Some(rest) = msg.strip_prefix("index out of bounds: the len is ") {
		// "index out of bounds: the len is L but the index is I"
		let mut parts = rest.split(" but the index is ");
		let (len, idx) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
		return Some(JavaThrowable::new(
			&INDEX_OUT_OF_BOUNDS_EXCEPTION,
			format!("Index {} out of bounds for length {}", java_index(idx), len),
		));
	}
	if msg.contains("called `Option::unwrap()` on a `None` value") || msg.starts_with("NPE") {
		return Some(JavaThrowable::without_message(&NULL_POINTER_EXCEPTION));
	}
	// Panics whose message starts with a JDK exception simple name (e.g. the port's
	// `expect("NullPointerException: ...")` sites) stand for that exception class.
	for (name, class) in NAMED_PANIC_CLASSES {
		if msg == *name {
			return Some(JavaThrowable::without_message(class));
		}
		if let Some(rest) = msg.strip_prefix(name).and_then(|r| r.strip_prefix(": ")) {
			return Some(JavaThrowable::new(class, rest.to_string()));
		}
	}
	// Rust collection index / range panics standing in for IndexOutOfBoundsException.
	if let Some(t) = index_panic(msg) {
		return Some(t);
	}
	if msg.contains("attempt to divide by zero") || msg.contains("remainder with a divisor of zero") {
		return Some(JavaThrowable::new(&ARITHMETIC_EXCEPTION, "/ by zero"));
	}
	None
}

/// JDK exception simple names recognized at the start of a Rust panic message.
static NAMED_PANIC_CLASSES: &[(&str, &ThrowableClass)] = &[
	("NullPointerException", &NULL_POINTER_EXCEPTION),
	("NoSuchElementException", &NO_SUCH_ELEMENT_EXCEPTION),
	("IndexOutOfBoundsException", &INDEX_OUT_OF_BOUNDS_EXCEPTION),
	("ArrayIndexOutOfBoundsException", &ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION),
	("StringIndexOutOfBoundsException", &STRING_INDEX_OUT_OF_BOUNDS_EXCEPTION),
	("EmptyStackException", &EMPTY_STACK_EXCEPTION),
	("NegativeArraySizeException", &NEGATIVE_ARRAY_SIZE_EXCEPTION),
	("IllegalArgumentException", &ILLEGAL_ARGUMENT_EXCEPTION),
	("NumberFormatException", &NUMBER_FORMAT_EXCEPTION),
	("IllegalStateException", &ILLEGAL_STATE_EXCEPTION),
	("ConcurrentModificationException", &CONCURRENT_MODIFICATION_EXCEPTION),
	("UnsupportedOperationException", &UNSUPPORTED_OPERATION_EXCEPTION),
	("ClassCastException", &CLASS_CAST_EXCEPTION),
	("ArithmeticException", &ARITHMETIC_EXCEPTION),
];

/// The Java index a Rust index in a panic message stands for. The port indexes with `i as usize`
/// of a Java `int`, so a negative Java index arrives wrapped (`-1` as 18446744073709551615): a
/// value above `i64::MAX` cannot be a real Rust length or index and is printed as the signed
/// value Java prints (`Index -1 out of bounds for length 3`).
fn java_index(idx: &str) -> String {
	match idx.parse::<u64>() {
		Ok(v) if v > i64::MAX as u64 => (v as i64).to_string(),
		_ => idx.to_string(),
	}
}

/// Map std collection index/range panics (`Vec::remove`, `Vec::insert`, `Vec::swap_remove`,
/// slice ranges) to `IndexOutOfBoundsException`.
fn index_panic(msg: &str) -> Option<JavaThrowable> {
	fn leading_num(s: &str) -> Option<&str> {
		let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
		if end == 0 { None } else { Some(&s[..end]) }
	}
	fn oob(idx: Option<&str>, len: Option<&str>, raw: &str) -> JavaThrowable {
		match (idx, len) {
			(Some(i), Some(l)) => JavaThrowable::new(
				&INDEX_OUT_OF_BOUNDS_EXCEPTION,
				format!("Index {} out of bounds for length {}", java_index(i), l),
			),
			_ => JavaThrowable::new(&INDEX_OUT_OF_BOUNDS_EXCEPTION, raw.to_string()),
		}
	}
	// "insertion index (is I) should be <= len (is L)": `Vec::insert` stands for `List.add(int, E)`,
	// whose range check (`ArrayList.rangeCheckForAdd`, `LinkedList.checkPositionIndex`) prints
	// `Index: I, Size: L` (JDK 25).
	if let Some(rest) = msg.strip_prefix("insertion index (is ") {
		let idx = leading_num(rest);
		let len = rest.split("len (is ").nth(1).and_then(leading_num);
		return Some(match (idx, len) {
			(Some(i), Some(l)) => {
				JavaThrowable::new(&INDEX_OUT_OF_BOUNDS_EXCEPTION, format!("Index: {}, Size: {}", java_index(i), l))
			}
			_ => JavaThrowable::new(&INDEX_OUT_OF_BOUNDS_EXCEPTION, msg.to_string()),
		});
	}
	// "removal index (is I) should be < len (is L)" and similar
	for prefix in ["removal index (is ", "swap_remove index (is "] {
		if let Some(rest) = msg.strip_prefix(prefix) {
			let idx = leading_num(rest);
			let len = rest.split("len (is ").nth(1).and_then(leading_num);
			return Some(oob(idx, len, msg));
		}
	}
	// "range end index I out of range for slice of length L"
	for prefix in ["range end index ", "range start index "] {
		if let Some(rest) = msg.strip_prefix(prefix) {
			let idx = leading_num(rest);
			let len = rest.split("of length ").nth(1).and_then(leading_num);
			return Some(oob(idx, len, msg));
		}
	}
	if msg.starts_with("slice index starts at ") {
		return Some(JavaThrowable::new(&INDEX_OUT_OF_BOUNDS_EXCEPTION, msg.to_string()));
	}
	None
}

/// Install once at startup: silences the default panic print for Java throws and for the port's
/// explicit Java exception stand-in panics inside `java_try` (see `is_caught_java_exception_panic`).
pub fn install_panic_hook() {
	PANIC_HOOK_INSTALLED.store(true, Ordering::Relaxed);
	let default = panic::take_hook();
	panic::set_hook(Box::new(move |info| {
		let payload = info.payload();
		if payload.downcast_ref::<JavaThrowable>().is_none() && !is_caught_java_exception_panic(payload) {
			default(info);
		}
	}));
}

#[cfg(test)]
mod tests {
	use super::*;

	static TEST_RUNTIME: ThrowableClass = ThrowableClass { name: "jadx.core.utils.exceptions.JadxRuntimeException", parent: Some(&RUNTIME_EXCEPTION) };
	static TEST_CHECKED: ThrowableClass = ThrowableClass { name: "jadx.core.utils.exceptions.DecodeException", parent: Some(&EXCEPTION) };

	#[test]
	fn hook_silences_only_explicit_stand_ins() {
		assert!(is_explicit_java_exception_msg("NPE: x"));
		assert!(is_explicit_java_exception_msg("NullPointerException: x"));
		assert!(is_explicit_java_exception_msg("EmptyStackException"));
		assert!(!is_explicit_java_exception_msg("NullPointerExceptionX: x"));
		assert!(!is_explicit_java_exception_msg("called `Option::unwrap()` on a `None` value"));
		assert!(!is_explicit_java_exception_msg("index out of bounds: the len is 1 but the index is 3"));
		assert!(!is_explicit_java_exception_msg("attempt to divide by zero"));
	}

	#[test]
	fn catch_unchecked_and_panics() {
		install_panic_hook();
		let e = java_try::<()>(|| throw(JavaThrowable::new(&TEST_RUNTIME, "boom"))).unwrap_err();
		assert!(e.is_instance_of(&RUNTIME_EXCEPTION));
		assert_eq!(e.class.simple_name(), "JadxRuntimeException");
		assert_eq!(e.to_string(), "jadx.core.utils.exceptions.JadxRuntimeException: boom");

		let v: Vec<i32> = vec![1];
		let e = java_try(|| Ok(v[std::hint::black_box(3)])).unwrap_err();
		assert!(e.is_instance_of(&INDEX_OUT_OF_BOUNDS_EXCEPTION));
		assert_eq!(e.message.unwrap(), "Index 3 out of bounds for length 1");

		let n: Option<i32> = std::hint::black_box(None);
		let e = java_try(|| Ok(n.unwrap())).unwrap_err();
		assert_eq!(e.class.simple_name(), "NullPointerException");

		let n: Option<i32> = std::hint::black_box(None);
		let e = java_try(|| Ok(n.expect("NullPointerException: x"))).unwrap_err();
		assert_eq!(e.class.simple_name(), "NullPointerException");
		assert_eq!(e.message.unwrap(), "x");

		let e = java_try(|| Ok(std::hint::black_box(Vec::<i32>::new()).remove(0))).unwrap_err();
		assert_eq!(e.class.simple_name(), "IndexOutOfBoundsException");
		assert_eq!(e.message.unwrap(), "Index 0 out of bounds for length 0");

		// A negative Java int index cast with `as usize` prints as the signed value (JDK 25:
		// `Index -1 out of bounds for length 1`).
		let i: i32 = std::hint::black_box(-1);
		let e = java_try(|| Ok(v[i as usize])).unwrap_err();
		assert_eq!(e.message.unwrap(), "Index -1 out of bounds for length 1");

		// `Vec::insert` stands for `List.add(int, E)`: JDK 25 `Index: 3, Size: 0`.
		let e = java_try(|| Ok(std::hint::black_box(Vec::<i32>::new()).insert(3, 1))).unwrap_err();
		assert_eq!(e.class.simple_name(), "IndexOutOfBoundsException");
		assert_eq!(e.message.unwrap(), "Index: 3, Size: 0");
		let e = java_try(|| Ok(std::hint::black_box(vec![1]).insert(i as usize, 1))).unwrap_err();
		assert_eq!(e.message.unwrap(), "Index: -1, Size: 1");

		let e = java_try::<()>(|| panic!("EmptyStackException")).unwrap_err();
		assert_eq!(e.class.simple_name(), "EmptyStackException");
		assert!(e.message.is_none());

		let e = java_try::<()>(|| panic!("IndexOutOfBoundsExceptionX: y")).unwrap_err();
		assert_eq!(e.class.simple_name(), "RuntimeException");
	}

	#[test]
	fn jdk_exception_parents() {
		assert!(NO_SUCH_FILE_EXCEPTION.is_subclass_of(&FILE_SYSTEM_EXCEPTION));
		assert!(ACCESS_DENIED_EXCEPTION.is_subclass_of(&IO_EXCEPTION));
		assert!(MALFORMED_INPUT_EXCEPTION.is_subclass_of(&IO_EXCEPTION));
		assert!(EOF_EXCEPTION.is_checked());
		assert!(FILE_NOT_FOUND_EXCEPTION.is_checked());
		assert!(!NEGATIVE_ARRAY_SIZE_EXCEPTION.is_checked());
		assert!(!UNCHECKED_IO_EXCEPTION.is_checked());
		assert!(!UNCHECKED_IO_EXCEPTION.is_subclass_of(&IO_EXCEPTION));
		assert!(INVALID_PATH_EXCEPTION.is_subclass_of(&ILLEGAL_ARGUMENT_EXCEPTION));
		assert_eq!(NO_SUCH_FILE_EXCEPTION.simple_name(), "NoSuchFileException");
	}

	/// PORTING.md 28 i: port invariant breaks are re-raised by `java_try`, never caught as Java
	/// exceptions.
	#[test]
	fn port_bug_panics_are_not_java_exceptions() {
		for msg in [
			"swept object: x",
			"dropped body: x",
			"stale body reference: MethodId(1) Epoch(2) was not pinned",
			"GenArena: stale ID 3 from a dropped generation (base 4)",
		] {
			let payload: Box<dyn std::any::Any + Send> = Box::new(msg.to_string());
			assert!(is_guard_conflict_panic(&*payload), "{msg}");
			let r = panic::catch_unwind(|| java_try::<()>(|| panic!("{}", msg)));
			assert!(r.is_err(), "{msg} escaped java_try as a Java exception");
		}
		let payload: Box<dyn std::any::Any + Send> = Box::new("stale".to_string());
		assert!(!is_guard_conflict_panic(&*payload));
	}

	#[test]
	fn checked_is_err() {
		assert!(TEST_CHECKED.is_checked());
		assert!(!TEST_RUNTIME.is_checked());
		let r: JResult<()> = java_try(|| Err(JavaThrowable::new(&TEST_CHECKED, "bad")));
		assert!(r.unwrap_err().is_instance_of(&EXCEPTION));
	}
}
