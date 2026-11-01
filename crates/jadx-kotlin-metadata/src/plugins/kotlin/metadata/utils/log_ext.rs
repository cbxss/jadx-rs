// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/utils/LogExt.kt

// JAVA: `inline val <reified T : Any> T.LOG: Logger get() = LoggerFactory.getLogger(T::class.java)`
// has no item of its own: per PORTING.md 19m, `T.LOG` → `tracing` with target = the Rust module
// of `T`, i.e. call sites write `tracing::warn!(..)` (default target `module_path!()`) directly.

/// `inline fun <reified T : Any, R> T.runCatchingLog(msg: String? = null, block: () -> R) =
/// runCatching(block).onFailure { LOG.error(msg.orEmpty(), it) }`
///
/// Usage: `run_catching_log!(|| body)` (msg = null) or `run_catching_log!(msg, || body)` where
/// `msg: Option<JStr>`. Evaluates to `JResult<R>` (Kotlin `Result<R>`).
// JAVA: a macro, not a fn, because the reified receiver `T` selects the logger: the tracing
// target must be a constant naming the caller's module (`module_path!()` expanded at the call
// site), which a free function here could not see.
#[macro_export]
macro_rules! run_catching_log {
	($block:expr) => {
		$crate::run_catching_log!(::std::option::Option::<::jadx_java::java::JStr>::None, $block)
	};
	($msg:expr, $block:expr) => {{
		let msg: ::std::option::Option<::jadx_java::java::JStr> = $msg;
		// JAVA: `runCatching(block)` catches every Throwable → `java_try` (PORTING.md 19i);
		// Kotlin `block` is `() -> R` (no checked exceptions), so it is wrapped in `Ok`.
		let result: ::jadx_java::java::JResult<_> =
			::jadx_java::java::exceptions::java_try(|| ::std::result::Result::Ok(($block)()));
		if let ::std::result::Result::Err(e) = &result {
			// JAVA: `LOG.error(msg.orEmpty(), it)`; `orEmpty()` → "" for null.
			let text = match &msg {
				::std::option::Option::Some(m) => m.to_string(),
				::std::option::Option::None => ::std::string::String::new(),
			};
			::tracing::error!(target: module_path!(), error = %e, "{}", text);
		}
		result
	}};
}
