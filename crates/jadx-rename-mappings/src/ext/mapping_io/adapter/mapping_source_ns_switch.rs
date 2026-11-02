// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/adapter/MappingSourceNsSwitch.java
//! `public final class MappingSourceNsSwitch extends ForwardingMappingVisitor`: adapter switching
//! the source namespace with one of the destination namespaces (used by jadx-rename-mappings to
//! invert mappings on load). Two passes when the switch is needed: the first collects the class
//! map (old source name -> new source name), the second relays every element with names and
//! descriptors swapped. `ForwardingMappingVisitor` semantics: every method the Java class does
//! not override (`visitComment`) forwards to `next` unchanged.

use jadx_java::java::exceptions::{ILLEGAL_ARGUMENT_EXCEPTION, RUNTIME_EXCEPTION};
use jadx_java::java::fmt::collection_to_string;
use jadx_java::java::util::{EnumSet, HashMap};
use jadx_java::java::{JResult, JStr};
use jadx_java::jthrow;

use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;
use crate::ext::mapping_io::mapping_util::map_desc_string_map;
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;

pub struct MappingSourceNsSwitch<'a> {
	/// `ForwardingMappingVisitor.next` (`Objects.requireNonNull(next, "null next")`: a Rust
	/// reference is never null).
	next: &'a mut dyn MappingVisitor,
	new_source_ns_name: JStr,
	drop_missing_new_src_name: bool,
	new_source_ns: i32,
	old_source_ns_name: Option<JStr>,
	class_map: HashMap<JStr, JStr>,
	class_map_ready: bool,
	pass_through: bool,
	relay_header_or_metadata: bool,
	src_name: Option<JStr>,
	src_desc: Option<JStr>,
	arg_idx: i32,
	lv_index: i32,
	start_op_idx: i32,
	end_op_idx: i32,
	/// `String[] dstNames` (null until the first pass's `visitNamespaces`: empty here).
	dst_names: Vec<Option<JStr>>,
	/// `String[] dstDescs` (null unless `next` needs destination descriptors).
	dst_descs: Option<Vec<Option<JStr>>>,
}

impl<'a> MappingSourceNsSwitch<'a> {
	/// `MappingSourceNsSwitch(MappingVisitor next, String newSourceNs)`:
	/// `this(next, newSourceNs, false)`.
	pub fn new(next: &'a mut dyn MappingVisitor, new_source_ns: JStr) -> Self {
		Self::new_drop(next, new_source_ns, false)
	}

	/// `MappingSourceNsSwitch(MappingVisitor next, String newSourceNs, boolean dropMissingNewSrcName)`.
	pub fn new_drop(next: &'a mut dyn MappingVisitor, new_source_ns: JStr, drop_missing_new_src_name: bool) -> Self {
		MappingSourceNsSwitch {
			next,
			new_source_ns_name: new_source_ns,
			drop_missing_new_src_name,
			new_source_ns: 0,
			old_source_ns_name: None,
			class_map: HashMap::new(),
			class_map_ready: false,
			pass_through: false,
			relay_header_or_metadata: false,
			src_name: None,
			src_desc: None,
			arg_idx: 0,
			lv_index: 0,
			start_op_idx: 0,
			end_op_idx: 0,
			dst_names: Vec::new(),
			dst_descs: None,
		}
	}

	/// `Arrays.fill(dstNames, null); if (dstDescs != null) Arrays.fill(dstDescs, null);`
	fn clear_dst(&mut self) {
		self.dst_names.iter_mut().for_each(|e| *e = None);
		if let Some(descs) = &mut self.dst_descs {
			descs.iter_mut().for_each(|e| *e = None);
		}
	}
}

/// Java array index with an `int`: a negative index is an `ArrayIndexOutOfBoundsException`
/// (Rust panic), as is one past the end (the slice index below).
fn arr_idx(i: i32) -> usize {
	usize::try_from(i).expect("ArrayIndexOutOfBoundsException")
}

impl MappingVisitor for MappingSourceNsSwitch<'_> {
	fn get_flags(&self) -> EnumSet<MappingFlag> {
		if self.pass_through {
			return self.next.get_flags();
		}
		let mut ret = EnumSet::none_of();
		ret.add_all(&self.next.get_flags());
		ret.add(MappingFlag::NeedsMultiplePasses);
		ret.add(MappingFlag::NeedsElementUniqueness);
		ret
	}

	fn reset(&mut self) {
		self.class_map_ready = false;
		self.pass_through = false;
		self.class_map.clear();
		self.next.reset();
	}

	fn visit_header(&mut self) -> JResult<bool> {
		if self.class_map_ready {
			return self.next.visit_header();
		}
		Ok(true)
	}

	fn visit_namespaces(&mut self, src_namespace: &JStr, dst_namespaces: &[JStr]) -> JResult<()> {
		if !self.class_map_ready {
			if *src_namespace == self.new_source_ns_name {
				self.class_map_ready = true;
				self.pass_through = true;
				self.relay_header_or_metadata = self.next.visit_header()?;
				if self.relay_header_or_metadata {
					self.next.visit_namespaces(src_namespace, dst_namespaces)?;
				}
				return Ok(());
			}
			// `dstNamespaces.indexOf(newSourceNsName)`
			self.new_source_ns =
				dst_namespaces.iter().position(|ns| *ns == self.new_source_ns_name).map_or(-1, |i| i as i32);
			if self.new_source_ns < 0 {
				jthrow!(
					RUNTIME_EXCEPTION,
					"invalid new source ns {}: not in {} or {}",
					self.new_source_ns_name,
					collection_to_string(dst_namespaces.iter(), |e: &JStr| e.clone()),
					src_namespace
				);
			}
			self.old_source_ns_name = Some(src_namespace.clone());
			let count = dst_namespaces.len();
			self.dst_names = vec![None; count];
			return Ok(());
		}
		self.relay_header_or_metadata = true;
		let mut new_dst_namespaces: Vec<JStr> = dst_namespaces.to_vec();
		// `newDstNamespaces.set(newSourceNs, oldSourceNsName)`
		new_dst_namespaces[arr_idx(self.new_source_ns)] = self.old_source_ns_name.clone().expect("NPE: oldSourceNsName");
		self.next.visit_namespaces(&self.new_source_ns_name, &new_dst_namespaces)?;
		let flags = self.next.get_flags();
		if flags.contains(MappingFlag::NeedsDstFieldDesc) || flags.contains(MappingFlag::NeedsDstMethodDesc) {
			self.dst_descs = Some(vec![None; dst_namespaces.len()]);
		} else {
			self.dst_descs = None;
		}
		Ok(())
	}

	fn visit_metadata(&mut self, key: &JStr, value: Option<&JStr>) -> JResult<()> {
		if !self.class_map_ready || !self.relay_header_or_metadata {
			return Ok(());
		}
		self.next.visit_metadata(key, value)
	}

	fn visit_content(&mut self) -> JResult<bool> {
		if !self.class_map_ready {
			return Ok(true);
		}
		self.relay_header_or_metadata = true; // for in-content metadata
		self.next.visit_content()
	}

	fn visit_class(&mut self, src_name: &JStr) -> JResult<bool> {
		if self.pass_through {
			return self.next.visit_class(src_name);
		}
		self.src_name = Some(src_name.clone());
		Ok(true)
	}

	// `assert classMapReady;` opens visitField/visitMethod/visitMethodArg/visitMethodVar: Java
	// assertions are disabled at run time (no `-ea`), so it is not evaluated.

	fn visit_field(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		if self.pass_through {
			return self.next.visit_field(src_name, src_desc);
		}
		self.src_name = Some(src_name.clone());
		self.src_desc = src_desc.cloned();
		Ok(true)
	}

	fn visit_method(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		if self.pass_through {
			return self.next.visit_method(src_name, src_desc);
		}
		self.src_name = Some(src_name.clone());
		self.src_desc = src_desc.cloned();
		Ok(true)
	}

	fn visit_method_arg(&mut self, arg_position: i32, lv_index: i32, src_name: Option<&JStr>) -> JResult<bool> {
		if self.pass_through {
			return self.next.visit_method_arg(arg_position, lv_index, src_name);
		}
		self.src_name = src_name.cloned();
		self.arg_idx = arg_position;
		self.lv_index = lv_index;
		Ok(true)
	}

	fn visit_method_var(
		&mut self,
		lvt_row_index: i32,
		lv_index: i32,
		start_op_idx: i32,
		end_op_idx: i32,
		src_name: Option<&JStr>,
	) -> JResult<bool> {
		if self.pass_through {
			return self.next.visit_method_var(lvt_row_index, lv_index, start_op_idx, end_op_idx, src_name);
		}
		self.src_name = src_name.cloned();
		self.arg_idx = lvt_row_index;
		self.lv_index = lv_index;
		self.start_op_idx = start_op_idx;
		self.end_op_idx = end_op_idx;
		Ok(true)
	}

	fn visit_end(&mut self) -> JResult<bool> {
		if !self.class_map_ready {
			self.class_map_ready = true;
			return Ok(false);
		}
		self.next.visit_end()
	}

	fn visit_dst_name(&mut self, target_kind: MappedElementKind, namespace: i32, name: &JStr) -> JResult<()> {
		if !self.class_map_ready {
			if namespace == self.new_source_ns {
				// `classMap.put(srcName, name)` (Java's HashMap would also take a null key; every
				// mapping source visits an element name before its dst names)
				self.class_map.insert(self.src_name.clone().expect("NPE: srcName"), name.clone());
			}
		} else if self.pass_through {
			self.next.visit_dst_name(target_kind, namespace, name)?;
		} else {
			if namespace as i64 >= self.dst_names.len() as i64 {
				jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "out of bounds namespace");
			}
			self.dst_names[arr_idx(namespace)] = Some(name.clone());
		}
		Ok(())
	}

	fn visit_dst_desc(&mut self, target_kind: MappedElementKind, namespace: i32, desc: &JStr) -> JResult<()> {
		if self.pass_through {
			self.next.visit_dst_desc(target_kind, namespace, desc)?;
		} else if self.class_map_ready {
			if let Some(descs) = &mut self.dst_descs {
				descs[arr_idx(namespace)] = Some(desc.clone());
			}
		}
		Ok(())
	}

	fn visit_element_content(&mut self, target_kind: MappedElementKind) -> JResult<bool> {
		if !self.class_map_ready {
			return Ok(false);
		}
		if self.pass_through {
			return self.next.visit_element_content(target_kind);
		}

		let mut dst_name: Option<JStr> = self.dst_names[arr_idx(self.new_source_ns)].clone();

		if dst_name.is_none() && target_kind != MappedElementKind::MethodArg && target_kind != MappedElementKind::MethodVar {
			let src_name = self.src_name.clone().expect("NPE: srcName");
			if self.drop_missing_new_src_name && !src_name.starts_with(&JStr::from("<")) {
				// skip element with missing new src name (unless it's <init> or <clinit>)
				self.clear_dst();
				return Ok(false);
			}
			dst_name = Some(src_name);
		}

		// `switch (targetKind)`: the `default: throw new IllegalStateException()` arm is
		// unreachable over the five constants.
		let mut relay = match target_kind {
			MappedElementKind::Class => self.next.visit_class(dst_name.as_ref().expect("NPE: dstName"))?,
			MappedElementKind::Field => {
				let desc = self.src_desc.as_ref().map(|d| map_desc_string_map(d, &self.class_map));
				self.next.visit_field(dst_name.as_ref().expect("NPE: dstName"), desc.as_ref())?
			}
			MappedElementKind::Method => {
				let desc = self.src_desc.as_ref().map(|d| map_desc_string_map(d, &self.class_map));
				self.next.visit_method(dst_name.as_ref().expect("NPE: dstName"), desc.as_ref())?
			}
			MappedElementKind::MethodArg => self.next.visit_method_arg(self.arg_idx, self.lv_index, dst_name.as_ref())?,
			MappedElementKind::MethodVar => self.next.visit_method_var(
				self.arg_idx,
				self.lv_index,
				self.start_op_idx,
				self.end_op_idx,
				dst_name.as_ref(),
			)?,
		};

		if relay {
			let send_desc = self.dst_descs.is_some()
				&& self.src_desc.is_some()
				&& (target_kind == MappedElementKind::Field || target_kind == MappedElementKind::Method);

			for i in 0..self.dst_names.len() {
				if i as i32 == self.new_source_ns {
					// Java calls `next.visitDstName(targetKind, i, srcName)` even when srcName is
					// null (an arg/var without a source name); the Rust `visit_dst_name` takes a
					// non-null name, so that call is skipped (a store of null into the fresh
					// entry in MemoryMappingTree, i.e. no effect there).
					if let Some(src_name) = &self.src_name {
						self.next.visit_dst_name(target_kind, i as i32, src_name)?;
					}

					if send_desc {
						let src_desc = self.src_desc.as_ref().expect("send_desc implies srcDesc");
						self.next.visit_dst_desc(target_kind, i as i32, src_desc)?;
					}
				} else {
					if let Some(name) = &self.dst_names[i] {
						self.next.visit_dst_name(target_kind, i as i32, name)?;
					}

					if send_desc {
						if let Some(desc) = &self.dst_descs.as_ref().expect("send_desc implies dstDescs")[i] {
							self.next.visit_dst_desc(target_kind, i as i32, desc)?;
						}
					}
				}
			}

			relay = self.next.visit_element_content(target_kind)?;
		}

		self.clear_dst();

		Ok(relay)
	}

	/// Not overridden in Java: `ForwardingMappingVisitor.visitComment`.
	fn visit_comment(&mut self, target_kind: MappedElementKind, comment: &JStr) -> JResult<()> {
		self.next.visit_comment(target_kind, comment)
	}
}

#[cfg(test)]
mod tests {
	//! `testdata/mapping_source_ns_switch/expected.txt` is the output of
	//! `testdata/mapping_source_ns_switch/NsTest.java` run against mapping-io-0.8.0.jar: a recording
	//! visitor behind `MappingSourceNsSwitch`, fed by a reader-like driver (header, namespaces,
	//! metadata, content; repeated until `visitEnd` returns true).
	use std::cell::RefCell;

	use jadx_java::java::exceptions::{install_panic_hook, java_try};
	use jadx_java::java::JavaThrowable;

	use super::*;

	struct Rec {
		log: RefCell<Vec<String>>,
		flags: EnumSet<MappingFlag>,
	}

	fn opt(s: Option<&JStr>) -> String {
		s.map_or_else(|| "null".to_string(), |s| s.to_string())
	}

	impl Rec {
		fn new(flags: EnumSet<MappingFlag>) -> Rec {
			Rec { log: RefCell::new(Vec::new()), flags }
		}
		fn add(&self, s: String) {
			self.log.borrow_mut().push(s);
		}
	}

	impl MappingVisitor for Rec {
		fn get_flags(&self) -> EnumSet<MappingFlag> {
			self.add("getFlags".into());
			self.flags
		}
		fn reset(&mut self) {
			self.add("reset".into());
		}
		fn visit_header(&mut self) -> JResult<bool> {
			self.add("visitHeader".into());
			Ok(true)
		}
		fn visit_namespaces(&mut self, s: &JStr, d: &[JStr]) -> JResult<()> {
			self.add(format!("visitNamespaces {} {}", s, collection_to_string(d.iter(), |e: &JStr| e.clone())));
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

	fn j(s: &str) -> JStr {
		JStr::from(s)
	}

	/// `NsTest.drive`.
	fn drive(v: &mut dyn MappingVisitor, src: &str, dst: &[JStr]) -> JResult<()> {
		use MappedElementKind::*;
		let mut passes = 0;
		loop {
			passes += 1;
			assert!(passes <= 5, "loop");
			if v.visit_header()? {
				v.visit_namespaces(&j(src), dst)?;
				v.visit_metadata(&j("k"), Some(&j("v")))?;
			}
			if v.visit_content()? {
				if v.visit_class(&j("pkg/A"))? {
					v.visit_dst_name(Class, 0, &j("pkg/B"))?;
					v.visit_dst_name(Class, 1, &j("pkg/C"))?;
					if v.visit_element_content(Class)? {
						v.visit_comment(Class, &j("class comment"))?;
						if v.visit_field(&j("f"), Some(&j("Lpkg/A;")))? {
							v.visit_dst_name(Field, 0, &j("g"))?;
							v.visit_dst_desc(Field, 0, &j("Lpkg/B;"))?;
							v.visit_dst_desc(Field, 1, &j("Lpkg/C;"))?;
							v.visit_element_content(Field)?;
						}
						if v.visit_field(&j("nodesc"), None)? {
							v.visit_dst_name(Field, 1, &j("nd1"))?;
							v.visit_element_content(Field)?;
						}
						if v.visit_method(&j("m"), Some(&j("(Lpkg/A;Lpkg/D;)Lpkg/A;")))? {
							v.visit_dst_name(Method, 0, &j("n"))?;
							v.visit_dst_name(Method, 1, &j("o"))?;
							if v.visit_element_content(Method)? {
								v.visit_comment(Method, &j("mc"))?;
								if v.visit_method_arg(0, 1, Some(&j("x")))? {
									v.visit_dst_name(MethodArg, 0, &j("y"))?;
									v.visit_element_content(MethodArg)?;
								}
								if v.visit_method_arg(1, 2, None)? {
									v.visit_dst_name(MethodArg, 1, &j("z"))?;
									v.visit_element_content(MethodArg)?;
								}
								if v.visit_method_var(3, 4, 5, 6, Some(&j("lv")))? {
									v.visit_dst_name(MethodVar, 0, &j("lw"))?;
									v.visit_element_content(MethodVar)?;
								}
							}
						}
						if v.visit_method(&j("<init>"), Some(&j("()V")))? {
							v.visit_element_content(Method)?;
						}
					}
				}
				if v.visit_class(&j("pkg/D"))? {
					v.visit_dst_name(Class, 1, &j("pkg/DC"))?;
					if v.visit_element_content(Class)? && v.visit_method(&j("keep"), Some(&j("(Lpkg/D;)V")))? {
						v.visit_element_content(Method)?;
					}
				}
			}
			if v.visit_end()? {
				return Ok(());
			}
		}
	}

	fn flag_set(flags: &[MappingFlag]) -> EnumSet<MappingFlag> {
		let mut s = EnumSet::none_of();
		for f in flags {
			s.add(*f);
		}
		s
	}

	fn flags_to_string(s: EnumSet<MappingFlag>) -> String {
		let names: Vec<&str> = s.iter().map(|f| f.name()).collect();
		format!("[{}]", names.join(", "))
	}

	fn throwable_to_string(t: &JavaThrowable) -> String {
		match t.get_message() {
			Some(m) => format!("{}: {}", t.class.name, m),
			None => t.class.name.to_string(),
		}
	}

	/// `NsTest.run`.
	fn run(out: &mut Vec<String>, name: &str, flags: &[MappingFlag], new_ns: &str, drop: bool) {
		let dst = [j("b"), j("c")];
		let mut r = Rec::new(flag_set(flags));
		out.push(format!("== {}", name));
		{
			let mut s = MappingSourceNsSwitch::new_drop(&mut r, j(new_ns), drop);
			out.push(format!("flags {}", flags_to_string(s.get_flags())));
			if let Err(t) = java_try(|| drive(&mut s, "a", &dst)) {
				out.push(format!("EXC {}", throwable_to_string(&t)));
			}
		}
		out.extend(r.log.into_inner());
	}

	#[test]
	fn matches_mapping_io_0_8_0() {
		static ONCE: std::sync::Once = std::sync::Once::new();
		ONCE.call_once(install_panic_hook);
		let mut out = Vec::new();
		run(&mut out, "basic", &[], "b", false);
		run(&mut out, "drop", &[], "b", true);
		run(&mut out, "descs", &[MappingFlag::NeedsDstFieldDesc], "c", false);
		run(&mut out, "passthrough", &[MappingFlag::NeedsSrcFieldDesc], "a", false);
		run(&mut out, "invalid", &[], "zz", false);

		let expected: Vec<String> = include_str!("testdata/mapping_source_ns_switch/expected.txt")
			.lines()
			// Java relays `visitDstName(kind, ns, null)` for args/vars without a source name; the
			// Rust trait takes a non-null name and that call is skipped (see visit_element_content).
			.filter(|l| !(l.starts_with("visitDstName METHOD_") && l.ends_with(" null")))
			.map(str::to_string)
			.collect();
		assert_eq!(out.join("\n"), expected.join("\n"));
	}

	#[test]
	fn new_keeps_elements_missing_the_new_src_name() {
		let mut r = Rec::new(EnumSet::none_of());
		let s = MappingSourceNsSwitch::new(&mut r, j("b"));
		assert!(!s.drop_missing_new_src_name);
		assert_eq!(s.new_source_ns_name, j("b"));
	}
}
