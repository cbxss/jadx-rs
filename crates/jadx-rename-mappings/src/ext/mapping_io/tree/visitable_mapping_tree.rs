// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/tree/VisitableMappingTree.java
//! `public interface VisitableMappingTree extends MappingTree, MappingVisitor {}` — an empty
//! interface (no members of its own; `javap -c -p` on the 0.8.0 jar).
//!
//! PORTING.md resolved question 19n: `VisitableMappingTree t = new MemoryMappingTree()` is a plain
//! owned local whose Rust type is `MemoryMappingTree` (its only implementor in the library and the
//! only one jadx instantiates). The interface therefore maps to an alias of that type: the
//! `MappingTree` half is `MemoryMappingTree`'s inherent API (`get_src_namespace`,
//! `set_dst_namespaces`, `accept_mapping_visitor`, ...) and the `MappingVisitor` half is its
//! `impl MappingVisitor`. Publishing it as a read-only view is `MappingTreeView::new(tree)`.

/// `net.fabricmc.mappingio.tree.VisitableMappingTree` (= `MemoryMappingTree`, see module docs).
pub type VisitableMappingTree = crate::ext::mapping_io::tree::memory_mapping_tree::MemoryMappingTree;

#[cfg(test)]
mod tests {
	//! `testdata/visitable_mapping_tree/expected.txt` is the output of
	//! `testdata/visitable_mapping_tree/VtTest.java` run against mapping-io-0.8.0.jar: a
	//! `VisitableMappingTree t = new MemoryMappingTree()` populated the way jadx's
	//! `MappingExporter` does (repeated `visitClass` re-selecting entries, null arg/var source
	//! names, comments), replayed in input order and by name, the `LoadMappingsPass` namespace
	//! setters and inversion through `MappingSourceNsSwitch`, and a tree copy re-visited.
	use std::cell::RefCell;

	use jadx_java::java::{JList, JResult, JStr};

	use super::VisitableMappingTree;
	use crate::ext::mapping_io::adapter::mapping_source_ns_switch::MappingSourceNsSwitch;
	use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
	use crate::ext::mapping_io::mapping_util::{NS_SOURCE_FALLBACK, NS_TARGET_FALLBACK};
	use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
	use crate::ext::mapping_io::tree::visit_order::VisitOrder;

	#[derive(Default)]
	struct Rec {
		log: RefCell<Vec<String>>,
	}

	fn opt(s: Option<&JStr>) -> String {
		s.map_or_else(|| "null".to_string(), |s| s.to_string())
	}

	fn list(l: &[JStr]) -> String {
		let items: Vec<String> = l.iter().map(|s| s.to_string()).collect();
		format!("[{}]", items.join(", "))
	}

	fn j(s: &str) -> JStr {
		JStr::from(s)
	}

	impl Rec {
		fn add(&self, s: String) {
			self.log.borrow_mut().push(s);
		}
	}

	impl MappingVisitor for Rec {
		fn reset(&mut self) {
			self.add("reset".into());
		}
		fn visit_header(&mut self) -> JResult<bool> {
			self.add("visitHeader".into());
			Ok(true)
		}
		fn visit_namespaces(&mut self, s: &JStr, d: &[JStr]) -> JResult<()> {
			self.add(format!("visitNamespaces {} {}", s, list(d)));
			Ok(())
		}
		fn visit_metadata(&mut self, k: &JStr, v: Option<&JStr>) -> JResult<()> {
			self.add(format!("visitMetadata {} {}", k, opt(v)));
			Ok(())
		}
		fn visit_content(&mut self) -> JResult<bool> {
			self.add("visitContent".into());
			Ok(true)
		}
		fn visit_class(&mut self, n: &JStr) -> JResult<bool> {
			self.add(format!("visitClass {}", n));
			Ok(true)
		}
		fn visit_field(&mut self, n: &JStr, d: Option<&JStr>) -> JResult<bool> {
			self.add(format!("visitField {} {}", n, opt(d)));
			Ok(true)
		}
		fn visit_method(&mut self, n: &JStr, d: Option<&JStr>) -> JResult<bool> {
			self.add(format!("visitMethod {} {}", n, opt(d)));
			Ok(true)
		}
		fn visit_method_arg(&mut self, a: i32, l: i32, n: Option<&JStr>) -> JResult<bool> {
			self.add(format!("visitMethodArg {} {} {}", a, l, opt(n)));
			Ok(true)
		}
		fn visit_method_var(&mut self, a: i32, l: i32, s: i32, e: i32, n: Option<&JStr>) -> JResult<bool> {
			self.add(format!("visitMethodVar {} {} {} {} {}", a, l, s, e, opt(n)));
			Ok(true)
		}
		fn visit_end(&mut self) -> JResult<bool> {
			self.add("visitEnd".into());
			Ok(true)
		}
		fn visit_dst_name(&mut self, k: MappedElementKind, ns: i32, n: &JStr) -> JResult<()> {
			self.add(format!("visitDstName {} {} {}", k.name(), ns, n));
			Ok(())
		}
		fn visit_dst_desc(&mut self, k: MappedElementKind, ns: i32, n: &JStr) -> JResult<()> {
			self.add(format!("visitDstDesc {} {} {}", k.name(), ns, n));
			Ok(())
		}
		fn visit_element_content(&mut self, k: MappedElementKind) -> JResult<bool> {
			self.add(format!("visitElementContent {}", k.name()));
			Ok(true)
		}
		fn visit_comment(&mut self, k: MappedElementKind, c: &JStr) -> JResult<()> {
			self.add(format!("visitComment {} {}", k.name(), c));
			Ok(())
		}
	}

	fn dump(out: &mut Vec<String>, title: &str, r: Rec) {
		out.push(format!("== {}", title));
		out.extend(r.log.into_inner());
	}

	/// `VtTest.main`.
	fn run() -> JResult<Vec<String>> {
		use MappedElementKind::*;
		let mut out = Vec::new();

		let mut t = VisitableMappingTree::new();
		out.push("== initial".into());
		let flags: Vec<&str> = t.get_flags().iter().map(|f| f.name()).collect();
		out.push(format!("flags [{}]", flags.join(", ")));
		out.push(format!("src {}", opt(t.get_src_namespace())));
		out.push(format!("dst {}", list(t.get_dst_namespaces())));

		// MappingExporter-style population
		out.push(format!("visitHeader {}", t.visit_header()?));
		t.visit_namespaces(&NS_SOURCE_FALLBACK, &[NS_TARGET_FALLBACK.clone()])?;
		out.push(format!("visitContent {}", t.visit_content()?));
		out.push(format!("visitClass {}", t.visit_class(&j("pkg/Zed"))?));
		t.visit_dst_name(Class, 0, &j("pkg/Renamed"))?;
		t.visit_comment(Class, &j("zed comment"))?;
		t.visit_class(&j("pkg/Alpha"))?;
		t.visit_field(&j("b"), Some(&j("I")))?;
		t.visit_dst_name(Field, 0, &j("count"))?;
		t.visit_class(&j("pkg/Alpha"))?;
		t.visit_field(&j("a"), Some(&j("Ljava/lang/String;")))?;
		t.visit_dst_name(Field, 0, &j("name"))?;
		t.visit_comment(Field, &j("field comment"))?;
		t.visit_class(&j("pkg/Alpha"))?;
		t.visit_method(&j("m"), Some(&j("(II)V")))?;
		t.visit_dst_name(Method, 0, &j("run"))?;
		t.visit_class(&j("pkg/Alpha"))?;
		t.visit_method(&j("m"), Some(&j("(II)V")))?;
		t.visit_method_arg(1, 2, None)?;
		t.visit_dst_name(MethodArg, 0, &j("second"))?;
		t.visit_class(&j("pkg/Alpha"))?;
		t.visit_method(&j("m"), Some(&j("(II)V")))?;
		t.visit_method_arg(0, 1, None)?;
		t.visit_dst_name(MethodArg, 0, &j("first"))?;
		t.visit_class(&j("pkg/Alpha"))?;
		t.visit_method(&j("m"), Some(&j("(II)V")))?;
		t.visit_method_var(-1, 3, 4, -1, None)?;
		t.visit_dst_name(MethodVar, 0, &j("tmp"))?;
		t.visit_comment(MethodVar, &j("var comment"))?;
		t.visit_class(&j("pkg/Alpha"))?;
		t.visit_method(&j("a"), Some(&j("()V")))?;
		t.visit_comment(Method, &j("method comment"))?;
		out.push(format!("visitEnd {}", t.visit_end()?));

		out.push("== after population".into());
		out.push(format!("src {}", opt(t.get_src_namespace())));
		out.push(format!("dst {}", list(t.get_dst_namespaces())));

		let mut r1 = Rec::default();
		t.accept_mapping_visitor(&mut r1)?;
		dump(&mut out, "accept input order", r1);

		let mut r2 = Rec::default();
		t.accept_mapping_visitor_visit_order(&mut r2, &VisitOrder::create_by_name())?;
		dump(&mut out, "accept by name", r2);

		// LoadMappingsPass-style: fresh tree, set namespaces, invert via MappingSourceNsSwitch
		let mut t2 = VisitableMappingTree::new();
		out.push("== setters".into());
		out.push(format!("setSrc {}", opt(t2.set_src_namespace(NS_SOURCE_FALLBACK.clone()).as_ref())));
		out.push(format!("setSrc {}", opt(t2.set_src_namespace(j("source")).as_ref())));
		let old = t2.set_dst_namespaces(JList::singleton_list(NS_TARGET_FALLBACK.clone()));
		out.push(format!("setDst {}", list(&old)));
		out.push(format!("dst {}", list(t2.get_dst_namespaces())));

		let mut inv = VisitableMappingTree::new();
		{
			let dst_ns = t.get_dst_namespaces()[0].clone();
			let mut switch = MappingSourceNsSwitch::new(&mut inv, dst_ns);
			t.accept_mapping_visitor(&mut switch)?;
		}
		out.push("== inverted".into());
		out.push(format!("src {}", opt(inv.get_src_namespace())));
		out.push(format!("dst {}", list(inv.get_dst_namespaces())));
		let mut r3 = Rec::default();
		inv.accept_mapping_visitor(&mut r3)?;
		dump(&mut out, "accept inverted", r3);

		// Copy from another tree (MappingExporter: loadedMappingTree.accept(mappingTree)), re-visit
		let mut copy = VisitableMappingTree::new();
		t.accept_mapping_visitor(&mut copy)?;
		copy.visit_header()?;
		copy.visit_namespaces(&j("source"), &[j("target")])?;
		copy.visit_content()?;
		copy.visit_class(&j("pkg/Alpha"))?;
		copy.visit_dst_name(Class, 0, &j("pkg/Beta"))?;
		copy.visit_class(&j("pkg/New"))?;
		copy.visit_dst_name(Class, 0, &j("pkg/NewName"))?;
		copy.visit_end()?;
		let mut r4 = Rec::default();
		copy.accept_mapping_visitor(&mut r4)?;
		dump(&mut out, "accept copy", r4);

		Ok(out)
	}

	#[test]
	fn matches_mapping_io_0_8_0() {
		let out = match run() {
			Ok(out) => out,
			Err(e) => panic!("unexpected exception: {:?}", e.get_message()),
		};
		let expected: Vec<&str> = include_str!("testdata/visitable_mapping_tree/expected.txt").lines().collect();
		assert_eq!(out.join("\n"), expected.join("\n"));
	}

	#[test]
	fn usable_as_dyn_mapping_visitor() {
		// `VisitableMappingTree` is passed where Java expects a `MappingVisitor`
		// (`MappingReader.read(path, format, mappingTree)`).
		let mut t = VisitableMappingTree::new();
		{
			let v: &mut dyn MappingVisitor = &mut t;
			v.visit_namespaces(&j("a"), &[j("b")]).ok();
		}
		assert_eq!(t.get_src_namespace(), Some(&j("a")));
		assert_eq!(list(t.get_dst_namespaces()), "[b]");
	}
}
