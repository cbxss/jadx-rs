//! Port of jadx-cli/src/test/java/jadx/cli/RenameConverterTest.java

use jadx_cli::cli::jadx_cli_args::RenameConverter;
use jadx_core::api::jadx_args::RenameEnum;
use jadx_core::core::utils::exceptions::jadx_args_validate_exception::JADX_ARGS_VALIDATE_EXCEPTION;
use jadx_core::java::exceptions::java_try;
use jadx_java::java::JStr;

/// Java `@BeforeEach init()`.
fn init() -> RenameConverter {
	RenameConverter::new(JStr::from("someParam"))
}

/// Java: RenameConverterTest#all
#[test]
fn all() {
	let converter = init();
	let set = converter.convert(&JStr::from("all"));
	assert_eq!(set.len(), 3);
	assert!(set.contains(RenameEnum::CASE));
	assert!(set.contains(RenameEnum::VALID));
	assert!(set.contains(RenameEnum::PRINTABLE));
}

/// Java: RenameConverterTest#none
#[test]
fn none() {
	let converter = init();
	let set = converter.convert(&JStr::from("none"));
	assert!(set.is_empty());
}

/// Java: RenameConverterTest#wrong
#[test]
fn wrong() {
	let converter = init();
	let thrown = match java_try(|| Ok(converter.convert(&JStr::from("wrong")))) {
		Ok(_) => panic!("Expected convert() to throw, but it didn't"),
		Err(e) => e,
	};
	assert!(thrown.is_instance_of(&JADX_ARGS_VALIDATE_EXCEPTION), "unexpected exception type: {thrown}");
	assert_eq!(
		thrown.get_message().map(|m| m.to_string()),
		Some("'wrong' is unknown for parameter someParam, possible values are case, valid, printable".to_string())
	);
}
