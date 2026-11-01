//! jadx-rs only (no Java counterpart): hidden `--test-args <file>` option used by the Java test
//! bridge (tools/test-bridge). The file holds `arg.<JadxArgs field>=<value>` lines, as written by
//! the patched `IntegrationTest` (same format as tests/inputs/*/meta.txt; values may use `\n`, `\t`,
//! `\\` escapes). Each known field is applied to the CLI-built `JadxArgs` after normal option
//! processing, so tests run with their exact `JadxArgs`, including fields without a CLI flag
//! (runDebugChecks, disabledPasses, inlineMethods, ...). Unknown fields, object-valued fields
//! (`<...>`), `null`, and file/IO fields (inputFiles, outDir*) are ignored.

use jadx_core::api::args::integer_format::IntegerFormat;
use jadx_core::api::args::resource_name_source::ResourceNameSource;
use jadx_core::api::args::use_source_name_as_class_name_alias::UseSourceNameAsClassNameAlias;
use jadx_core::api::args::user_renames_mappings_mode::UserRenamesMappingsMode;
use jadx_core::api::comments_level::CommentsLevel;
use jadx_core::api::decompilation_mode::DecompilationMode;
use jadx_core::api::jadx_args::{JadxArgs, OutputFormatEnum, RenameEnum, UseKotlinMethodsForVarNames};
use jadx_java::java::util::{EnumSet, HashMap};
use jadx_java::java::{JList, JStr};

/// Removes `--test-args <file>` from `args`, returning the parsed `(field, value)` pairs.
pub fn extract(args: &mut Vec<JStr>) -> Option<Vec<(String, String)>> {
	let pos = args.iter().position(|a| a == "--test-args")?;
	if pos + 1 >= args.len() {
		eprintln!("--test-args requires a file argument");
		std::process::exit(1);
	}
	let file = args.remove(pos + 1).to_string();
	args.remove(pos);
	let text = match std::fs::read_to_string(&file) {
		Ok(t) => t,
		Err(e) => {
			eprintln!("--test-args: can't read {file}: {e}");
			std::process::exit(1);
		}
	};
	let mut out = Vec::new();
	for line in text.lines() {
		let Some(rest) = line.strip_prefix("arg.") else { continue };
		let Some((k, v)) = rest.split_once('=') else { continue };
		out.push((k.to_string(), unescape(v)));
	}
	Some(out)
}

fn unescape(s: &str) -> String {
	let mut r = String::with_capacity(s.len());
	let mut it = s.chars();
	while let Some(c) = it.next() {
		if c != '\\' {
			r.push(c);
			continue;
		}
		match it.next() {
			Some('n') => r.push('\n'),
			Some('r') => r.push('\r'),
			Some('t') => r.push('\t'),
			Some(o) => r.push(o),
			None => r.push('\\'),
		}
	}
	r
}

/// `[a, b, c]` -> `["a", "b", "c"]`.
fn list(v: &str) -> Vec<String> {
	let inner = v.trim().trim_start_matches('[').trim_end_matches(']');
	inner.split(", ").map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}

/// Applies the parsed fields onto `args`.
pub fn apply(fields: &[(String, String)], args: &mut JadxArgs) {
	for (k, v) in fields {
		if v == "null" || (v.starts_with('<') && v.ends_with('>')) {
			continue;
		}
		let b = || v == "true";
		let i = || v.parse::<i32>().unwrap_or_else(|_| panic!("--test-args: bad int {k}={v}"));
		let e = || JStr::from(v.as_str());
		match k.as_str() {
			"threadsCount" => args.set_threads_count(i()),
			"cfgOutput" => args.set_cfg_output(b()),
			"rawCFGOutput" => args.set_raw_cfg_output(b()),
			"showInconsistentCode" => args.set_show_inconsistent_code(b()),
			"useImports" => args.set_use_imports(b()),
			"debugInfo" => args.set_debug_info(b()),
			"insertDebugLines" => args.set_insert_debug_lines(b()),
			"extractFinally" => args.set_extract_finally(b()),
			"inlineAnonymousClasses" => args.set_inline_anonymous_classes(b()),
			"inlineMethods" => args.set_inline_methods(b()),
			"allowInlineKotlinLambda" => args.set_allow_inline_kotlin_lambda(b()),
			"moveInnerClasses" => args.set_move_inner_classes(b()),
			"skipResources" => args.set_skip_resources(b()),
			"skipSources" => args.set_skip_sources(b()),
			"useHeadersForDetectResourceExtensions" => args.set_use_headers_for_detect_resource_extensions(b()),
			"includeDependencies" => args.set_include_dependencies(b()),
			"userRenamesMappingsMode" => args.set_user_renames_mappings_mode(UserRenamesMappingsMode::value_of(e())),
			"deobfuscationOn" => args.set_deobfuscation_on(b()),
			"useSourceNameAsClassNameAlias" => {
				args.set_use_source_name_as_class_name_alias(UseSourceNameAsClassNameAlias::value_of(e()))
			}
			"sourceNameRepeatLimit" => args.set_source_name_repeat_limit(i()),
			// generatedRenamesMappingFileMode: the bridge never reads/writes a mapping file
			"resourceNameSource" => args.set_resource_name_source(ResourceNameSource::value_of(e())),
			"deobfuscationMinLength" => args.set_deobfuscation_min_length(i()),
			"deobfuscationMaxLength" => args.set_deobfuscation_max_length(i()),
			"deobfuscationWhitelist" => {
				args.set_deobfuscation_whitelist(JList::from(list(v).into_iter().map(JStr::from).collect::<Vec<_>>()))
			}
			"escapeUnicode" => args.set_escape_unicode(b()),
			"replaceConsts" => args.set_replace_consts(b()),
			"respectBytecodeAccModifiers" => args.set_respect_bytecode_acc_modifiers(b()),
			"restoreSwitchOverString" => args.set_restore_switch_over_string(b()),
			"skipXmlPrettyPrint" => args.set_skip_xml_pretty_print(b()),
			"fsCaseSensitive" => args.set_fs_case_sensitive(b()),
			"renameFlags" => {
				let mut set = EnumSet::none_of();
				for f in list(v) {
					set.add(RenameEnum::value_of(JStr::from(f.as_str())));
				}
				args.set_rename_flags(set);
			}
			"outputFormat" => args.set_output_format(OutputFormatEnum::value_of(e())),
			"decompilationMode" => args.set_decompilation_mode(DecompilationMode::value_of(e())),
			"codeNewLineStr" => args.set_code_new_line_str(e()),
			"codeIndentStr" => args.set_code_indent_str(e()),
			"commentsLevel" => args.set_comments_level(CommentsLevel::value_of(e())),
			"integerFormat" => args.set_integer_format(IntegerFormat::value_of(e())),
			"typeUpdatesLimitCount" => args.set_type_updates_limit_count(i()),
			"useKotlinMethodsForVarNames" => {
				args.set_use_kotlin_methods_for_var_names(UseKotlinMethodsForVarNames::value_of(e()))
			}
			"skipFilesSave" => args.set_skip_files_save(b()),
			"runDebugChecks" => args.set_run_debug_checks(b()),
			"disabledPasses" => {
				let passes = args.get_disabled_passes_mut();
				for p in list(v) {
					passes.add(JStr::from(p.as_str()));
				}
			}
			"pluginOptions" => {
				let inner = v.trim().trim_start_matches('{').trim_end_matches('}');
				let mut map = HashMap::new();
				for kv in inner.split(", ").filter(|s| !s.is_empty()) {
					if let Some((pk, pv)) = kv.split_once('=') {
						// java-convert.* only affects Java's class->DEX conversion; the bridge passes DEX
						if pk.starts_with("java-convert.") {
							continue;
						}
						map.insert(JStr::from(pk), JStr::from(pv));
					}
				}
				args.set_plugin_options(map);
			}
			"loadJadxClsSetFile" => args.set_load_jadx_cls_set_file(b()),
			_ => {}
		}
	}
}
