// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/tree/MappingTree.java
//! `public interface MappingTree extends MappingTreeView` — the mutable-tree interface, folded
//! into `MemoryMappingTree` (PORTING.md resolved question 19n).
//!
//! Its only implementor in the library is `MemoryMappingTree`, which is also the only tree jadx
//! instantiates (`VisitableMappingTree t = new MemoryMappingTree()` in `LoadMappingsPass` /
//! `MappingExporter`); jadx never names `MappingTree` itself. The interface therefore maps to an
//! alias of that type, like [`VisitableMappingTree`]:
//!
//! - the abstract mutators jadx reaches, `String setSrcNamespace(String)` and
//!   `List<String> setDstNamespaces(List<String>)`, are `MemoryMappingTree`'s inherent
//!   `set_src_namespace` / `set_dst_namespaces` (each returns the previous value; both unwind
//!   `UnsupportedOperationException` during a visitation pass — between `visitNamespaces` and
//!   `visitEnd`/`reset` — or when the name collides with the other side's namespaces, and a
//!   populated tree rejects duplicate destination names with `IllegalArgumentException`; the
//!   fixture test below pins the texts against the 0.8.0 jar);
//! - the covariant `getClasses` / `getClass` overrides and the read side of the element
//!   interfaces are [`MappingTreeView`]'s handles, whose `default` bodies are ported in
//!   `tree/mapping_tree_view.rs`.
//!
//! Not ported (unreached by jadx): the metadata accessors (`getMetadata`, `addMetadata`,
//! `removeMetadata`), `addClass` / `removeClass`, the `default` helpers `getClass(String, int)`,
//! `getField(String, String, String[, int])`, `getMethod(String, String, String[, int])`,
//! `propagateOuterClassNames`, the nested element interfaces' mutators (`ElementMapping.
//! setDstName` / `setComment`, `MemberMapping.setSrcDesc`, `ClassMapping.addField` / `removeField`
//! / `addMethod` / `removeMethod`, `MethodMapping.addArg` / `removeArg` / `addVar` / `removeVar`,
//! `MethodArgMapping.setArgPosition` / `setLvIndex`, `MethodVarMapping.setLvtRowIndex` /
//! `setLvIndex`) and the `MetadataEntry` interface.
//!
//! [`VisitableMappingTree`]: crate::ext::mapping_io::tree::visitable_mapping_tree::VisitableMappingTree
//! [`MappingTreeView`]: crate::ext::mapping_io::tree::mapping_tree_view::MappingTreeView

/// `net.fabricmc.mappingio.tree.MappingTree` (= `MemoryMappingTree`, see module docs).
pub type MappingTree = crate::ext::mapping_io::tree::memory_mapping_tree::MemoryMappingTree;

#[cfg(test)]
mod tests {
	//! `testdata/mapping_tree/expected.txt` is the output of `testdata/mapping_tree/MtTest.java`
	//! run against mapping-io-0.8.0.jar (`java -cp mapping-io-0.8.0.jar MtTest.java`): the
	//! `MappingTree` mutators `setSrcNamespace` / `setDstNamespaces` on empty and populated
	//! `MemoryMappingTree`s — returned previous values, the collision / duplicate / visit-pass
	//! exceptions, and how a populated tree's destination names follow a namespace reorder,
	//! extension, truncation and replacement.
	use jadx_java::java::exceptions::java_try;
	use jadx_java::java::{JList, JResult, JStr};

	use super::MappingTree;
	use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
	use crate::ext::mapping_io::mapping_visitor::MappingVisitor;

	fn j(s: &str) -> JStr {
		JStr::from(s)
	}

	fn jl(items: &[&str]) -> JList<JStr> {
		JList::from(items.iter().map(|s| j(s)).collect::<Vec<_>>())
	}

	fn opt(s: Option<&JStr>) -> String {
		s.map_or_else(|| "null".to_string(), |s| s.to_string())
	}

	/// `List.toString`.
	fn list(l: &[JStr]) -> String {
		let items: Vec<String> = l.iter().map(|s| s.to_string()).collect();
		format!("[{}]", items.join(", "))
	}

	/// `MtTest.t`: run, catching `RuntimeException` as `"!" + e`.
	fn t(f: impl FnOnce() -> String) -> String {
		match java_try(|| Ok(f())) {
			Ok(v) => v,
			Err(e) => format!("!{}", e),
		}
	}

	/// Collects `MtTest.dump`'s class / field lines from an `accept` replay (dst names arrive only
	/// for non-null entries, so each line keeps one slot per destination namespace).
	#[derive(Default)]
	struct Dumper {
		dst_count: usize,
		lines: Vec<(String, Vec<Option<JStr>>)>,
	}

	impl Dumper {
		fn start(&mut self, prefix: String) {
			self.lines.push((prefix, vec![None; self.dst_count]));
		}
	}

	impl MappingVisitor for Dumper {
		fn visit_namespaces(&mut self, _src: &JStr, dst: &[JStr]) -> JResult<()> {
			self.dst_count = dst.len();
			Ok(())
		}
		fn visit_class(&mut self, n: &JStr) -> JResult<bool> {
			self.start(format!("class {}", n));
			Ok(true)
		}
		fn visit_field(&mut self, n: &JStr, d: Option<&JStr>) -> JResult<bool> {
			self.start(format!("  field {} {}", n, opt(d)));
			Ok(true)
		}
		fn visit_method(&mut self, _n: &JStr, _d: Option<&JStr>) -> JResult<bool> {
			Ok(false)
		}
		fn visit_method_arg(&mut self, _a: i32, _l: i32, _n: Option<&JStr>) -> JResult<bool> {
			Ok(false)
		}
		fn visit_method_var(&mut self, _a: i32, _l: i32, _s: i32, _e: i32, _n: Option<&JStr>) -> JResult<bool> {
			Ok(false)
		}
		fn visit_dst_name(&mut self, _k: MappedElementKind, ns: i32, n: &JStr) -> JResult<()> {
			let line = self.lines.last_mut().expect("dst name before element");
			line.1[ns as usize] = Some(n.clone());
			Ok(())
		}
		fn visit_comment(&mut self, _k: MappedElementKind, _c: &JStr) -> JResult<()> {
			Ok(())
		}
	}

	/// `MtTest.dump`.
	fn dump(out: &mut Vec<String>, tree: &MappingTree) -> JResult<()> {
		out.push(format!("src {} dst {}", opt(tree.get_src_namespace()), list(tree.get_dst_namespaces())));
		let mut d = Dumper::default();
		tree.accept_mapping_visitor(&mut d)?;
		for (prefix, names) in d.lines {
			let mut line = prefix;
			for name in names {
				line.push(' ');
				line.push_str(&opt(name.as_ref()));
			}
			out.push(line);
		}
		Ok(())
	}

	fn set_src(tree: &mut MappingTree, ns: &str) -> String {
		t(|| opt(tree.set_src_namespace(j(ns)).as_ref()))
	}

	fn set_dst(tree: &mut MappingTree, ns: &[&str]) -> String {
		t(|| list(&tree.set_dst_namespaces(jl(ns))))
	}

	/// `MtTest.main`.
	fn run() -> JResult<Vec<String>> {
		use MappedElementKind::*;
		let mut out = Vec::new();

		out.push("== empty".into());
		let mut e = MappingTree::new();
		out.push(format!("setSrc {}", set_src(&mut e, "a")));
		out.push(format!("setSrc {}", set_src(&mut e, "src")));
		out.push(format!("setDst {}", set_dst(&mut e, &["x", "y"])));
		out.push(format!("setDst {}", set_dst(&mut e, &["d", "d", "src"])));
		dump(&mut out, &e)?;
		out.push(format!("setSrc {}", set_src(&mut e, "d")));
		out.push(format!("setDst {}", set_dst(&mut e, &[])));
		dump(&mut out, &e)?;

		out.push("== populated".into());
		let mut p = MappingTree::new();
		p.visit_namespaces(&j("src"), &jl(&["n1", "n2", "n3"]))?;
		p.visit_class(&j("A"))?;
		p.visit_dst_name(Class, 0, &j("A1"))?;
		p.visit_dst_name(Class, 1, &j("A2"))?;
		p.visit_dst_name(Class, 2, &j("A3"))?;
		p.visit_field(&j("f"), Some(&j("I")))?;
		p.visit_dst_name(Field, 0, &j("f1"))?;
		p.visit_dst_name(Field, 2, &j("f3"))?;
		p.visit_class(&j("B"))?;
		p.visit_dst_name(Class, 1, &j("B2"))?;
		p.visit_end()?;
		dump(&mut out, &p)?;
		out.push(format!("setSrc {}", set_src(&mut p, "n2")));
		dump(&mut out, &p)?;
		out.push(format!("setDst {}", set_dst(&mut p, &["n1", "src"])));
		out.push(format!("setDst {}", set_dst(&mut p, &["n1", "n3", "n3"])));
		dump(&mut out, &p)?;
		out.push(format!("setDst {}", set_dst(&mut p, &["n3", "n1"])));
		dump(&mut out, &p)?;
		out.push(format!("setDst {}", set_dst(&mut p, &["n3", "n1", "n4"])));
		dump(&mut out, &p)?;
		out.push(format!("setDst {}", set_dst(&mut p, &["n3"])));
		dump(&mut out, &p)?;
		out.push(format!("setDst {}", set_dst(&mut p, &["n5", "n3"])));
		dump(&mut out, &p)?;
		out.push(format!("setSrc {}", set_src(&mut p, "other")));
		dump(&mut out, &p)?;

		out.push("== visit pass".into());
		let mut v = MappingTree::new();
		out.push(format!("visitHeader {}", v.visit_header()?));
		out.push(format!("setSrc {}", set_src(&mut v, "s")));
		v.visit_namespaces(&j("s"), &jl(&["d0"]))?;
		out.push(format!("setSrc {}", set_src(&mut v, "s1")));
		out.push(format!("setDst {}", set_dst(&mut v, &["d"])));
		out.push(format!("visitContent {}", v.visit_content()?));
		out.push(format!("visitClass {}", v.visit_class(&j("C"))?));
		v.visit_dst_name(Class, 0, &j("C0"))?;
		out.push(format!("visitEnd {}", v.visit_end()?));
		out.push(format!("setSrc {}", set_src(&mut v, "s2")));
		out.push(format!("setDst {}", set_dst(&mut v, &["d", "d0"])));
		dump(&mut out, &v)?;
		v.visit_namespaces(&j("s2"), &jl(&["d"]))?;
		out.push(format!("setSrc {}", set_src(&mut v, "s3")));
		v.reset();
		out.push(format!("setSrc {}", set_src(&mut v, "s3")));
		dump(&mut out, &v)?;
		Ok(out)
	}

	#[test]
	fn matches_mapping_io_0_8_0() {
		let expected = include_str!("testdata/mapping_tree/expected.txt");
		let actual = run().expect("MtTest run");
		let expected: Vec<&str> = expected.lines().collect();
		let actual: Vec<&str> = actual.iter().map(String::as_str).collect();
		assert_eq!(actual, expected);
	}

	#[test]
	fn alias_is_memory_mapping_tree() {
		fn same<T>(_: &T, _: &T) {}
		let a: MappingTree = MappingTree::new();
		let b = crate::ext::mapping_io::tree::memory_mapping_tree::MemoryMappingTree::new();
		same(&a, &b);
		assert!(a.get_src_namespace().is_none());
		assert!(a.get_dst_namespaces().is_empty());
	}
}
