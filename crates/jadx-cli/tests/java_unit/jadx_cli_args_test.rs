//! Port of jadx-cli/src/test/java/jadx/cli/JadxCLIArgsTest.java

use jadx_cli::cli::j_commander_wrapper::JCommanderWrapper;
use jadx_cli::cli::jadx_cli_args::JadxCLIArgs;
use jadx_core::core::utils::utils::new_const_string_map;
use jadx_java::java::util::HashMap;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

fn s(v: &str) -> JStr {
	JStr::from(v)
}

/// Java `newConstStringMap(String...)`.
fn const_map(params: &[&str]) -> HashMap<JStr, JStr> {
	let params: Vec<JStr> = params.iter().map(|p| s(p)).collect();
	new_const_string_map(&params)
}

/// AssertJ `assertThat(map).isEqualTo(expected)`: Java `Map.equals` (same size, same entries).
fn assert_map_eq(actual: &HashMap<JStr, JStr>, expected: &HashMap<JStr, JStr>) {
	let mut a: Vec<(String, String)> = actual.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
	let mut e: Vec<(String, String)> = expected.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
	a.sort();
	e.sort();
	assert_eq!(a, e);
}

/// Java: JadxCLIArgsTest#testInvertedBooleanOption
#[test]
fn test_inverted_boolean_option() {
	assert!(!parse(&["--no-replace-consts"]).is_replace_consts());
	assert!(parse(&[""]).is_replace_consts());
}

/// Java: JadxCLIArgsTest#testEscapeUnicodeOption
#[test]
fn test_escape_unicode_option() {
	assert!(parse(&["--escape-unicode"]).is_escape_unicode());
	assert!(!parse(&[""]).is_escape_unicode());
}

/// Java: JadxCLIArgsTest#testSrcOption
#[test]
fn test_src_option() {
	assert!(parse(&["--no-src"]).is_skip_sources());
	assert!(parse(&["-s"]).is_skip_sources());
	assert!(!parse(&[""]).is_skip_sources());
}

/// Java: JadxCLIArgsTest#testOptionsOverride
#[test]
fn test_options_override() {
	assert!(!override_args(JadxCLIArgs::new(), &["--no-imports"]).is_use_imports());
	assert!(!override_args(JadxCLIArgs::new(), &["--no-debug-info"]).is_debug_info());
	assert!(override_args(JadxCLIArgs::new(), &[""]).is_use_imports());

	let mut args = JadxCLIArgs::new();
	args.use_imports = false;
	let mut args = override_args(args, &["--no-imports"]);
	assert!(!args.is_use_imports());
	args.debug_info = false;
	let args = override_args(args, &["--no-debug-info"]);
	assert!(!args.is_debug_info());

	let mut args = JadxCLIArgs::new();
	args.use_imports = false;
	assert!(!override_args(args, &[""]).is_use_imports());
}

/// Java: JadxCLIArgsTest#testPluginOptionsOverride
#[test]
fn test_plugin_options_override() {
	// add key to empty base map
	check_plugin_options_merge(HashMap::new(), "-Poption=otherValue", const_map(&["option", "otherValue"]));

	// override one key
	check_plugin_options_merge(
		const_map(&["option", "value"]),
		"-Poption=otherValue",
		const_map(&["option", "otherValue"]),
	);

	// merge different keys
	let mut singleton = HashMap::new();
	singleton.insert(s("option1"), s("value1"));
	check_plugin_options_merge(
		singleton,
		"-Poption2=otherValue2",
		const_map(&["option1", "value1", "option2", "otherValue2"]),
	);

	// merge and override
	check_plugin_options_merge(
		const_map(&["option1", "value1", "option2", "value2"]),
		"-Poption2=otherValue2",
		const_map(&["option1", "value1", "option2", "otherValue2"]),
	);
}

fn check_plugin_options_merge(base_map: HashMap<JStr, JStr>, provided_args: &str, expected_map: HashMap<JStr, JStr>) {
	let mut args = JadxCLIArgs::new();
	args.plugin_options = base_map;
	let result = override_args(args, &[provided_args]);
	assert_map_eq(result.get_plugin_options(), &expected_map);
}

fn to_jstrs(args: &[&str]) -> Vec<JStr> {
	args.iter().map(|a| s(a)).collect()
}

fn parse(args: &[&str]) -> JadxCLIArgs {
	parse_with(JadxCLIArgs::new(), args)
}

fn parse_with(mut jadx_args: JadxCLIArgs, args: &[&str]) -> JadxCLIArgs {
	let res = jadx_args.process_args_string_arr(&to_jstrs(args));
	check(jadx_args, res)
}

fn override_args(mut jadx_args: JadxCLIArgs, args: &[&str]) -> JadxCLIArgs {
	let res = override_provided(&mut jadx_args, &to_jstrs(args));
	check(jadx_args, res)
}

fn override_provided(jadx_args: &mut JadxCLIArgs, args: &[JStr]) -> bool {
	let mut jcw = JCommanderWrapper::new(Shared::new(JadxCLIArgs::new()));
	if !jcw.parse(args) {
		return false;
	}
	jcw.override_provided(jadx_args);
	jadx_args.process(&mut jcw)
}

fn check(jadx_args: JadxCLIArgs, res: bool) -> JadxCLIArgs {
	assert!(res);
	// Java: LOG.info("Jadx args: {}", jadxArgs.toJadxArgs());
	let _ = jadx_args.to_jadx_args();
	jadx_args
}
