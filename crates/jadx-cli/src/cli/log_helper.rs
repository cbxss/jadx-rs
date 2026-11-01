// Ported from jadx-cli/src/main/java/jadx/cli/LogHelper.java
//!
//! slf4j `LOG` calls are `tracing` macros (PORTING.md). logback's `ch.qos.logback.classic.Level`
//! is `tracing::level_filters::LevelFilter` (same constants: OFF, ERROR, WARN, INFO, DEBUG).
//! Changing a logger's level at runtime (logback `Logger.setLevel`) needs a logging backend that
//! the shared core does not provide yet, so those bodies are `todo!`.
//! `Class<?>` logger keys are the Java fully-qualified class name (the logback logger name).

use std::sync::Mutex;

use jadx_java::java::exceptions::{java_try, EXCEPTION};
use jadx_java::java::util::JavaEnum;
use jadx_java::java::JStr;
use tracing::level_filters::LevelFilter;

use crate::cli::jadx_cli_args::JadxCLIArgs;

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
		args.log_level = LogLevelEnum::QUIET;
	} else if args.verbose {
		args.log_level = LogLevelEnum::DEBUG;
	}
	Some(args.log_level)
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
	set_level_for_class("jadx.cli.JadxCLI", LevelFilter::INFO);
	set_level_for_class("jadx.api.JadxDecompiler", LevelFilter::INFO);
	set_level_for_class("jadx.cli.SingleClassMode", LevelFilter::INFO);

	// show warnings and errors from input plugins
	set_level_for_package(&JStr::from("jadx.plugins.input"), LevelFilter::WARN);
}

fn apply_log_level(log_level: LogLevelEnum) {
	let _level = log_level.get_level();
	todo!("LogHelper.java:82: ((Logger) LoggerFactory.getLogger(ROOT_LOGGER_NAME)).setLevel(..) needs a runtime-reloadable logging backend (logback root logger)")
}

pub fn get_log_level() -> Option<LogLevelEnum> {
	log_level_value()
}

/// `setLevelForClass(Class<?> cls, Level level)`: `cls` is the Java fully-qualified class name.
pub fn set_level_for_class(cls: &str, level: Level) {
	let _ = (cls, level);
	todo!("LogHelper.java:91: ((Logger) LoggerFactory.getLogger(cls)).setLevel(level) needs a runtime-reloadable per-logger logging backend")
}

pub fn set_level_for_package(pkg_name: &JStr, level: Level) {
	let _ = (pkg_name, level);
	todo!("LogHelper.java:95: ((Logger) LoggerFactory.getLogger(pkgName)).setLevel(level) needs a runtime-reloadable per-logger logging backend")
}

/// Try to detect if user provide custom logback config via -Dlogback.configurationFile=
fn is_custom_log_config() -> bool {
	match java_try(|| {
		let logback_config: Option<JStr> = todo!(
			"LogHelper.java:103: System.getProperty(\"logback.configurationFile\") needs crate::java::<System>: JVM system properties"
		);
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
