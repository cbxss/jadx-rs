// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/JadxError.java

use std::cmp::Ordering;

use crate::core::utils::utils::get_stack_trace_throwable;
use crate::java::{JStr, JStrBuilder, JavaHash, JavaThrowable};

/// Java `public class JadxError implements Comparable<JadxError>`.
///
/// Fields per OWNERSHIP.tsv: `error` is `JStr` (final, never null), `cause` is
/// `Option<JavaThrowable>` (final, nullable). Equality is `java` (TYPES.tsv): `equals` and
/// `hashCode` read only `error`, `compareTo` compares only `error`.
pub struct JadxError {
	error: JStr,
	cause: Option<JavaThrowable>,
}

impl JadxError {
	/// Java `public JadxError(String error, Throwable cause)`. Single constructor, so the name is
	/// `new`.
	pub fn new(error: JStr, cause: Option<JavaThrowable>) -> JadxError {
		// JAVA: Objects.requireNonNull(error) — error is a JStr, never null (OWNERSHIP.tsv)
		JadxError { error, cause }
	}

	/// Java `public String getError()`.
	pub fn get_error(&self) -> &JStr {
		&self.error
	}

	/// Java `public Throwable getCause()`.
	pub fn get_cause(&self) -> Option<&JavaThrowable> {
		self.cause.as_ref()
	}

	/// Java `public String toString()`.
	pub fn to_jstring(&self) -> JStr {
		let mut str = JStrBuilder::new();
		str.append_str("JadxError: ").append(&self.error).append_char(' ' as u16);
		if let Some(cause) = &self.cause {
			// `cause.getClass()` → `Class.toString()` = "class " + fully-qualified name
			str.append_str("class ");
			str.append_str(cause.class.name);
			str.append_char(':' as u16);
			// `cause.getMessage()` appended as String: null → "null"
			match cause.get_message() {
				Some(msg) => {
					str.append(msg);
				}
				None => {
					str.append_str("null");
				}
			}
			str.append_char('\n' as u16);
			str.append(&get_stack_trace_throwable(cause));
		}
		str.build()
	}
}

/// Java `compareTo`: `this.error.compareTo(o.getError())`.
impl Ord for JadxError {
	fn cmp(&self, other: &JadxError) -> Ordering {
		self.error.java_cmp(&other.error)
	}
}

impl PartialOrd for JadxError {
	fn partial_cmp(&self, other: &JadxError) -> Option<Ordering> {
		Some(self.cmp(other))
	}
}

/// Java `equals`: identity, then class check (always the same class here), then `error.equals`.
impl PartialEq for JadxError {
	fn eq(&self, other: &JadxError) -> bool {
		self.error == other.error
	}
}

impl Eq for JadxError {}

/// Java `hashCode()`: `error.hashCode()`.
impl JavaHash for JadxError {
	fn java_hash(&self) -> i32 {
		self.error.java_hash()
	}
}

crate::java_to_string_no_cx!(JadxError);

// PORTING.md 25 L1: holds no body ID (`AttrList` element).
crate::trace_none!(JadxError);
