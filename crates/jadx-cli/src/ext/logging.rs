//! logback stand-in for the CLI (PORTING.md "External libraries": `jadx_cli::ext::logging`).
//!
//! A minimal `tracing` subscriber with per-target levels that can change at runtime, like
//! logback's `Logger.setLevel`: a logger is a `tracing` target (a Rust module path, PORTING.md:
//! target = `module_path!()`), the root logger is `""`, and an event's effective level is the one
//! of its nearest configured ancestor (`a::b` is an ancestor of `a::b::c`). The initial
//! configuration is jadx-cli's `logback.xml`: root level `INFO`, one console appender writing
//! `%-5level - %msg%n` to stdout.

use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::{Once, RwLock};

use tracing::field::{Field, Visit};
use tracing::level_filters::LevelFilter;
use tracing::span::{Attributes, Id, Record};
use tracing::subscriber::Interest;
use tracing::{Event, Metadata, Subscriber};

/// Root logger name (`Logger.ROOT_LOGGER_NAME`).
pub const ROOT: &str = "";

/// Configured logger levels; the root (`""`) starts at `INFO` (logback.xml `<root level="INFO">`).
static LEVELS: RwLock<Vec<(&'static str, LevelFilter)>> = RwLock::new(Vec::new());

static INIT: Once = Once::new();

/// `((Logger) LoggerFactory.getLogger(target)).setLevel(level)`; `ROOT` for the root logger.
pub fn set_level_for_target(target: &'static str, level: LevelFilter) {
	init();
	{
		let mut levels = LEVELS.write().unwrap();
		if let Some(entry) = levels.iter_mut().find(|(t, _)| *t == target) {
			entry.1 = level;
		} else {
			levels.push((target, level));
		}
	}
	// like logback's per-logger cached effective level: recompute the global max level
	// (`max_level_hint`) so disabled callsites are filtered without reaching `enabled`
	tracing::callsite::rebuild_interest_cache();
}

/// The effective level of a target: its own level, or the nearest configured ancestor's.
fn effective_level(target: &str) -> LevelFilter {
	let levels = LEVELS.read().unwrap();
	let mut best: Option<(&str, LevelFilter)> = None;
	for &(t, level) in levels.iter() {
		let matches = t.is_empty()
			|| target == t
			|| (target.len() > t.len() && target.starts_with(t) && target[t.len()..].starts_with("::"));
		if matches && best.is_none_or(|(b, _)| t.len() > b.len()) {
			best = Some((t, level));
		}
	}
	best.map(|(_, l)| l).unwrap_or(LevelFilter::INFO)
}

/// Install the subscriber (logback's automatic configuration on first use). Idempotent.
pub fn init() {
	INIT.call_once(|| {
		{
			let mut levels = LEVELS.write().unwrap();
			if !levels.iter().any(|(t, _)| t.is_empty()) {
				levels.push((ROOT, LevelFilter::INFO));
			}
		}
		// Another subscriber may already be installed (e.g. a test harness): keep it.
		let _ = tracing::subscriber::set_global_default(ConsoleLogger);
	});
}

/// Console appender with pattern `%-5level - %msg%n`.
struct ConsoleLogger;

/// Collects an event's message (`message` field), any other fields as ` name=value`, and the
/// `error` field (slf4j's trailing `Throwable` argument) separately: logback prints the throwable
/// on the line(s) after the message.
struct MessageVisitor {
	message: String,
	extra: String,
	error: String,
}

impl Visit for MessageVisitor {
	fn record_str(&mut self, field: &Field, value: &str) {
		match field.name() {
			"message" => self.message.push_str(value),
			"error" => self.error.push_str(value),
			name => {
				let _ = write!(self.extra, " {}={}", name, value);
			}
		}
	}

	fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
		match field.name() {
			"message" => {
				let _ = write!(self.message, "{:?}", value);
			}
			"error" => {
				let _ = write!(self.error, "{:?}", value);
			}
			name => {
				let _ = write!(self.extra, " {}={:?}", name, value);
			}
		}
	}
}

impl Subscriber for ConsoleLogger {
	fn register_callsite(&self, _metadata: &'static Metadata<'static>) -> Interest {
		// levels change at runtime: ask `enabled` every time
		Interest::sometimes()
	}

	fn enabled(&self, metadata: &Metadata<'_>) -> bool {
		*metadata.level() <= effective_level(metadata.target())
	}

	fn max_level_hint(&self) -> Option<LevelFilter> {
		// the most verbose configured level; `set_level_for_target` rebuilds the interest cache
		let levels = LEVELS.read().unwrap();
		Some(levels.iter().map(|&(_, l)| l).max().unwrap_or(LevelFilter::INFO))
	}

	fn new_span(&self, _span: &Attributes<'_>) -> Id {
		Id::from_u64(1)
	}

	fn record(&self, _span: &Id, _values: &Record<'_>) {}

	fn record_follows_from(&self, _span: &Id, _follows: &Id) {}

	fn event(&self, event: &Event<'_>) {
		let mut visitor = MessageVisitor { message: String::new(), extra: String::new(), error: String::new() };
		event.record(&mut visitor);
		let level = event.metadata().level().as_str();
		// slf4j always has a message: with none, don't lead with the fields' separator space
		let extra = if visitor.message.is_empty() { visitor.extra.trim_start() } else { visitor.extra.as_str() };
		let stdout = std::io::stdout();
		let mut out = stdout.lock();
		let _ = writeln!(out, "{:<5} - {}{}", level, visitor.message, extra);
		if !visitor.error.is_empty() {
			// `%msg%n` then logback's implicit throwable converter on the following line(s)
			let _ = writeln!(out, "{}", visitor.error);
		}
	}

	fn enter(&self, _span: &Id) {}

	fn exit(&self, _span: &Id) {}
}
