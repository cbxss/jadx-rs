// Not a Java type: the `-j N > 1` output writer (PORTING.md resolved question 20c, 20f, 20g).

//! Output writer: one FIFO helper thread that runs output-file writes while the stage thread
//! keeps decompiling.
//!
//! - Enabled while a `TaskExecutor` runs its stages with `threads_count > 1`
//!   (`OutputWriterGuard::install`), installed as a thread-local on the stage thread. With no
//!   writer installed every entry point runs inline, exactly the `-j 1` code path.
//! - Jobs are a closed enum of owned plain data (`Job`): no closures, no `Shared` handles. A job
//!   body is exactly what Java runs inside the `try` of `SaveCode.save(String, File)` /
//!   `ResourcesSaver.saveToFile` (`DECODED_DATA`), including the `catch (Exception)` log; the
//!   bodies live in those files (`save_code::save_string_file_body`,
//!   `ResourcesSaver::write_decoded_data_body`).
//! - mkdirs stays on the stage thread (`prepare_file` / `make_dirs_for_file`): fast path when the
//!   parent already is a directory, else `barrier()` then the Java `makeDirs` (which may throw).
//! - The queue is bounded by bytes in flight (`MAX_BYTES_IN_FLIGHT`); a larger job runs inline
//!   after `barrier()`.
//! - Errors (20g): a job that unwinds (only a non-`Exception` throwable can, the body catches
//!   `Exception`) is recorded in a first-panic slot; afterwards the writer discards every queued
//!   job, and every stage-thread entry point re-raises the slot (`resume_unwind`, a clone each
//!   time) instead of touching the filesystem.

use std::any::Any;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use crate::core::dex::visitors::save_code;
use crate::core::utils::files::file_utils;
use crate::core::xmlgen::resources_saver::ResourcesSaver;
use crate::java::io::File;
use crate::java::{JStr, JavaThrowable};

/// Bound on the bytes held by queued and running jobs (20c, 20g: 16 MiB).
pub const MAX_BYTES_IN_FLIGHT: usize = 16 << 20;

/// One output-file write. Owned plain data only (PORTING.md 20c).
pub enum Job {
	/// `SaveCode.save(String code, File file)` after `prepareFile`: the `try` body
	/// (`PrintWriter` + `println`) and its `"Save file error"` catch.
	Text { file: File, code: JStr },
	/// `ResourcesSaver.saveToFile` `DECODED_DATA` after `makeDirsForFile`: `Files.write` and its
	/// `"Resource '{}' not saved, got exception"` catch (`name` is `rc.getName()`).
	Bytes { file: File, data: Vec<i8>, name: JStr },
	/// Test only: a job that throws a non-`Exception` throwable (an `Error`).
	#[cfg(test)]
	TestError,
	/// Test only: blocks until the gate opens, then throws an `Error`.
	#[cfg(test)]
	TestBlockThenError(Arc<(Mutex<bool>, Condvar)>),
}

impl Job {
	/// Bytes this job holds while queued (bound accounting only).
	fn size(&self) -> usize {
		match self {
			Job::Text { code, .. } => code.len_utf16() * 2,
			Job::Bytes { data, .. } => data.len(),
			#[cfg(test)]
			Job::TestError | Job::TestBlockThenError(_) => 0,
		}
	}

	/// Run the Java `try` body and its `catch (Exception)`. Anything else unwinds, as in Java.
	fn run(self) {
		match self {
			Job::Text { file, code } => save_code::save_string_file_body(&code, &file),
			Job::Bytes { file, data, name } => ResourcesSaver::write_decoded_data_body(&file, &data, &name),
			#[cfg(test)]
			Job::TestError => crate::java::exceptions::throw(JavaThrowable::new(&crate::java::exceptions::ERROR, "test error")),
			#[cfg(test)]
			Job::TestBlockThenError(gate) => {
				let (lock, cv) = &*gate;
				let mut open = lock.lock().unwrap_or_else(PoisonError::into_inner);
				while !*open {
					open = cv.wait(open).unwrap_or_else(PoisonError::into_inner);
				}
				drop(open);
				crate::java::exceptions::throw(JavaThrowable::new(&crate::java::exceptions::ERROR, "test error"))
			}
		}
	}
}

/// A recorded writer panic, kept so every later entry point can re-raise it.
#[derive(Clone)]
enum Recorded {
	Throwable(JavaThrowable),
	Other(String),
}

impl Recorded {
	fn from_payload(payload: Box<dyn Any + Send>) -> Recorded {
		let payload = match payload.downcast::<JavaThrowable>() {
			Ok(t) => return Recorded::Throwable(*t),
			Err(p) => p,
		};
		let msg = payload
			.downcast_ref::<String>()
			.cloned()
			.or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
			.unwrap_or_else(|| "Box<dyn Any>".to_string());
		Recorded::Other(msg)
	}

	fn describe(&self) -> String {
		match self {
			Recorded::Throwable(t) => t.to_string(),
			Recorded::Other(s) => s.clone(),
		}
	}

	/// Re-raise on the stage thread (no panic hook: the writer thread already reported it).
	fn raise(&self) -> ! {
		match self {
			Recorded::Throwable(t) => panic::resume_unwind(Box::new(t.clone())),
			Recorded::Other(s) => panic::resume_unwind(Box::new(s.clone())),
		}
	}
}

struct State {
	queue: VecDeque<Job>,
	/// Bytes held by queued jobs plus the running one.
	bytes: usize,
	/// A popped job is still running (or being discarded).
	busy: bool,
	/// First writer panic (20g).
	panic: Option<Recorded>,
	/// Set by the stage thread when the slot was re-raised at least once.
	raised: bool,
	/// No more submits: the writer exits once the queue is empty.
	closed: bool,
}

struct Inner {
	state: Mutex<State>,
	cv: Condvar,
}

impl Inner {
	fn lock(&self) -> MutexGuard<'_, State> {
		self.state.lock().unwrap_or_else(PoisonError::into_inner)
	}

	fn wait<'g>(&self, guard: MutexGuard<'g, State>) -> MutexGuard<'g, State> {
		self.cv.wait(guard).unwrap_or_else(PoisonError::into_inner)
	}
}

fn writer_loop(inner: Arc<Inner>) {
	loop {
		let (job, discard) = {
			let mut s = inner.lock();
			loop {
				if let Some(job) = s.queue.pop_front() {
					s.busy = true;
					break (job, s.panic.is_some());
				}
				if s.closed {
					drop(s);
					inner.cv.notify_all();
					return;
				}
				s = inner.wait(s);
			}
		};
		inner.cv.notify_all();
		let size = job.size();
		let result = if discard {
			// 20g: after the first panic, remaining jobs are dropped without running.
			drop(job);
			Ok(())
		} else {
			panic::catch_unwind(AssertUnwindSafe(|| job.run()))
		};
		let mut s = inner.lock();
		s.busy = false;
		s.bytes -= size;
		if let Err(payload) = result {
			if s.panic.is_none() {
				s.panic = Some(Recorded::from_payload(payload));
			}
		}
		drop(s);
		inner.cv.notify_all();
	}
}

struct Writer {
	inner: Arc<Inner>,
	thread: Option<JoinHandle<()>>,
}

thread_local! {
	static ACTIVE: RefCell<Option<Writer>> = const { RefCell::new(None) };
}

fn active() -> Option<Arc<Inner>> {
	ACTIVE.with(|a| a.borrow().as_ref().map(|w| w.inner.clone()))
}

/// Whether a writer is installed on this thread (`-j N > 1` inside `TaskExecutor` stages).
pub fn is_active() -> bool {
	ACTIVE.with(|a| a.borrow().is_some())
}

/// If the writer panicked: release the lock and re-raise the slot (20g). Otherwise hand the
/// guard back.
fn check_slot(mut s: MutexGuard<'_, State>) -> MutexGuard<'_, State> {
	if let Some(recorded) = s.panic.clone() {
		s.raised = true;
		drop(s);
		recorded.raise();
	}
	s
}

/// Wait until every queued job has run. Re-raises a writer panic.
fn wait_idle(inner: &Inner) {
	let mut s = inner.lock();
	loop {
		s = check_slot(s);
		if s.queue.is_empty() && !s.busy {
			return;
		}
		s = inner.wait(s);
	}
}

/// Queue a job, or run it inline when no writer is installed (the `-j 1` path) or when it is
/// larger than the bound (after `barrier()`). Re-raises a writer panic instead of queueing.
pub fn submit(job: Job) {
	let Some(inner) = active() else {
		job.run();
		return;
	};
	let size = job.size();
	if size > MAX_BYTES_IN_FLIGHT {
		wait_idle(&inner);
		job.run();
		return;
	}
	let mut s = inner.lock();
	loop {
		s = check_slot(s);
		if s.bytes + size <= MAX_BYTES_IN_FLIGHT {
			break;
		}
		s = inner.wait(s);
	}
	s.bytes += size;
	s.queue.push_back(job);
	drop(s);
	inner.cv.notify_all();
}

/// Wait until the queue is empty and no job runs (no-op without a writer). Called before any
/// filesystem op that is not a job (`RES_LINK` copy/delete) and before a slow-path mkdirs.
/// Re-raises a writer panic.
pub fn barrier() {
	if let Some(inner) = active() {
		wait_idle(&inner);
	}
}

/// `FileUtils.makeDirsForFile(file)` for a file that is then written by a job: with a writer, the
/// parent is created on the stage thread only on the slow path (not a directory yet), after a
/// `barrier()` (20c). Without a writer: exactly `makeDirsForFile`.
pub fn make_dirs_for_file(file: &File) {
	let Some(inner) = active() else {
		file_utils::make_dirs_for_file_file(file);
		return;
	};
	drop(check_slot(inner.lock()));
	if let Some(parent) = file.get_parent_file() {
		if !parent.is_directory() {
			wait_idle(&inner);
			// JAVA: FileUtils.makeDirs -- may throw "Can't create directory", as in Java
			file_utils::make_dirs_file(Some(&parent));
		}
	}
}

/// `FileUtils.prepareFile(file)` (`cutFileName` + mkdirs) with the writer's mkdirs rule.
pub fn prepare_file(file: &File) -> File {
	if !is_active() {
		return file_utils::prepare_file(file);
	}
	let save_file = file_utils::cut_file_name(file);
	make_dirs_for_file(&save_file);
	save_file
}

/// RAII owner of the writer installed for one `TaskExecutor::run_stages` (20f).
///
/// Installed outside `run_stages`' `java_try`. `Drop` closes the queue, waits until the writer
/// ran (or, after a writer panic, discarded) every queued job, joins it and uninstalls the
/// thread-local. It never re-raises; an unreported slot is only logged.
pub struct OutputWriterGuard {
	owned: bool,
}

impl OutputWriterGuard {
	/// Install a writer on this thread if `enabled` and none is installed yet (a nested executor
	/// shares the outer writer).
	pub fn install(enabled: bool) -> OutputWriterGuard {
		if !enabled || is_active() {
			return OutputWriterGuard { owned: false };
		}
		let inner = Arc::new(Inner {
			state: Mutex::new(State {
				queue: VecDeque::new(),
				bytes: 0,
				busy: false,
				panic: None,
				raised: false,
				closed: false,
			}),
			cv: Condvar::new(),
		});
		let thread_inner = inner.clone();
		let thread = std::thread::Builder::new()
			.name("jadx-output-writer".to_string())
			.spawn(move || writer_loop(thread_inner))
			.expect("failed to spawn output writer thread");
		ACTIVE.with(|a| *a.borrow_mut() = Some(Writer { inner, thread: Some(thread) }));
		OutputWriterGuard { owned: true }
	}

	/// Whether this guard installed the writer.
	pub fn is_owner(&self) -> bool {
		self.owned
	}

	/// Normal-path finish (drain, join, uninstall). Call `barrier()` first to see a writer panic.
	pub fn finish(self) {
		drop(self);
	}
}

impl Drop for OutputWriterGuard {
	fn drop(&mut self) {
		if !self.owned {
			return;
		}
		let writer = ACTIVE.with(|a| a.borrow_mut().take());
		let Some(mut writer) = writer else {
			return;
		};
		{
			let mut s = writer.inner.lock();
			s.closed = true;
		}
		writer.inner.cv.notify_all();
		if let Some(thread) = writer.thread.take() {
			// The writer catches every job panic, so a join error is not expected.
			let _ = thread.join();
		}
		let s = writer.inner.lock();
		if let Some(recorded) = &s.panic {
			if !s.raised || std::thread::panicking() {
				tracing::error!("Output writer failed, remaining output files not written: {}", recorded.describe());
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::time::Duration;

	fn temp_dir(name: &str) -> std::path::PathBuf {
		let dir = std::env::temp_dir().join(format!("jadx-output-writer-{}-{}", name, std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();
		dir
	}

	fn file_in(dir: &std::path::Path, name: &str) -> File {
		File::new(&JStr::from(dir.join(name).to_str().unwrap()))
	}

	fn catch(f: impl FnOnce()) -> Option<JavaThrowable> {
		match panic::catch_unwind(AssertUnwindSafe(f)) {
			Ok(()) => None,
			Err(p) => Some(p.downcast::<JavaThrowable>().map(|b| *b).expect("JavaThrowable payload")),
		}
	}

	#[test]
	fn writes_in_order_and_inline_without_writer() {
		let dir = temp_dir("order");
		{
			let guard = OutputWriterGuard::install(true);
			assert!(guard.is_owner());
			submit(Job::Text { file: file_in(&dir, "a.txt"), code: JStr::from("one") });
			submit(Job::Text { file: file_in(&dir, "a.txt"), code: JStr::from("two") });
			barrier();
			guard.finish();
		}
		assert!(!is_active());
		assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "two\n");
		submit(Job::Bytes { file: file_in(&dir, "b.bin"), data: vec![1, 2], name: JStr::from("b") });
		assert_eq!(std::fs::read(dir.join("b.bin")).unwrap(), vec![1u8, 2]);
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn later_jobs_not_written_after_writer_error() {
		let dir = temp_dir("error");
		let guard = OutputWriterGuard::install(true);
		submit(Job::Text { file: file_in(&dir, "before.txt"), code: JStr::from("x") });
		submit(Job::TestError);
		submit_ignoring_error(Job::Text { file: file_in(&dir, "after.txt"), code: JStr::from("y") });
		let err = catch(barrier).expect("barrier re-raises the writer error");
		assert!(err.is_instance_of(&crate::java::exceptions::ERROR));
		// Every later entry point re-raises too, and writes nothing.
		assert!(catch(|| submit(Job::Text { file: file_in(&dir, "late.txt"), code: JStr::from("z") })).is_some());
		assert!(catch(|| make_dirs_for_file(&file_in(&dir, "newdir/f.txt"))).is_some());
		guard.finish();
		assert!(dir.join("before.txt").exists());
		assert!(!dir.join("after.txt").exists());
		assert!(!dir.join("late.txt").exists());
		assert!(!dir.join("newdir").exists());
		assert!(!is_active());
		let _ = std::fs::remove_dir_all(&dir);
	}

	fn submit_ignoring_error(job: Job) {
		let _ = catch(|| submit(job));
	}

	#[test]
	fn full_queue_does_not_hang_when_writer_errors() {
		let dir = temp_dir("full");
		let guard = OutputWriterGuard::install(true);
		let gate = Arc::new((Mutex::new(false), Condvar::new()));
		submit(Job::TestBlockThenError(gate.clone()));
		// Fill the queue to the bound; the writer is blocked, so the next submit must wait.
		let big = JStr::from("a".repeat(MAX_BYTES_IN_FLIGHT / 2 - 16).as_str());
		submit(Job::Text { file: file_in(&dir, "big1.txt"), code: big.clone() });
		let opener = {
			let gate = gate.clone();
			std::thread::spawn(move || {
				std::thread::sleep(Duration::from_millis(100));
				let (lock, cv) = &*gate;
				*lock.lock().unwrap() = true;
				cv.notify_all();
			})
		};
		let err = catch(|| submit(Job::Text { file: file_in(&dir, "big2.txt"), code: big.clone() }));
		assert!(err.is_some(), "submit on a full queue re-raises the writer error");
		opener.join().unwrap();
		assert!(catch(barrier).is_some());
		guard.finish();
		assert!(!dir.join("big1.txt").exists());
		assert!(!dir.join("big2.txt").exists());
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn guard_unwind_path_joins_without_reraising() {
		let dir = temp_dir("unwind");
		let result = panic::catch_unwind(AssertUnwindSafe(|| {
			let _guard = OutputWriterGuard::install(true);
			submit(Job::Text { file: file_in(&dir, "queued.txt"), code: JStr::from("q") });
			submit(Job::TestError);
			submit_ignoring_error(Job::Text { file: file_in(&dir, "dropped.txt"), code: JStr::from("d") });
			panic::resume_unwind(Box::new("stage thread panic".to_string()));
		}));
		let payload = result.expect_err("the stage panic propagates");
		assert_eq!(payload.downcast_ref::<String>().map(String::as_str), Some("stage thread panic"));
		assert!(!is_active());
		// Queued before the failure: written. After the writer error: discarded.
		assert!(dir.join("queued.txt").exists());
		assert!(!dir.join("dropped.txt").exists());
		let _ = std::fs::remove_dir_all(&dir);
	}
}
