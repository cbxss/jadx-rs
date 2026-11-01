//! Java exceptions.
//!
//! - A Java method that declares `throws X` (checked) returns `JResult<T>`; `throw` → `return Err(..)`.
//! - Unchecked exceptions (RuntimeException and subclasses, Errors, and Rust panics standing in for
//!   NPE / IndexOutOfBounds / ClassCast) unwind: `throw(JavaThrowable::new(&CLASS, msg))`.
//! - A Java `try/catch` becomes `java_try(|| ...)`, which also catches unwinding throws, then a
//!   `match` on `e.is_instance_of(&CLASS)` in the Java catch order. Unmatched → `e.rethrow()`.
//! - Ported jadx exception classes (JadxRuntimeException, DecodeException, ...) are
//!   `pub static X: ThrowableClass` in their own ported file, with `parent` set to the Java superclass.

use std::cell::RefCell;
use std::fmt;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Mutex};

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

/// `java.lang.StackTraceElement`: one frame of a Java stack trace.
#[derive(Debug, Clone, Copy)]
pub struct StackTraceElement {
	/// Module name for JDK frames (`java.base`), `None` for application classes.
	pub module: Option<&'static str>,
	pub declaring_class: &'static str,
	pub method_name: &'static str,
	pub file_name: &'static str,
	pub line_number: i32,
	/// Port-only, not part of the Java frame (ignored by `equals`): what the Java statement at
	/// this line can lead to — the simple names of the methods it calls (the next frame up), and
	/// [`THROW_SITE`] when an exception can be created or raised at this line itself. Used by
	/// [`is_complete_chain`] to tell a full Java call chain from one with unported gaps.
	pub calls: &'static [&'static str],
}

/// Marker in [`StackTraceElement::calls`]: the line itself creates / raises the exception
/// (`new XException(..)`, a JVM-raised NPE / IndexOutOfBounds, a JDK method's own throw).
pub const THROW_SITE: &str = "<throw>";

/// Java `StackTraceElement.equals`: the Java fields only.
impl PartialEq for StackTraceElement {
	fn eq(&self, o: &StackTraceElement) -> bool {
		self.module == o.module
			&& self.declaring_class == o.declaring_class
			&& self.method_name == o.method_name
			&& self.file_name == o.file_name
			&& self.line_number == o.line_number
	}
}

impl Eq for StackTraceElement {}

impl StackTraceElement {
	/// `getClassName()`.
	pub fn get_class_name(&self) -> &'static str {
		self.declaring_class
	}

	/// Port-only: the statement at this frame's line calls a method named `method_name`.
	pub fn calls_method(&self, method_name: &str) -> bool {
		self.calls.contains(&method_name)
	}

	/// Port-only: an exception can originate at this frame's line.
	pub fn is_throw_site(&self) -> bool {
		self.calls.contains(&THROW_SITE)
	}
}

/// Port-only (DIVERGENCES.md `Utils.getStackTrace`): `trace[0..=last]` is a complete Java call
/// chain — the top frame is a throw site and every frame is called by the frame below it. Shadow
/// frames exist only in the ported methods that push them (`jframe!`); a trace that passes through
/// a method without frames has a gap, and printing it would give a trace Java never prints.
pub fn is_complete_chain(trace: &[StackTraceElement], last: usize) -> bool {
	if trace.is_empty() || last >= trace.len() || !trace[0].is_throw_site() {
		return false;
	}
	(0..last).all(|k| trace[k + 1].calls_method(trace[k].method_name))
}

/// `StackTraceElement.toString()` (JDK 9+): `[module/]class.method(File.java:line)`; the
/// application class loader name is dropped, as the JDK does for built-in loaders.
impl fmt::Display for StackTraceElement {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		if let Some(m) = self.module {
			write!(f, "{}/", m)?;
		}
		write!(f, "{}.{}({}:{})", self.declaring_class, self.method_name, self.file_name, self.line_number)
	}
}

// Shadow Java call stack (DIVERGENCES.md `Utils.getStackTrace`): the JVM fills a Throwable's stack
// trace at construction (`fillInStackTrace`). Rust has no Java frames, so ported code pushes the
// Java frame (class, method, file, line of the call or throw) around the calls that lead to a
// throw (`jframe!`); `JavaThrowable::new` snapshots it. Bottom of the stack first.
thread_local! {
	static JAVA_STACK: RefCell<Vec<StackTraceElement>> = const { RefCell::new(Vec::new()) };
	/// Shadow stack at the last non-Java panic on this thread, taken by the panic hook before
	/// unwinding pops the frames (`from_panic` builds the throwable after the unwind).
	static PANIC_STACK: RefCell<Vec<StackTraceElement>> = const { RefCell::new(Vec::new()) };
}

/// Guard for one pushed shadow frame: restores the stack depth on drop (also on unwind).
pub struct JavaFrameGuard {
	depth: usize,
}

impl Drop for JavaFrameGuard {
	fn drop(&mut self) {
		let depth = self.depth;
		let _ = JAVA_STACK.try_with(|s| s.borrow_mut().truncate(depth));
	}
}

/// Push a Java frame onto the shadow stack until the returned guard is dropped.
pub fn java_frame(el: StackTraceElement) -> JavaFrameGuard {
	JAVA_STACK.with(|s| {
		let mut s = s.borrow_mut();
		let depth = s.len();
		s.push(el);
		JavaFrameGuard { depth }
	})
}

/// The current shadow stack, top frame first (`Throwable.getStackTrace()` order).
pub fn current_java_stack() -> Vec<StackTraceElement> {
	JAVA_STACK.with(|s| s.borrow().iter().rev().copied().collect())
}

/// `jframe!("jadx.core.Cls", "method", "Cls.java", 123; "callee", ...);` — push the Java frame of
/// the current statement for the rest of the enclosing block. After `;`: the simple names of the
/// methods the Java statement calls (the possible next frames up) and/or `throws` when an exception
/// can originate at that line (see [`StackTraceElement::calls`]).
/// `jframe!(module "java.base", ...)` for JDK frames.
#[macro_export]
macro_rules! jframe {
	(module $module:literal, $cls:literal, $mth:literal, $file:literal, $line:literal; $($callee:tt),+) => {
		let _jframe_guard = $crate::java::exceptions::java_frame($crate::java::exceptions::StackTraceElement {
			module: Some($module),
			declaring_class: $cls,
			method_name: $mth,
			file_name: $file,
			line_number: $line,
			calls: &[$($crate::jframe_callee!($callee)),+],
		});
	};
	($cls:literal, $mth:literal, $file:literal, $line:literal; $($callee:tt),+) => {
		let _jframe_guard = $crate::java::exceptions::java_frame($crate::java::exceptions::StackTraceElement {
			module: None,
			declaring_class: $cls,
			method_name: $mth,
			file_name: $file,
			line_number: $line,
			calls: &[$($crate::jframe_callee!($callee)),+],
		});
	};
}

#[doc(hidden)]
#[macro_export]
macro_rules! jframe_callee {
	(throws) => {
		$crate::java::exceptions::THROW_SITE
	};
	($callee:literal) => {
		$callee
	};
}

/// A thrown Java exception object.
#[derive(Debug)]
pub struct JavaThrowable {
	pub class: &'static ThrowableClass,
	pub message: Option<JStr>,
	pub cause: Option<Box<JavaThrowable>>,
	/// Java stack trace (top frame first), filled at construction from the shadow stack.
	/// Shared and mutable: a Rust clone stands for another reference to the same Java exception
	/// object, and `setStackTrace` (Utils.filter) on one is seen by all.
	stack_trace: Arc<Mutex<Vec<StackTraceElement>>>,
}

impl Clone for JavaThrowable {
	fn clone(&self) -> JavaThrowable {
		JavaThrowable {
			class: self.class,
			message: self.message.clone(),
			cause: self.cause.clone(),
			stack_trace: Arc::clone(&self.stack_trace),
		}
	}
}

pub type JResult<T> = Result<T, JavaThrowable>;

impl JavaThrowable {
	pub fn new(class: &'static ThrowableClass, message: impl Into<JStr>) -> JavaThrowable {
		JavaThrowable { class, message: Some(message.into()), cause: None, stack_trace: Arc::new(Mutex::new(current_java_stack())) }
	}

	pub fn without_message(class: &'static ThrowableClass) -> JavaThrowable {
		JavaThrowable { class, message: None, cause: None, stack_trace: Arc::new(Mutex::new(current_java_stack())) }
	}

	/// `getStackTrace()` (a copy, as in Java).
	pub fn get_stack_trace(&self) -> Vec<StackTraceElement> {
		self.stack_trace.lock().unwrap_or_else(|e| e.into_inner()).clone()
	}

	/// `setStackTrace(StackTraceElement[])`.
	pub fn set_stack_trace(&self, trace: Vec<StackTraceElement>) {
		*self.stack_trace.lock().unwrap_or_else(|e| e.into_inner()) = trace;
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

/// Throw an unchecked Java exception (unwinds).
pub fn throw(t: JavaThrowable) -> ! {
	panic::panic_any(t)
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
pub fn java_try<T>(body: impl FnOnce() -> JResult<T>) -> JResult<T> {
	match panic::catch_unwind(AssertUnwindSafe(body)) {
		Ok(r) => r,
		Err(payload) => Err(from_panic(payload)),
	}
}

fn from_panic(payload: Box<dyn std::any::Any + Send>) -> JavaThrowable {
	let payload = match payload.downcast::<JavaThrowable>() {
		Ok(t) => return *t,
		Err(p) => p,
	};
	let t = from_rust_panic(payload);
	// The JVM fills the trace where the exception is raised: the shadow stack at the panic.
	t.set_stack_trace(PANIC_STACK.with(|s| s.borrow().iter().rev().copied().collect()));
	t
}

fn from_rust_panic(payload: Box<dyn std::any::Any + Send>) -> JavaThrowable {
	let msg = payload
		.downcast_ref::<String>()
		.cloned()
		.or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
		.unwrap_or_default();
	// Rust panics standing in for Java runtime exceptions (messages are approximations:
	// DIVERGENCES.md).
	if let Some(rest) = msg.strip_prefix("index out of bounds: the len is ") {
		// "index out of bounds: the len is L but the index is I"
		let mut parts = rest.split(" but the index is ");
		let (len, idx) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
		return JavaThrowable::new(
			&INDEX_OUT_OF_BOUNDS_EXCEPTION,
			format!("Index {} out of bounds for length {}", idx, len),
		);
	}
	if msg.contains("called `Option::unwrap()` on a `None` value") || msg.starts_with("NPE") {
		// DIVERGENCES.md NPE stand-ins: the JDK helpful-NPE text is not known here.
		return JavaThrowable::without_message(&NULL_POINTER_EXCEPTION);
	}
	// Panics whose message starts with a JDK exception simple name (e.g. the port's
	// `expect("NullPointerException: ...")` sites) stand for that exception class.
	for (name, class) in NAMED_PANIC_CLASSES {
		if msg == *name {
			return JavaThrowable::without_message(class);
		}
		if let Some(rest) = msg.strip_prefix(name).and_then(|r| r.strip_prefix(": ")) {
			return JavaThrowable::new(class, rest.to_string());
		}
	}
	// Rust collection index / range panics standing in for IndexOutOfBoundsException.
	if let Some(t) = index_panic(&msg) {
		return t;
	}
	if msg.contains("attempt to divide by zero") || msg.contains("remainder with a divisor of zero") {
		return JavaThrowable::new(&ARITHMETIC_EXCEPTION, "/ by zero");
	}
	JavaThrowable::new(&RUNTIME_EXCEPTION, msg)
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
				format!("Index {} out of bounds for length {}", i, l),
			),
			_ => JavaThrowable::new(&INDEX_OUT_OF_BOUNDS_EXCEPTION, raw.to_string()),
		}
	}
	// "removal index (is I) should be < len (is L)" and similar
	for prefix in ["removal index (is ", "insertion index (is ", "swap_remove index (is "] {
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

/// Install once at startup: silences the default panic print for Java throws caught by `java_try`.
pub fn install_panic_hook() {
	let default = panic::take_hook();
	panic::set_hook(Box::new(move |info| {
		if info.payload().downcast_ref::<JavaThrowable>().is_none() {
			let _ = PANIC_STACK.try_with(|p| {
				let snapshot = JAVA_STACK.try_with(|s| s.borrow().clone()).unwrap_or_default();
				*p.borrow_mut() = snapshot;
			});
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

	#[test]
	fn shadow_frames_and_chain_check() {
		fn outer() -> JavaThrowable {
			crate::jframe!("jadx.A", "outer", "A.java", 10; "inner");
			inner()
		}
		fn inner() -> JavaThrowable {
			crate::jframe!("jadx.B", "inner", "B.java", 20; throws);
			JavaThrowable::new(&TEST_RUNTIME, "x")
		}
		let e = outer();
		let trace = e.get_stack_trace();
		assert_eq!(trace.len(), 2);
		assert_eq!(trace[0].to_string(), "jadx.B.inner(B.java:20)");
		assert!(is_complete_chain(&trace, 1));
		assert!(current_java_stack().is_empty());
		// clones share the trace (one Java object)
		let c = e.clone();
		c.set_stack_trace(Vec::new());
		assert!(e.get_stack_trace().is_empty());
		// gap: the top frame is a call site, not a throw site
		let gap = {
			crate::jframe!("jadx.A", "outer", "A.java", 10; "inner");
			JavaThrowable::new(&TEST_RUNTIME, "y")
		};
		assert!(!is_complete_chain(&gap.get_stack_trace(), 0));
	}

	#[test]
	fn checked_is_err() {
		assert!(TEST_CHECKED.is_checked());
		assert!(!TEST_RUNTIME.is_checked());
		let r: JResult<()> = java_try(|| Err(JavaThrowable::new(&TEST_CHECKED, "bad")));
		assert!(r.unwrap_err().is_instance_of(&EXCEPTION));
	}
}
