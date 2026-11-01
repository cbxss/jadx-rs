//! JCommander (`com.beust.jcommander`) binding, PORTING.md "External libraries":
//! `jadx_cli::ext::jcommander` + `Reflect` on the args class.
//!
//! Phase 4 status: only the type names and `ParameterException` exist, so the ported call sites
//! type-check. The parser itself (builder, `parse(&[JStr])`, parameter descriptions, usage
//! formatter) is not written yet, and `JadxCLIArgs` / the `ICommand` objects do not implement
//! `Reflect` yet; every library call in the CLI is still a `todo!` naming its Java line. None of
//! these types can be constructed until the parser exists.

use jadx_java::java::exceptions::RUNTIME_EXCEPTION;
use jadx_java::java::ThrowableClass;

/// `com.beust.jcommander.ParameterException` (unchecked).
pub static PARAMETER_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "com.beust.jcommander.ParameterException", parent: Some(&RUNTIME_EXCEPTION) };

/// `com.beust.jcommander.JCommander`.
pub struct JCommander {
	_not_constructible: (),
}

/// `com.beust.jcommander.JCommander.Builder`.
pub struct JCommanderBuilder {
	_not_constructible: (),
}

/// `com.beust.jcommander.ParameterDescription`.
pub struct ParameterDescription {
	_not_constructible: (),
}
