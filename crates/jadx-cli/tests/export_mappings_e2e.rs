//! End-to-end check of `MappingExporter` (jadx-rename-mappings) against Java jadx.
//!
//! `MappingExporter` has no CLI entry point (only jadx-gui calls it), so this harness mirrors a
//! small Java driver: load `<input>` with the plugin set of jadx-cli (rename-mappings included),
//! an optional `--mappings-path` file and a `JadxCodeData` built from `<spec>` (one entry per line,
//! `kind|refType|declCls|shortId|codeRefType|index|text`, `kind` = `rename` or `comment`), then
//! export the mappings in every `MappingFormat` into `<outDir>/<FORMAT>[.<ext>]`. Diff the result
//! against the Java driver's output with `diff -r`.
//!
//! Run (ignored by default):
//! `JADX_RS_EXPORT_E2E='<input>|<mappings or ->|<spec or ->|<outDir>' cargo test -p jadx-cli
//! --test export_mappings_e2e -- --ignored --nocapture`

use std::path::{Path, PathBuf};

use jadx_core::api::data::code_ref_type::CodeRefType;
use jadx_core::api::data::i_code_comment::ICodeComment;
use jadx_core::api::data::i_code_rename::ICodeRename;
use jadx_core::api::data::i_java_code_ref::IJavaCodeRef;
use jadx_core::api::data::i_java_node_ref::RefType;
use jadx_core::api::data::impl_::jadx_code_comment::JadxCodeComment;
use jadx_core::api::data::impl_::jadx_code_data::JadxCodeData;
use jadx_core::api::data::impl_::jadx_code_ref::JadxCodeRef;
use jadx_core::api::data::impl_::jadx_code_rename::JadxCodeRename;
use jadx_core::api::data::impl_::jadx_node_ref::JadxNodeRef;
use jadx_core::api::i_code_writer::ICodeWriter;
use jadx_core::api::impl_::annotated_code_writer::AnnotatedCodeWriter;
use jadx_core::api::impl_::in_memory_code_cache::InMemoryCodeCache;
use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::api::jadx_decompiler::JadxDecompiler;
use jadx_core::api::plugins::loader::jadx_base_plugin_loader::JadxBasePluginLoader;
use jadx_java::java::file::File;
use jadx_java::java::util::JavaEnum;
use jadx_java::java::{JList, JStr};
use jadx_java::shared::Shared;
use jadx_rename_mappings::ext::mapping_io::format::mapping_format::MappingFormat;
use jadx_rename_mappings::plugins::mappings::save::mapping_exporter::MappingExporter;

fn register_plugins() {
	// jadx-cli/build.gradle.kts runtimeOnly order, as main.rs
	jadx_dex_input::register_services();
	jadx_java_input::register_services();
	jadx_rename_mappings::register_services();
	jadx_kotlin_metadata::register_services();
	jadx_kotlin_source_debug_extension::register_services();
	jadx_xapk_input::register_services();
	jadx_aab_input::register_services();
	jadx_apkm_input::register_services();
	jadx_apks_input::register_services();
}

fn build_code_data(spec: &Path) -> JadxCodeData {
	let mut comments: Vec<Shared<dyn ICodeComment>> = Vec::new();
	let mut renames: Vec<Shared<dyn ICodeRename>> = Vec::new();
	for line in std::fs::read_to_string(spec).expect("read spec").lines() {
		if line.trim().is_empty() || line.starts_with('#') {
			continue;
		}
		let f: Vec<&str> = line.split('|').collect();
		let ref_type = *RefType::VALUES.iter().find(|t| t.name() == f[1]).expect("bad ref type");
		let short_id = if f[3] == "null" { None } else { Some(JStr::from(f[3])) };
		let node_ref = JadxNodeRef::new_ref_type_string_string(ref_type, JStr::from(f[2]), short_id);
		let code_ref: Option<Box<dyn IJavaCodeRef>> = if f[4] == "null" {
			None
		} else {
			let t = *CodeRefType::VALUES.iter().find(|t| t.name() == f[4]).expect("bad code ref type");
			Some(Box::new(JadxCodeRef::new_code_ref_type_int(t, f[5].parse().expect("bad index"))))
		};
		if f[0] == "comment" {
			let c = JadxCodeComment::new_i_java_node_ref_i_java_code_ref_string(Box::new(node_ref), code_ref, JStr::from(f[6]));
			comments.push(Shared::new(c).upcast(|a| a as _));
		} else {
			let r = JadxCodeRename::new_i_java_node_ref_i_java_code_ref_string(Box::new(node_ref), code_ref, JStr::from(f[6]));
			renames.push(Shared::new(r).upcast(|a| a as _));
		}
	}
	let mut cd = JadxCodeData::new();
	cd.set_comments(JList::from(comments));
	cd.set_renames(JList::from(renames));
	cd
}

#[test]
#[ignore = "end-to-end harness: set JADX_RS_EXPORT_E2E"]
fn export_mappings_e2e() {
	let Ok(spec) = std::env::var("JADX_RS_EXPORT_E2E") else {
		eprintln!("JADX_RS_EXPORT_E2E not set, skipping");
		return;
	};
	let a: Vec<&str> = spec.split('|').collect();
	jadx_cli::ext::logging::init();
	register_plugins();
	let mut args = JadxArgs::new();
	args.get_input_files_mut().add(File::new(&JStr::from(a[0])));
	if a[1] != "-" {
		args.set_user_renames_mappings_path(Some(PathBuf::from(a[1])));
	}
	args.set_plugin_loader(Shared::new(JadxBasePluginLoader::new()).upcast(|a| a as _));
	args.set_skip_resources(true);
	args.set_threads_count(1);
	// Java JadxArgs defaults (the Java driver keeps them)
	args.set_code_cache(Shared::new(InMemoryCodeCache::new()).upcast(|a| a as _));
	args.set_code_writer_provider(Box::new(|a: &JadxArgs| -> Shared<dyn ICodeWriter> {
		Shared::new(AnnotatedCodeWriter::new(a)).upcast(|w| w as _)
	}));
	let cd: Shared<JadxCodeData> = Shared::new(if a[2] == "-" { JadxCodeData::new() } else { build_code_data(Path::new(a[2])) });
	args.set_code_data(Some(cd.clone().upcast(|a| a as _)));
	let jadx = JadxDecompiler::new_jadx_args(args);
	jadx.get().load();
	let mut d = jadx.get();
	let root = d.get_root_mut();
	for &fmt in MappingFormat::values() {
		let name = match fmt.file_ext() {
			Some(ext) if fmt.has_single_file() => format!("{}.{}", fmt.name(), ext),
			_ => fmt.name().to_string(),
		};
		let path = Path::new(a[3]).join(name);
		let exporter = MappingExporter::new(root);
		exporter.export_mappings(root, &path, &cd.get_ref(), fmt);
	}
}
