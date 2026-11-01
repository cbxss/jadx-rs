// Ported from jadx-cli/src/main/java/jadx/cli/LogHelper.java
//!
//! slf4j `LOG` calls are `tracing` macros (PORTING.md). logback's `ch.qos.logback.classic.Level`
//! is `tracing::level_filters::LevelFilter` (same constants: OFF, ERROR, WARN, INFO, DEBUG).
//! Changing a logger's level at runtime (logback `Logger.setLevel`) is
//! `crate::ext::logging::set_level_for_target` (PORTING.md "External libraries"); a logger is the
//! `tracing` target of the Rust module the Java class / package is ported to (`port-map.tsv`), so
//! `Class<?>` arguments are passed as that module path.

use std::sync::Mutex;

use jadx_java::java::exceptions::{java_try, EXCEPTION};
use jadx_java::java::util::JavaEnum;
use jadx_java::java::JStr;
use tracing::level_filters::LevelFilter;

use crate::cli::jadx_cli_args::JadxCLIArgs;
use crate::ext::logging;

/// logback `Level` stand-in (see module doc).
pub type Level = LevelFilter;

#[allow(non_camel_case_types, clippy::upper_case_acronyms)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum LogLevelEnum {
	QUIET,
	PROGRESS,
	ERROR,
	WARN,
	INFO,
	DEBUG,
}

impl JavaEnum for LogLevelEnum {
	const VALUES: &'static [Self] = &[
		LogLevelEnum::QUIET,
		LogLevelEnum::PROGRESS,
		LogLevelEnum::ERROR,
		LogLevelEnum::WARN,
		LogLevelEnum::INFO,
		LogLevelEnum::DEBUG,
	];

	fn ordinal(self) -> usize {
		self as usize
	}
}

impl LogLevelEnum {
	/// Java compiler-generated `LogLevelEnum.valueOf(String)` (`Enum.valueOf`): exact constant-name
	/// lookup, no case folding; a miss throws `IllegalArgumentException` with the JDK message.
	pub fn value_of(name: JStr) -> LogLevelEnum {
		for &e in <Self as jadx_java::java::util::JavaEnum>::VALUES {
			if name == e.name() {
				return e;
			}
		}
		jadx_java::java::exceptions::throw(jadx_java::java::JavaThrowable::new(
			&jadx_java::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION,
			format!("No enum constant jadx.cli.LogHelper.LogLevelEnum.{}", name),
		))
	}

	pub fn name(self) -> &'static str {
		match self {
			LogLevelEnum::QUIET => "QUIET",
			LogLevelEnum::PROGRESS => "PROGRESS",
			LogLevelEnum::ERROR => "ERROR",
			LogLevelEnum::WARN => "WARN",
			LogLevelEnum::INFO => "INFO",
			LogLevelEnum::DEBUG => "DEBUG",
		}
	}

	pub fn get_level(self) -> Level {
		match self {
			LogLevelEnum::QUIET => LevelFilter::OFF,
			LogLevelEnum::PROGRESS => LevelFilter::OFF,
			LogLevelEnum::ERROR => LevelFilter::ERROR,
			LogLevelEnum::WARN => LevelFilter::WARN,
			LogLevelEnum::INFO => LevelFilter::INFO,
			LogLevelEnum::DEBUG => LevelFilter::DEBUG,
		}
	}
}

/// `@Nullable("For disable log level control") private static LogLevelEnum logLevelValue;`
// JAVA: static mutable state of the CLI process (no RootNode exists here).
static LOG_LEVEL_VALUE: Mutex<Option<LogLevelEnum>> = Mutex::new(None);

fn log_level_value() -> Option<LogLevelEnum> {
	*LOG_LEVEL_VALUE.lock().unwrap()
}

fn set_log_level_value(v: Option<LogLevelEnum>) {
	*LOG_LEVEL_VALUE.lock().unwrap() = v;
}

pub fn init_log_level(args: &mut JadxCLIArgs) {
	set_log_level_value(get_log_level_from_args(args));
}

fn get_log_level_from_args(args: &mut JadxCLIArgs) -> Option<LogLevelEnum> {
	if is_custom_log_config() {
		return None;
	}
	if args.quiet {
		args.log_level = Some(LogLevelEnum::QUIET);
	} else if args.verbose {
		args.log_level = Some(LogLevelEnum::DEBUG);
	}
	args.log_level
}

pub fn set_log_level(new_log_level: LogLevelEnum) {
	set_log_level_value(Some(new_log_level));
	apply_log_level(log_level_value().expect("NPE: logLevelValue"));
}

pub fn apply_log_levels() {
	let Some(level) = log_level_value() else {
		return;
	};
	apply_log_level(level);
	if log_level_value() == Some(LogLevelEnum::PROGRESS) {
		fix_for_show_progress();
	}
}

/// Show progress: change to 'INFO' for control classes
fn fix_for_show_progress() {
	// JAVA: JadxCLI.class, JadxDecompiler.class, SingleClassMode.class (port-map.tsv modules)
	set_level_for_class("jadx_cli::cli::jadx_cli", LevelFilter::INFO);
	set_level_for_class("jadx_core::api::jadx_decompiler", LevelFilter::INFO);
	set_level_for_class("jadx_cli::cli::single_class_mode", LevelFilter::INFO);

	// show warnings and errors from input plugins
	// JAVA: package "jadx.plugins.input": its only ported crate is jadx-dex-input
	// (`jadx.plugins.input.dex` -> `jadx_dex_input::plugins::input::dex`).
	set_level_for_package("jadx_dex_input::plugins::input", LevelFilter::WARN);
}

fn apply_log_level(log_level: LogLevelEnum) {
	// Logger rootLogger = (Logger) LoggerFactory.getLogger(Logger.ROOT_LOGGER_NAME);
	logging::set_level_for_target(logging::ROOT, log_level.get_level());
}

pub fn get_log_level() -> Option<LogLevelEnum> {
	log_level_value()
}

/// `setLevelForClass(Class<?> cls, Level level)`: `cls` is the logger of the class, i.e. the Rust
/// module path the class is ported to (see module doc).
pub fn set_level_for_class(cls: &'static str, level: Level) {
	logging::set_level_for_target(cls, level);
}

/// `setLevelForPackage(String pkgName, Level level)`: `pkg_name` is the Rust module path of the
/// package (see module doc).
pub fn set_level_for_package(pkg_name: &'static str, level: Level) {
	logging::set_level_for_target(pkg_name, level);
}

/// Try to detect if user provide custom logback config via -Dlogback.configurationFile=
fn is_custom_log_config() -> bool {
	match java_try(|| {
		// System.getProperty("logback.configurationFile"): always null (PORTING.md "External
		// libraries"); Java's branch is kept.
		let logback_config: Option<JStr> = None;
		let Some(logback_config) = logback_config else {
			return Ok(false);
		};
		tracing::debug!("Use custom log config: {}", logback_config);
		Ok(true)
	}) {
		Ok(v) => return v,
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			tracing::error!("Failed to detect custom log config\n{}", e);
		}
		Err(e) => return e.rethrow().unwrap_or(false),
	}
	false
}
