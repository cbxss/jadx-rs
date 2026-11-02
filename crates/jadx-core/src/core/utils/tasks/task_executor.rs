// Ported from jadx-core/src/main/java/jadx/core/utils/tasks/TaskExecutor.java

//! `TaskExecutor`: schedule and execute tasks combined into stages (parallel or sequential).
//!
//! - `Runnable` / `List<? extends Runnable>` follow the `ITaskExecutor` trait mapping:
//!   `Box<dyn FnOnce() + 'a>` / `Vec<Box<dyn FnOnce() + 'a>>`.
//! - `ExecutorService` / `Executors` come from `crate::java::util::concurrent`. The field type
//!   is imported through `i_task_executor.rs` so `get_internal_executor` matches the trait; that
//!   file must re-export the shim (`pub use crate::java::util::concurrent::ExecutorService;`)
//!   in place of its opaque placeholder.
//! - DIVERGENCE (single-threaded first, PORTING.md): the shim executor only accepts
//!   `Send + 'static` runnables, but tasks are `Box<dyn FnOnce() + 'a>` (trait type, not `Send`,
//!   and capturing borrowed state), and `runStages` needs `&mut self`. So `execute()` still
//!   creates the `task-s` executor (Java's state: `getInternalExecutor` is non-null while
//!   running) but runs `runStages` on the calling thread, and parallel stages run their tasks in
//!   order on that thread (as Java does for `threads == 1`). Callers (`execute(); awaitTermination()`)
//!   observe the same results; `execute()` blocks until the stages finish.
//! - `executorSync` is only a monitor for `synchronized` blocks: dropped (single-threaded),
//!   each block keeps a `// JAVA: synchronized(executorSync)` comment. guide_gap: this class is
//!   genuinely concurrent (`execute` must not block; `terminate` is called from other threads;
//!   `stopExecution` runs on the stage thread and `wrapTask`/`terminateWithError` on pool
//!   threads). Once `ExecutorService` exists, `executor`/`terminateError` need a `Mutex` (the
//!   `executorSync` monitor) and `stop_execution`, `terminate_with_error`, `wrap_task` and
//!   `run_stages` must take `&self`.
//! - Tasks are `FnOnce` because the `ITaskExecutor` trait (`i_task_executor.rs`) takes
//!   `Box<dyn FnOnce() + 'a>`; OWNERSHIP.tsv `TaskExecutor.ExecStage.tasks` says `Fn`. guide_gap:
//!   with `FnOnce` the stages are consumed by `run_stages`, so a second `execute()` re-runs nothing
//!   (Java re-runs every stage) and stages after a `terminating` break / panic are dropped.
//!   Fixing it needs the trait switched to `Fn` (coordinator decision).
//! - `-j N > 1` (PORTING.md resolved question 20): class processing stays on this thread in
//!   serial order; only output-file writes go to the output writer thread
//!   (`output_writer.rs`), installed by `run_stages`.

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use crate::api::jadx_args::DEFAULT_THREADS_COUNT;
// JAVA: java.util.concurrent.ExecutorService -- re-exported by the trait's module (shim type) so
// `get_internal_executor` matches the `ITaskExecutor` signature.
use crate::api::utils::tasks::i_task_executor::ExecutorService;
use crate::core::utils::tasks::output_writer::{self, OutputWriterGuard};
use crate::core::utils::utils;
use crate::java::util::concurrent::{Executors, Thread, TimeUnit};
use crate::java::JStr;
use crate::api::utils::tasks::i_task_executor::ITaskExecutor;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::java::exceptions::{self, java_try, ERROR, EXCEPTION, ILLEGAL_STATE_EXCEPTION, INTERRUPTED_EXCEPTION};
use crate::java::util::JavaEnum;
use crate::java::JavaThrowable;

/// Java `private enum ExecType`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ExecType {
	PARALLEL,
	SEQUENTIAL,
}

impl JavaEnum for ExecType {
	const VALUES: &'static [Self] = &[ExecType::PARALLEL, ExecType::SEQUENTIAL];

	fn ordinal(self) -> usize {
		match self {
			ExecType::PARALLEL => 0,
			ExecType::SEQUENTIAL => 1,
		}
	}
}

impl ExecType {
	#[allow(dead_code)]
	fn name(self) -> &'static str {
		match self {
			ExecType::PARALLEL => "PARALLEL",
			ExecType::SEQUENTIAL => "SEQUENTIAL",
		}
	}
}

/// Java `private static final class ExecStage`.
struct ExecStage<'a> {
	r#type: ExecType,
	tasks: Vec<Box<dyn FnOnce() + 'a>>,
}

impl<'a> ExecStage<'a> {
	fn new(r#type: ExecType, tasks: Vec<Box<dyn FnOnce() + 'a>>) -> ExecStage<'a> {
		ExecStage { r#type, tasks }
	}

	fn get_type(&self) -> ExecType {
		self.r#type
	}

	fn get_tasks(&self) -> &[Box<dyn FnOnce() + 'a>] {
		&self.tasks
	}
}

/// Java `public class TaskExecutor implements ITaskExecutor`.
pub struct TaskExecutor<'a> {
	stages: Vec<ExecStage<'a>>,
	threads_count: AtomicI32,
	progress: AtomicI32,
	running: AtomicBool,
	terminating: AtomicBool,
	// JAVA: private final Object executorSync = new Object(); -- monitor only (synchronized dropped)
	executor: Option<ExecutorService>,
	tasks_count: i32,
	terminate_error: Option<JavaThrowable>,
}

impl<'a> TaskExecutor<'a> {
	/// Java implicit default constructor with field initializers.
	pub fn new() -> TaskExecutor<'a> {
		TaskExecutor {
			stages: Vec::new(),
			threads_count: AtomicI32::new(*DEFAULT_THREADS_COUNT),
			progress: AtomicI32::new(0),
			running: AtomicBool::new(false),
			terminating: AtomicBool::new(false),
			executor: None,
			tasks_count: 0,
			terminate_error: None,
		}
	}

	/// Java `private void stopExecution()`.
	fn stop_execution(&mut self) {
		// JAVA: synchronized (executorSync)
		self.running.store(false, Ordering::SeqCst);
		self.terminating.store(true, Ordering::SeqCst);
		if self.executor.is_some() {
			self.executor.as_ref().unwrap().shutdown();
			self.executor = None;
		}
	}

	/// Java `private void terminateWithError(Error error)`.
	fn terminate_with_error(&mut self, error: JavaThrowable) {
		if self.terminating.load(Ordering::SeqCst) {
			return;
		}
		self.terminate_error = Some(error);
		self.terminate();
		// JAVA: @SuppressWarnings("DataFlowIssue") executor.shutdownNow(); -- NPE if executor is null
		self.executor.as_ref().expect("NPE: TaskExecutor.executor").shutdown_now();
	}

	/// Java `private void runStages()`.
	///
	/// Tasks are `FnOnce`, so the stages are moved out of `self.stages` when run (Java keeps the
	/// list; a second `execute()` would re-run the same stages).
	///
	/// Not Java (PORTING.md 20c/20f): with `threads_count > 1` the output writer is installed for
	/// the duration of the stages, through an RAII guard outside the `java_try` (guard-conflict
	/// panics skip the `stopExecution()` "finally"). It is drained after every stage (so a later
	/// stage, e.g. `ExportGradle`, sees every file), and finished before `stopExecution()`.
	fn run_stages(&mut self) {
		let writer_guard = OutputWriterGuard::install(self.threads_count.load(Ordering::SeqCst) > 1);
		let result = java_try(|| {
			let stages = std::mem::take(&mut self.stages);
			for stage in stages {
				let threads = std::cmp::min(stage.get_tasks().len() as i32, self.threads_count.load(Ordering::SeqCst));
				if stage.get_type() == ExecType::SEQUENTIAL || threads == 1 {
					for task in stage.tasks {
						self.wrap_task(task);
					}
				} else {
					// JAVA: ExecutorService parallelExecutor = Executors.newFixedThreadPool(threads, Utils.simpleThreadFactory("task-p"));
					// JAVA: for (Runnable task : stage.getTasks()) parallelExecutor.execute(() -> wrapTask(task));
					// JAVA: parallelExecutor.shutdown(); awaitExecutorTermination(parallelExecutor);
					// DIVERGENCE: tasks are not `Send + 'static` (trait type) and `wrapTask` needs
					// `&mut self`, so they cannot go to pool threads; run them in order here
					// (PORTING.md 20: only output writes go to the output writer thread).
					let _ = threads;
					for task in stage.tasks {
						self.wrap_task(task);
					}
				}
				self.drain_output_writer();
				if self.terminating.load(Ordering::SeqCst) {
					break;
				}
			}
			Ok(())
		});
		// Not Java: finish the output writer (every queued write done, thread joined) before the
		// executor reports it stopped. A writer panic was already routed by `drain_output_writer`.
		writer_guard.finish();
		// JAVA: finally { stopExecution(); }
		self.stop_execution();
		if let Err(e) = result {
			exceptions::throw(e);
		}
	}

	/// Not Java (PORTING.md 20g): wait for the output writer at a stage boundary. A writer panic
	/// re-raised here is handled like an `Error` escaping the stage's last task in `wrapTask`.
	/// Runs even when terminating: queued writes precede the stop in program order.
	fn drain_output_writer(&mut self) {
		if !output_writer::is_active() {
			return;
		}
		match java_try(|| {
			output_writer::barrier();
			Ok(())
		}) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&ERROR) => {
				self.terminate_with_error(e);
			}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				tracing::error!(error = %e, "Unhandled task exception:");
			}
			Err(e) => exceptions::throw(e),
		}
	}

	/// Java `private void wrapTask(Runnable task)`.
	fn wrap_task(&mut self, task: Box<dyn FnOnce() + 'a>) {
		if self.terminating.load(Ordering::SeqCst) {
			return;
		}
		let progress = &self.progress;
		match java_try(|| {
			task();
			progress.fetch_add(1, Ordering::SeqCst);
			Ok(())
		}) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&ERROR) => {
				self.terminate_with_error(e);
			}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				tracing::error!(error = %e, "Unhandled task exception:");
			}
			Err(e) => exceptions::throw(e),
		}
	}
}

impl<'a> Default for TaskExecutor<'a> {
	fn default() -> Self {
		TaskExecutor::new()
	}
}

impl<'a> ITaskExecutor<'a> for TaskExecutor<'a> {
	/// Java `public void addParallelTasks(List<? extends Runnable> parallelTasks)`.
	fn add_parallel_tasks(&mut self, parallel_tasks: Vec<Box<dyn FnOnce() + 'a>>) {
		if parallel_tasks.is_empty() {
			return;
		}
		self.tasks_count = self.tasks_count.wrapping_add(parallel_tasks.len() as i32);
		self.stages.push(ExecStage::new(ExecType::PARALLEL, parallel_tasks));
	}

	/// Java `public void addSequentialTasks(List<? extends Runnable> seqTasks)`.
	fn add_sequential_tasks(&mut self, seq_tasks: Vec<Box<dyn FnOnce() + 'a>>) {
		if seq_tasks.is_empty() {
			return;
		}
		self.tasks_count = self.tasks_count.wrapping_add(seq_tasks.len() as i32);
		self.stages.push(ExecStage::new(ExecType::SEQUENTIAL, seq_tasks));
	}

	/// Java `public void addSequentialTask(Runnable seqTask)`.
	fn add_sequential_task(&mut self, seq_task: Box<dyn FnOnce() + 'a>) {
		// JAVA: Collections.singletonList(seqTask)
		self.add_sequential_tasks(vec![seq_task]);
	}

	/// Java `public int getTasksCount()`.
	fn get_tasks_count(&self) -> i32 {
		self.tasks_count
	}

	/// Java `public void setThreadsCount(int count)`.
	fn set_threads_count(&self, count: i32) {
		self.threads_count.store(count, Ordering::SeqCst);
	}

	/// Java `public int getThreadsCount()`.
	fn get_threads_count(&self) -> i32 {
		self.threads_count.load(Ordering::SeqCst)
	}

	/// Java `public void execute()`.
	fn execute(&mut self) {
		// JAVA: synchronized (executorSync)
		if self.running.load(Ordering::SeqCst) || self.executor.is_some() {
			crate::jthrow!(ILLEGAL_STATE_EXCEPTION, "Already executing");
		}
		let executor: ExecutorService =
			Executors::new_fixed_thread_pool_int_thread_factory(1, utils::simple_thread_factory(&JStr::from("task-s")));
		self.executor = Some(executor);
		self.running.store(true, Ordering::SeqCst);
		self.terminating.store(false, Ordering::SeqCst);
		self.progress.store(0, Ordering::SeqCst);
		// JAVA: executor.execute(this::runStages);
		// DIVERGENCE: `runStages` needs `&mut self` and non-`Send` tasks, so it cannot be handed
		// to the executor thread; it runs on the calling thread (see module doc).
		// In Java a throwable escaping `runStages` only ends the `task-s` worker and goes to its
		// uncaught handler (`Utils.simpleThreadFactory` -> `SimpleUncaughtExceptionHandler`); it never
		// reaches the caller of `execute()`. Mirror that by logging instead of rethrowing.
		if let Err(e) = java_try(|| {
			self.run_stages();
			Ok(())
		}) {
			// JAVA: SimpleUncaughtExceptionHandler.uncaughtException(taskSThread, e) -- the
			// OutOfMemoryError branch interrupts the (dying) worker thread; there is no worker
			// thread here, so only the log is kept.
			tracing::error!("Uncaught thread exception, thread: jadx-task-s\n{}", utils::get_full_stack_trace(&e));
		}
	}

	/// Java `public int getProgress()`.
	fn get_progress(&self) -> i32 {
		self.progress.load(Ordering::SeqCst)
	}

	/// Java `public void terminate()`.
	fn terminate(&self) {
		self.terminating.store(true, Ordering::SeqCst);
	}

	/// Java `public boolean isTerminating()`.
	fn is_terminating(&self) -> bool {
		self.terminating.load(Ordering::SeqCst)
	}

	/// Java `public boolean isRunning()`.
	fn is_running(&self) -> bool {
		self.running.load(Ordering::SeqCst)
	}

	/// Java `public void awaitTermination()`.
	fn await_termination(&self) {
		let active_executor = self.executor.as_ref();
		if let Some(active_executor) = active_executor {
			if self.running.load(Ordering::SeqCst) {
				await_executor_termination(active_executor);
			}
		}
		let error = self.terminate_error.clone();
		if let Some(error) = error {
			exceptions::throw(error);
		}
	}

	/// Java `public @Nullable ExecutorService getInternalExecutor()`.
	fn get_internal_executor(&self) -> Option<&ExecutorService> {
		self.executor.as_ref()
	}
}

/// Java `public static void awaitExecutorTermination(ExecutorService executor)`.
pub fn await_executor_termination(executor: &ExecutorService) {
	match java_try(|| {
		let complete: bool = executor.await_termination(10, TimeUnit::DAYS)?;
		if !complete {
			crate::jthrow!(JADX_RUNTIME_EXCEPTION, "Executor timeout");
		}
		Ok(())
	}) {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&INTERRUPTED_EXCEPTION) => {
			Thread::current_thread().interrupt();
		}
		// JAVA: method declares no checked exceptions; anything else is unchecked and propagates
		Err(e) => exceptions::throw(e),
	}
}
