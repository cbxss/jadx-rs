// Ported from jadx-cli/src/main/java/jadx/cli/JadxCLI.java

// GUIDE GAP (reported): `jadx.plugins.tools.JadxExternalPluginsLoader` (jadx-plugins-tools) is not
// in `port-map.tsv` or `TYPES.tsv` (see `build_args`). `jadx.analysis.callgraph` is ported in
// crate jadx-analysis (PORTING.md 28 m). `Class<T>` (`JadxCLIArgs.class`) is `PhantomData<T>`
// (PORTING.md Gson row).

use std::io::Write;
use std::marker::PhantomData;
use std::path::PathBuf;

use jadx_core::api::i_code_writer::ICodeWriter;
use jadx_core::api::impl_::annotated_code_writer::AnnotatedCodeWriter;
use jadx_core::api::impl_::no_op_code_cache::NoOpCodeCache;
use jadx_core::api::impl_::simple_code_writer::SimpleCodeWriter;
use jadx_core::api::jadx_args::{JadxArgs, OutputFormatEnum};
use jadx_core::api::jadx_decompiler::{JadxDecompiler, ProgressListener};
use jadx_core::api::plugins::loader::jadx_base_plugin_loader::JadxBasePluginLoader;
use jadx_core::api::usage::impl_::empty_usage_info_cache::EmptyUsageInfoCache;
use jadx_core::core::utils::exceptions::jadx_args_validate_exception::JADX_ARGS_VALIDATE_EXCEPTION;
use jadx_core::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use jadx_analysis::analysis::callgraph::api::i_call_graph::ICallGraph;
use jadx_analysis::analysis::callgraph::jadx_call_graph;
use jadx_java::java::exceptions::{java_try, throw};
use jadx_java::java::file::path::JPath;
use jadx_java::java::{JStr, JavaThrowable};
use jadx_java::shared::Shared;

use crate::cli::config::jadx_config_adapter::JadxConfigAdapter;
use crate::cli::jadx_app_common;
use crate::cli::jadx_cli_args::{self, CallGraphSaveMode, JadxCLIArgs};
use crate::cli::log_helper::{self, LogLevelEnum};
use crate::cli::plugins::jadx_files_getter::JadxFilesGetter;
use crate::cli::single_class_mode;

// JAVA: `private static final Logger LOG = LoggerFactory.getLogger(JadxCLI.class);`
// -> `tracing` macros.

// JAVA: `public class JadxCLI` has only static members (implicit default constructor, never
// instantiated), so they are free functions in this module.

/// Not Java (DIVERGENCES.md, `--version`): the version the CLI prints (`--version` and the help
/// header), where Java prints `JadxDecompiler.getVersion()`. A jadx release is stamped with its
/// version when it is built (`JADX_VERSION`); a jadx-rs build is not and would print `dev`, so
/// for an unstamped build this is the jadx-rs release version. `JadxDecompiler.getVersion()`
/// itself stays `dev`: the jadx version a plugin requires is checked against it
/// (`VerifyRequiredVersion`), and `dev` is what turns `Consts.DEBUG_EVENTS` on.
pub fn get_version() -> JStr {
	if jadx_core::core::jadx::is_dev_version() {
		JStr::from(env!("CARGO_PKG_VERSION"))
	} else {
		jadx_core::api::jadx_decompiler::get_version()
	}
}

/// Java `public static void main(String[] args)`.
pub fn main(args: &[JStr]) -> ! {
	let mut result: i32 = 1;
	// JAVA: try { result = execute(args); } finally { System.exit(result); }
	// The exit in `finally` swallows any throwable from `execute`.
	let _ = java_try(|| {
		// The process exits right after, so the decompiled tree is not torn down (PORTING.md 24 C3).
		result = execute_impl(args, None, true);
		Ok(())
	});
	std::process::exit(result);
}

/// Java `public static int execute(String[] args)`.
pub fn execute_string_arr(args: &[JStr]) -> i32 {
	execute_string_arr_consumer(args, None)
}

/// Java `public static int execute(String[] args, @Nullable Consumer<JadxArgs> argsMod)`.
pub fn execute_string_arr_consumer(args: &[JStr], args_mod: Option<&mut dyn FnMut(&mut JadxArgs)>) -> i32 {
	execute_impl(args, args_mod, false)
}

/// Body of Java `execute(String[], Consumer<JadxArgs>)`. `exiting` is true only when called from
/// `main`, which exits the process next: `run_save` then skips the `RootNode` teardown
/// (PORTING.md 24 C3). Library callers and in-process tests get the full `close()`.
fn execute_impl(args: &[JStr], args_mod: Option<&mut dyn FnMut(&mut JadxArgs)>, exiting: bool) -> i32 {
	let r: Result<i32, JavaThrowable> = java_try(|| {
		let mut config_adapter = JadxConfigAdapter::new_class_string(PhantomData::<JadxCLIArgs>, JStr::from("cli"));
		let cli_args: Option<Shared<JadxCLIArgs>> = jadx_cli_args::process_args_string_arr_t_jadx_config_adapter(
			args,
			Shared::new(JadxCLIArgs::new()),
			Some(&mut config_adapter),
		);
		let Some(cli_args) = cli_args else {
			return Ok(0);
		};
		let mut jadx_args: JadxArgs = build_args(&cli_args.get_ref());
		if let Some(args_mod) = args_mod {
			args_mod(&mut jadx_args);
		}
		Ok(run_save(jadx_args, &cli_args.get_ref(), exiting))
	});
	match r {
		Ok(v) => v,
		Err(e) if e.is_instance_of(&JADX_ARGS_VALIDATE_EXCEPTION) => {
			tracing::error!(
				"Incorrect arguments: {}",
				e.get_message().map(|m| m.to_string()).unwrap_or_else(|| "null".to_string())
			);
			1
		}
		Err(e) => {
			// JAVA: catch (Throwable e) { LOG.error("Process error:", e); } -- logback prints the
			// message, then the throwable's stack trace on the next line.
			tracing::error!("Process error:\n{}", e);
			1
		}
	}
}

/// Java `private static JadxArgs buildArgs(JadxCLIArgs cliArgs)`.
fn build_args(cli_args: &JadxCLIArgs) -> JadxArgs {
	let mut jadx_args: JadxArgs = cli_args.to_jadx_args();
	jadx_args.set_code_cache(Shared::new(NoOpCodeCache::new()).upcast(|a| a as _));
	jadx_args.set_usage_info_cache(Shared::new(EmptyUsageInfoCache::new()).upcast(|a| a as _));
	// JAVA: new JadxExternalPluginsLoader() (jadx-plugins-tools, out of scope): classpath plugins
	// only, via JadxBasePluginLoader (DIVERGENCES.md).
	jadx_args.set_plugin_loader(Shared::new(JadxBasePluginLoader::new()).upcast(|a| a as _));
	jadx_args.set_files_getter(Shared::new(JadxFilesGetter::instance()).upcast(|a| a as _));
	init_code_writer_provider(&mut jadx_args);
	jadx_app_common::apply_env_vars(&mut jadx_args);
	jadx_args
}

/// Java `private static int runSave(JadxArgs jadxArgs, JadxCLIArgs cliArgs)`.
fn run_save(jadx_args: JadxArgs, cli_args: &JadxCLIArgs, exiting: bool) -> i32 {
	// JAVA: try (JadxDecompiler jadx = new JadxDecompiler(jadxArgs)) { ... }
	let jadx = JadxDecompiler::new_jadx_args(jadx_args);
	let r: Result<i32, JavaThrowable> = java_try(|| {
		jadx.get().load();
		if check_for_errors(&mut jadx.get()) {
			return Ok(2);
		}
		write_call_graph(&jadx.get_ref(), cli_args);
		if !single_class_mode::process(&mut jadx.get(), cli_args) {
			save(&jadx);
		}
		let errors_count: i32 = jadx.get_ref().get_errors_count();
		if errors_count != 0 {
			jadx.get_ref().print_errors_report();
			tracing::error!("finished with errors, count: {}", errors_count);
			return Ok(3);
		}
		tracing::info!("done");
		Ok(0)
	});
	// try-with-resources: close runs on both normal and exceptional exit. When `main` exits the
	// process next, the decompiled tree is leaked instead of dropped (PORTING.md 24 C3).
	if exiting {
		jadx.get().close_for_exit();
	} else {
		jadx.get().close();
	}
	match r {
		Ok(v) => v,
		// runSave declares no checked exceptions: anything caught here is unchecked.
		Err(e) => throw(e),
	}
}

/// Java `private static void initCodeWriterProvider(JadxArgs jadxArgs)`.
fn init_code_writer_provider(jadx_args: &mut JadxArgs) {
	match jadx_args.get_output_format() {
		OutputFormatEnum::JAVA => {
			// JAVA: SimpleCodeWriter::new
			jadx_args.set_code_writer_provider(Box::new(|args: &JadxArgs| -> Shared<dyn ICodeWriter> {
				Shared::new(SimpleCodeWriter::new_jadx_args(args)).upcast(|a| a as _)
			}));
		}
		OutputFormatEnum::JSON => {
			// needed for code offsets and source lines
			// JAVA: AnnotatedCodeWriter::new
			jadx_args.set_code_writer_provider(Box::new(|args: &JadxArgs| -> Shared<dyn ICodeWriter> {
				Shared::new(AnnotatedCodeWriter::new(args)).upcast(|a| a as _)
			}));
		}
	}
}

/// Java `private static boolean checkForErrors(JadxDecompiler jadx)`.
fn check_for_errors(jadx: &mut JadxDecompiler) -> bool {
	if jadx.get_root().get_classes().is_empty() {
		if jadx.get_args().is_skip_resources() {
			tracing::error!("Load failed! No classes for decompile!");
			return true;
		}
		if !jadx.get_args().is_skip_sources() {
			tracing::warn!("No classes to decompile; decoding resources only");
			jadx.get_args_mut().set_skip_sources(true);
		}
	}
	let errors_count: i32 = jadx.get_errors_count();
	if errors_count > 0 {
		tracing::error!("Loading finished with errors! Count: {}", errors_count);
		// continue processing
	}
	false
}

/// Java lambda `(done, total) -> { ... }` passed to `jadx.save(500, ...)` in `save`.
struct SaveProgressListener;

impl ProgressListener for SaveProgressListener {
	fn progress(&self, done: i64, total: i64) {
		let progress: i32 = (done as f64 * 100.0 / total as f64) as i32;
		print!("INFO  - progress: {} of {} ({}%)\r", done, total, progress);
		let _ = std::io::stdout().flush();
	}
}

/// Java `private static void save(JadxDecompiler jadx)`.
///
/// Not Java (PORTING.md 27): the batch save generates each class exactly once (NoOp code cache)
/// and nothing here asks for code afterwards, so the K2 body drop is enabled for it
/// (`jadx_core::ir::body_drop`) and disabled again after it, even when it throws.
fn save(jadx: &Shared<JadxDecompiler>) {
	jadx.get().get_root_mut().set_drop_completed_bodies(true);
	let r = java_try(|| {
		if log_helper::get_log_level() == Some(LogLevelEnum::QUIET) {
			JadxDecompiler::save(jadx);
		} else {
			tracing::info!("processing ...");
			JadxDecompiler::save_int_progress_listener(jadx, 500, &SaveProgressListener);
			// dumb line clear :)
			print!("                                                             \r");
			let _ = std::io::stdout().flush();
		}
		Ok(())
	});
	jadx.get().get_root_mut().set_drop_completed_bodies(false);
	jadx_core::ir::body_drop::report();
	if let Err(e) = r {
		throw(e);
	}
}

/// Java `private static void writeCallGraph(JadxDecompiler jadx, JadxCLIArgs cliArgs)`.
fn write_call_graph(jadx: &JadxDecompiler, cli_args: &JadxCLIArgs) {
	let mode: Option<CallGraphSaveMode> = cli_args.call_graph_save_mode;
	// JAVA: if (mode == null || mode == JadxCLIArgs.CallGraphSaveMode.NONE) return;
	let mode: CallGraphSaveMode = match mode {
		None | Some(CallGraphSaveMode::NONE) => return,
		Some(m) => m,
	};
	let out_path: PathBuf = jadx.get_args().get_out_dir().expect("NPE: JadxArgs.outDir").to_path();
	let call_graph: Box<dyn ICallGraph> = jadx_call_graph::builder(jadx).resolved_only(true).build();
	let cg_path: PathBuf;
	match mode {
		CallGraphSaveMode::JSON => {
			cg_path = out_path.resolve(&JStr::from("callgraph.json"));
			call_graph.write_json(jadx.get_root(), &cg_path);
		}
		CallGraphSaveMode::DOT => {
			cg_path = out_path.resolve(&JStr::from("callgraph.dot"));
			call_graph.write_dot(jadx.get_root(), &cg_path);
		}
		_ => {
			throw(JavaThrowable::new(
				&JADX_RUNTIME_EXCEPTION,
				format!("Unexpected call graph save mode: {}", mode.name()),
			));
		}
	}
	tracing::info!("Call graph saved: {}", cg_path.to_absolute_path().to_jstring());
}
