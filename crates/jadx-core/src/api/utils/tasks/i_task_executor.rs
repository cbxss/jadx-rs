// Ported from jadx-core/src/main/java/jadx/api/utils/tasks/ITaskExecutor.java

// JAVA: import java.util.concurrent.ExecutorService;
// Re-exported (pub) so implementors (`TaskExecutor`) name the same type as the trait signature.
pub use crate::java::util::concurrent::ExecutorService;

/// Java `public interface ITaskExecutor`: schedule and execute tasks combined into stages with
/// parallel or sequential execution (similar to the fork-join pattern).
///
/// Interface with open implementors (`TaskExecutor`) -> `trait`. TYPES.tsv: scope `value`,
/// equality `identity`, so the methods take no `cx`.
///
/// Java `List<? extends Runnable>` / `Runnable` have no shared Rust type yet; they are mapped the
/// way OWNERSHIP.tsv maps `TaskExecutor.ExecStage.tasks`: `Vec<Box<dyn FnOnce() + 'a>>` for the list
/// (taken by value, since the implementor stores it) and `Box<dyn FnOnce() + 'a>` for a single task.
/// `FnOnce`: `TaskExecutor.wrapTask` runs each `Runnable` exactly once. The lifetime `'a` is not
/// `'static`: Java lambdas capture borrowed locals (e.g. `outDir` and `decompileBatch` in the
/// `JadxDecompiler.appendSourcesSave` batch lambda), so the implementor's stage type takes the
/// same `'a`.
///
/// `ExecutorService` is the shared-core `crate::java::util::concurrent::ExecutorService` handle.
/// `get_internal_executor` returns a borrow of the live reference, so it cannot outlive a later stop (Java nulls `executor` in `stopExecution`).
///
/// No method of this interface is overloaded in OVERLOADS.tsv, so all names are plain snake_case.
pub trait ITaskExecutor<'a> {
	/// Java `void addParallelTasks(List<? extends Runnable> parallelTasks)`: add parallel stage
	/// with provided tasks.
	fn add_parallel_tasks(&mut self, parallel_tasks: Vec<Box<dyn FnOnce() + 'a>>);

	/// Java `void addSequentialTasks(List<? extends Runnable> seqTasks)`: add sequential stage
	/// with provided tasks.
	fn add_sequential_tasks(&mut self, seq_tasks: Vec<Box<dyn FnOnce() + 'a>>);

	/// Java `void addSequentialTask(Runnable task)`: add sequential stage with a single task.
	fn add_sequential_task(&mut self, task: Box<dyn FnOnce() + 'a>);

	/// Java `int getTasksCount()`: scheduled tasks count.
	fn get_tasks_count(&self) -> i32;

	/// Java `void setThreadsCount(int threadsCount)`: set threads count for parallel stage.
	/// Can be changed during execution (Java `AtomicInteger`), so it takes `&self`: the
	/// implementor keeps the count in an atomic. Defaults to half of processors count.
	fn set_threads_count(&self, threads_count: i32);

	/// Java `int getThreadsCount()`.
	fn get_threads_count(&self) -> i32;

	/// Java `void execute()`: start tasks execution. Java hands the stages to its executor and
	/// returns at once (`executor.execute(this::runStages)`); callers then poll `is_running` and
	/// `get_progress` while the tasks run. Implementations must not block until the tasks finish.
	fn execute(&mut self);

	/// Java `int getProgress()`.
	fn get_progress(&self) -> i32;

	/// Java `void terminate()`: not started tasks will be not executed after this method
	/// invocation. Called from inside running tasks (`terminateWithError`) and from other threads
	/// (`BackgroundExecutor.cancelTask`), so it takes `&self` and the flag is an atomic.
	fn terminate(&self);

	/// Java `boolean isTerminating()`.
	fn is_terminating(&self) -> bool;

	/// Java `boolean isRunning()`.
	fn is_running(&self) -> bool;

	/// Java `void awaitTermination()`: block until execution is finished. If a task failed with
	/// an `Error`, Java rethrows that stored throwable here (`throw error`): it is unchecked and
	/// unwinds, so an implementation panics via `jthrow!` / `exceptions::throw`, never `Result`.
	fn await_termination(&self);

	/// Java `@Nullable ExecutorService getInternalExecutor()`: return internal executor service.
	/// Java returns the live `executor` field, so this borrows it from `self`. `None` because the
	/// interface is `@Nullable` (no executor before `execute()`, or after it is stopped).
	fn get_internal_executor(&self) -> Option<&ExecutorService>;
}
