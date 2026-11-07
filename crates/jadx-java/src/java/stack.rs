//! JVM thread-stack depth budget: `java.lang.StackOverflowError` for unbounded recursion.
//!
//! The JVM throws `StackOverflowError` when a thread's stack is exhausted and jadx catches it
//! (DepthTraversal, ProcessClass, ...), recording an error comment for the method. A Rust stack
//! overflow aborts the process instead. Threads running Java code record their stack base here at
//! start ([`enter_thread`]); [`check`] (called at the entry of recursion dispatchers that can
//! recurse without bound, as in Java) throws `StackOverflowError` once the thread has used
//! [`JAVA_STACK_BUDGET`] bytes of stack. The budget is far above the deepest stack any finished
//! run uses (about 2 MB), so only runs that would otherwise abort change (PORTING.md 26 B1).

use std::cell::Cell;

use super::exceptions::{throw, JavaThrowable, STACK_OVERFLOW_ERROR};

/// Stack bytes a thread may use before [`check`] throws `StackOverflowError`. Must stay well below
/// the reserved thread stack (`JAVA_THREAD_STACK`, jadx-cli `JAVA_MAIN_STACK`: 1 GiB) so the
/// unwinding throw and the catching handler have room.
pub const JAVA_STACK_BUDGET: usize = 64 << 20;

thread_local! {
	/// Lowest stack address this thread may reach (base minus the budget); 0 = not tracked.
	static LIMIT: Cell<usize> = const { Cell::new(0) };
}

#[inline(always)]
fn stack_pointer() -> usize {
	let marker = 0u8;
	std::hint::black_box(&marker) as *const u8 as usize
}

/// Record the calling thread's current stack position as its base. Call first thing in a thread
/// that runs Java code (stacks grow downwards on every supported target).
#[inline(never)]
pub fn enter_thread() {
	let base = stack_pointer();
	LIMIT.with(|l| l.set(base.saturating_sub(JAVA_STACK_BUDGET)));
}

/// Throw `java.lang.StackOverflowError` (unwinding) if the calling thread has used more than
/// [`JAVA_STACK_BUDGET`] bytes of stack since [`enter_thread`]. No-op on untracked threads.
#[inline]
pub fn check() {
	let limit = LIMIT.with(|l| l.get());
	if stack_pointer() < limit {
		overflow();
	}
}

#[cold]
#[inline(never)]
fn overflow() -> ! {
	throw(JavaThrowable::without_message(&STACK_OVERFLOW_ERROR))
}
