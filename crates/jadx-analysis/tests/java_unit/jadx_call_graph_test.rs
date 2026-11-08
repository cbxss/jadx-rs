//! Port of jadx-commons/jadx-analysis/src/test/java/jadx/analysis/callgraph/test/JadxCallGraphTest.java
//!
//! The Java test loads `samples/simple.smali` through jadx-smali-input (a `testRuntimeOnly`
//! dependency; the plugin is not ported, PORTING.md 19o). The input is the DEX assembled from that
//! file by `com.android.tools.smali.smali.Smali.assemble` 3.0.9 with `apiLevel = 27` (the
//! `smali-input.api-level` default), checked in as `tests/resources/samples/simple.smali.dex`
//! (same procedure as jadx-dex-input's `test.smali.dex`).
//!
//! `usageExample` is `@SuppressWarnings("unused")` and not a `@Test` (it reads a nonexistent
//! `input.apk`), so it is not ported.

use std::path::PathBuf;
use std::sync::Once;

use jadx_analysis::analysis::callgraph::api::i_call_graph::ICallGraph;
use jadx_analysis::analysis::callgraph::call_graph_export_dot::CallGraphExportDot;
use jadx_analysis::analysis::callgraph::call_graph_export_json::CallGraphExportJson;
use jadx_analysis::analysis::callgraph::jadx_call_graph;
use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::api::jadx_decompiler::JadxDecompiler;
use jadx_core::java::io::File;
use jadx_core::java::JStr;

fn register_test_plugins() {
	static ONCE: Once = Once::new();
	ONCE.call_once(jadx_dex_input::register_services);
}

/// Java `@TempDir Path tempDir`.
struct TempDir(PathBuf);

impl TempDir {
	fn new(name: &str) -> TempDir {
		let dir = std::env::temp_dir().join(format!("jadx-call-graph-test-{}-{}", name, std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).expect("create temp dir");
		TempDir(dir)
	}
}

impl Drop for TempDir {
	fn drop(&mut self) {
		let _ = std::fs::remove_dir_all(&self.0);
	}
}

/// Java `private File getSampleFile(String sampleName)` (`/samples/` test resources).
fn get_sample_file(sample_name: &str) -> File {
	let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/resources/samples").join(sample_name);
	assert!(path.exists(), "Sample not found: {}", sample_name);
	File::new(&JStr::from(path.to_str().expect("utf-8 path")))
}

/// Java: JadxCallGraphTest#simpleTest
#[test]
fn simple_test() {
	register_test_plugins();
	let temp_dir = TempDir::new("simple");
	let mut args = JadxArgs::new();
	args.add_input_file(get_sample_file("simple.smali.dex"));
	// JAVA: try (JadxDecompiler jadx = new JadxDecompiler(args)) { ... }
	let jadx = JadxDecompiler::new_jadx_args(args);
	jadx.get().load();
	let jadx = jadx.get_ref();
	let root = jadx.get_root();

	let call_graph: Box<dyn ICallGraph> =
		jadx_call_graph::builder(&jadx).include_packages(&JStr::from("test.pkg")).resolved_only(false).build();

	assert_eq!(call_graph.edges().len(), 1);

	for edge in call_graph.edges().iter() {
		println!(
			"Edge from {} to {}",
			edge.from().get_ref().java_to_string_root(root),
			edge.to().get_ref().java_to_string_root(root)
		);
	}

	let dot_str = CallGraphExportDot::new(jadx.get_args_handle(), &*call_graph).write_to_string(root);
	println!("dot: {}", dot_str);

	let json_str = CallGraphExportJson::new(&*call_graph).write_to_string(root);
	println!("json: {}", json_str);

	call_graph.write_dot(root, &temp_dir.0.join("test.dot"));
	call_graph.write_json(root, &temp_dir.0.join("test.json"));
}

/// Rust-only extra (no Java JUnit counterpart): the unresolved-edge path that the CLI
/// (`resolvedOnly(true)`) and `simple_test` (`includePackages("test.pkg")`) never reach.
/// `resolvedOnly(false)` with no package filter keeps `hello -> PrintStream.println`, a
/// MethodInfo-only node. Expected strings are Java's output for the same builder calls on
/// simple.smali.dex (pinned jadx-java-ref jars, `JadxCallGraph.builder(jadx).resolvedOnly(false)
/// .build()`, then `CallGraphExportDot.writeToString` / `CallGraphExportJson.writeToString`).
#[test]
fn unresolved_edges_extra() {
	register_test_plugins();
	let mut args = JadxArgs::new();
	args.add_input_file(get_sample_file("simple.smali.dex"));
	let jadx = JadxDecompiler::new_jadx_args(args);
	jadx.get().load();
	let jadx = jadx.get_ref();
	let root = jadx.get_root();

	let call_graph: Box<dyn ICallGraph> = jadx_call_graph::builder(&jadx).resolved_only(false).build();

	let edges: Vec<String> = call_graph
		.edges()
		.iter()
		.map(|edge| {
			let (from, to) = (edge.from().get_ref(), edge.to().get_ref());
			format!(
				"{} -> {} resolved={} fromRes={} toRes={}",
				from.java_to_string_root(root),
				to.java_to_string_root(root),
				edge.is_resolved(),
				from.is_resolved(),
				to.is_resolved()
			)
		})
		.collect();
	assert_eq!(
		edges,
		[
			"test.pkg.HelloWorld.main([Ljava/lang/String;)V -> test.pkg.HelloWorld.hello(Ljava/lang/String;)V resolved=true fromRes=true toRes=true",
			"test.pkg.HelloWorld.hello(Ljava/lang/String;)V -> java.io.PrintStream.println(Ljava/lang/String;)V resolved=false fromRes=true toRes=false",
		]
	);
	assert!(call_graph.edges().iter().nth(1).unwrap().to().get_ref().get_method_node().is_none());

	let dot_str = CallGraphExportDot::new(jadx.get_args_handle(), &*call_graph).write_to_string(root);
	assert_eq!(
		dot_str.to_string(),
		"digraph CallGraph {\n\
		 N1[shape=record,label=\"{test.pkg.HelloWorld.hello(Ljava\\/lang\\/String;)V}\"];\n\
		 N2[shape=record,label=\"{test.pkg.HelloWorld.main([Ljava\\/lang\\/String;)V}\"];\n\
		 N3[shape=record,label=\"{java.io.PrintStream.println(Ljava\\/lang\\/String;)V}\"];\n\
		 N2 -> N1;\n\
		 N1 -> N3;\n\
		 }"
	);

	let json_str = CallGraphExportJson::new(&*call_graph).write_to_string(root);
	assert_eq!(
		json_str.to_string(),
		concat!(
			r#"{"nodes":[{"id":1,"method":"test.pkg.HelloWorld.hello(Ljava/lang/String;)V"},"#,
			r#"{"id":2,"method":"test.pkg.HelloWorld.main([Ljava/lang/String;)V"},"#,
			r#"{"id":3,"method":"java.io.PrintStream.println(Ljava/lang/String;)V"}],"#,
			r#""edges":[{"from":2,"to":1,"resolved":true},{"from":1,"to":3,"resolved":false}]}"#
		)
	);
}
