// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/tree/VisitOrder.java
//! `public final class VisitOrder` (PORTING.md resolved question 19n), ported from the 0.8.0 jar
//! (`javap -c -p`; no sources jar).
//!
//! Note the jar's `createByName()` (what jadx calls) is
//! `classesBySrcName().fieldsBySrcNameDesc().methodsBySrcNameDesc().methodArgsByLvIndex().methodVarsByLvIndex()`:
//! classes by nest-aware alphanumeric name (not short-first), args by lv index, vars by
//! (lv index, start op, end op). The other presets are kept as builder methods.
//!
//! `Comparator<X>` fields → `Option<Comparator<X>>` (`Rc<dyn Fn(&X, &X) -> i32>`); the
//! `<T extends ElementMappingView>` comparator factories are generic over [`SrcNameView`] /
//! [`MemberSrcDescView`] (implemented here for the five element views). `sortX(Collection<T>)`
//! takes and returns a `Vec` (input returned as is when there is no comparator or fewer than two
//! elements; otherwise a copy sorted with Java's `List.sort`, i.e. TimSort).
//!
//! `private static final AlphanumericComparator ALPHANUM = new AlphanumericComparator(Locale.ROOT)`
//! → [`ALPHANUM`] (`tree/alphanumeric_comparator.rs`, root-locale `RuleBasedCollator`).

use std::rc::Rc;

use jadx_java::java::JStr;
use jadx_java::java::tim_sort;

use crate::ext::mapping_io::tree::alphanumeric_comparator::AlphanumericComparator;
use crate::ext::mapping_io::tree::mapping_tree_view::{
	ClassMappingView, FieldMappingView, MethodArgMappingView, MethodMappingView, MethodVarMappingView,
};

/// `private static final AlphanumericComparator ALPHANUM = new AlphanumericComparator(Locale.ROOT)`
static ALPHANUM: AlphanumericComparator = AlphanumericComparator::new_locale_root();

/// `java.util.Comparator<T>` (`compare` returns a Java int).
pub type Comparator<T> = Rc<dyn Fn(&T, &T) -> i32>;

/// `MappingTreeView.ElementMappingView.getSrcName()` as the comparator factories see it, plus the
/// `instanceof ClassMappingView` test of `compareBySrcName` / `compareBySrcNameShortFirst`.
pub trait SrcNameView {
	/// `@Nullable String getSrcName()` (never null for class/field/method views).
	fn src_name(&self) -> Option<JStr>;
	/// `this instanceof ClassMappingView`
	fn is_class_mapping_view(&self) -> bool {
		false
	}
}

/// `MappingTreeView.MemberMappingView.getSrcDesc()`.
pub trait MemberSrcDescView: SrcNameView {
	/// `@Nullable String getSrcDesc()`
	fn src_desc(&self) -> Option<JStr>;
}

impl SrcNameView for ClassMappingView {
	fn src_name(&self) -> Option<JStr> {
		Some(self.get_src_name())
	}
	fn is_class_mapping_view(&self) -> bool {
		true
	}
}

impl SrcNameView for FieldMappingView {
	fn src_name(&self) -> Option<JStr> {
		Some(self.get_src_name())
	}
}

impl SrcNameView for MethodMappingView {
	fn src_name(&self) -> Option<JStr> {
		Some(self.get_src_name())
	}
}

impl SrcNameView for MethodArgMappingView {
	fn src_name(&self) -> Option<JStr> {
		self.get_src_name()
	}
}

impl SrcNameView for MethodVarMappingView {
	fn src_name(&self) -> Option<JStr> {
		self.get_src_name()
	}
}

impl MemberSrcDescView for FieldMappingView {
	fn src_desc(&self) -> Option<JStr> {
		self.get_src_desc()
	}
}

impl MemberSrcDescView for MethodMappingView {
	fn src_desc(&self) -> Option<JStr> {
		self.get_src_desc()
	}
}

/// `Comparator.comparingInt(key)` → `Integer.compare(key(a), key(b))`.
fn compare_int(a: i32, b: i32) -> i32 {
	a.cmp(&b) as i32
}

/// `net.fabricmc.mappingio.tree.VisitOrder`
#[derive(Clone, Default)]
pub struct VisitOrder {
	class_comparator: Option<Comparator<ClassMappingView>>,
	field_comparator: Option<Comparator<FieldMappingView>>,
	method_comparator: Option<Comparator<MethodMappingView>>,
	method_arg_comparator: Option<Comparator<MethodArgMappingView>>,
	method_var_comparator: Option<Comparator<MethodVarMappingView>>,
	methods_first: bool,
	method_vars_first: bool,
}

impl VisitOrder {
	/// `public static VisitOrder createByInputOrder()`
	pub fn create_by_input_order() -> VisitOrder {
		VisitOrder::default()
	}

	/// `public static VisitOrder createByName()`
	pub fn create_by_name() -> VisitOrder {
		VisitOrder::default()
			.classes_by_src_name()
			.fields_by_src_name_desc()
			.methods_by_src_name_desc()
			.method_args_by_lv_index()
			.method_vars_by_lv_index()
	}

	// ---- classes ----

	/// `public VisitOrder classComparator(Comparator<ClassMappingView> comparator)`
	pub fn class_comparator(mut self, comparator: Option<Comparator<ClassMappingView>>) -> VisitOrder {
		self.class_comparator = comparator;
		self
	}

	/// `public VisitOrder classesBySrcName()`
	pub fn classes_by_src_name(self) -> VisitOrder {
		self.class_comparator(Some(compare_by_src_name()))
	}

	/// `public VisitOrder classesBySrcNameShortFirst()`
	pub fn classes_by_src_name_short_first(self) -> VisitOrder {
		self.class_comparator(Some(compare_by_src_name_short_first()))
	}

	// ---- fields ----

	/// `public VisitOrder fieldComparator(Comparator<FieldMappingView> comparator)`
	pub fn field_comparator(mut self, comparator: Option<Comparator<FieldMappingView>>) -> VisitOrder {
		self.field_comparator = comparator;
		self
	}

	/// `public VisitOrder fieldsBySrcNameDesc()`
	pub fn fields_by_src_name_desc(self) -> VisitOrder {
		self.field_comparator(Some(compare_by_src_name_desc()))
	}

	// ---- methods ----

	/// `public VisitOrder methodComparator(Comparator<MethodMappingView> comparator)`
	pub fn method_comparator(mut self, comparator: Option<Comparator<MethodMappingView>>) -> VisitOrder {
		self.method_comparator = comparator;
		self
	}

	/// `public VisitOrder methodsBySrcNameDesc()`
	pub fn methods_by_src_name_desc(self) -> VisitOrder {
		self.method_comparator(Some(compare_by_src_name_desc()))
	}

	// ---- method args ----

	/// `public VisitOrder methodArgComparator(Comparator<MethodArgMappingView> comparator)`
	pub fn method_arg_comparator(mut self, comparator: Option<Comparator<MethodArgMappingView>>) -> VisitOrder {
		self.method_arg_comparator = comparator;
		self
	}

	/// `public VisitOrder methodArgsByPosition()` = `comparingInt(getArgPosition)`
	pub fn method_args_by_position(self) -> VisitOrder {
		self.method_arg_comparator(Some(Rc::new(|a: &MethodArgMappingView, b: &MethodArgMappingView| {
			compare_int(a.get_arg_position(), b.get_arg_position())
		})))
	}

	/// `public VisitOrder methodArgsByLvIndex()` = `comparingInt(getLvIndex)`
	pub fn method_args_by_lv_index(self) -> VisitOrder {
		self.method_arg_comparator(Some(Rc::new(|a: &MethodArgMappingView, b: &MethodArgMappingView| {
			compare_int(a.get_lv_index(), b.get_lv_index())
		})))
	}

	// ---- method vars ----

	/// `public VisitOrder methodVarComparator(Comparator<MethodVarMappingView> comparator)`
	pub fn method_var_comparator(mut self, comparator: Option<Comparator<MethodVarMappingView>>) -> VisitOrder {
		self.method_var_comparator = comparator;
		self
	}

	/// `public VisitOrder methodVarsByLvtRowIndex()` =
	/// `comparingInt(getLvIndex).thenComparingInt(getLvtRowIndex)` (as in the 0.8.0 bytecode).
	pub fn method_vars_by_lvt_row_index(self) -> VisitOrder {
		self.method_var_comparator(Some(Rc::new(|a: &MethodVarMappingView, b: &MethodVarMappingView| {
			let cmp = compare_int(a.get_lv_index(), b.get_lv_index());
			if cmp != 0 {
				return cmp;
			}
			compare_int(a.get_lvt_row_index(), b.get_lvt_row_index())
		})))
	}

	/// `public VisitOrder methodVarsByLvIndex()` =
	/// `comparingInt(getLvIndex).thenComparingInt(getStartOpIdx).thenComparingInt(getEndOpIdx)`
	pub fn method_vars_by_lv_index(self) -> VisitOrder {
		self.method_var_comparator(Some(Rc::new(|a: &MethodVarMappingView, b: &MethodVarMappingView| {
			let cmp = compare_int(a.get_lv_index(), b.get_lv_index());
			if cmp != 0 {
				return cmp;
			}
			let cmp = compare_int(a.get_start_op_idx(), b.get_start_op_idx());
			if cmp != 0 {
				return cmp;
			}
			compare_int(a.get_end_op_idx(), b.get_end_op_idx())
		})))
	}

	// ---- flags ----

	/// `public VisitOrder methodsFirst(boolean methodsFirst)`
	pub fn methods_first_boolean(mut self, methods_first: bool) -> VisitOrder {
		self.methods_first = methods_first;
		self
	}

	/// `public VisitOrder fieldsFirst()`
	pub fn fields_first(self) -> VisitOrder {
		self.methods_first_boolean(false)
	}

	/// `public VisitOrder methodsFirst()`
	pub fn methods_first(self) -> VisitOrder {
		self.methods_first_boolean(true)
	}

	/// `public VisitOrder methodVarsFirst(boolean varsFirst)`
	pub fn method_vars_first_boolean(mut self, vars_first: bool) -> VisitOrder {
		self.method_vars_first = vars_first;
		self
	}

	/// `public VisitOrder methodArgsFirst()`
	pub fn method_args_first(self) -> VisitOrder {
		self.method_vars_first_boolean(false)
	}

	/// `public VisitOrder methodVarsFirst()`
	pub fn method_vars_first(self) -> VisitOrder {
		self.method_vars_first_boolean(true)
	}

	// ---- sorting ----

	/// `public <T extends ClassMappingView> Collection<T> sortClasses(Collection<T> classes)`
	pub fn sort_classes(&self, classes: Vec<ClassMappingView>) -> Vec<ClassMappingView> {
		sort(classes, self.class_comparator.as_ref())
	}

	/// `public <T extends FieldMappingView> Collection<T> sortFields(Collection<T> fields)`
	pub fn sort_fields(&self, fields: Vec<FieldMappingView>) -> Vec<FieldMappingView> {
		sort(fields, self.field_comparator.as_ref())
	}

	/// `public <T extends MethodMappingView> Collection<T> sortMethods(Collection<T> methods)`
	pub fn sort_methods(&self, methods: Vec<MethodMappingView>) -> Vec<MethodMappingView> {
		sort(methods, self.method_comparator.as_ref())
	}

	/// `public <T extends MethodArgMappingView> Collection<T> sortMethodArgs(Collection<T> args)`
	pub fn sort_method_args(&self, args: Vec<MethodArgMappingView>) -> Vec<MethodArgMappingView> {
		sort(args, self.method_arg_comparator.as_ref())
	}

	/// `public <T extends MethodVarMappingView> Collection<T> sortMethodVars(Collection<T> vars)`
	pub fn sort_method_vars(&self, vars: Vec<MethodVarMappingView>) -> Vec<MethodVarMappingView> {
		sort(vars, self.method_var_comparator.as_ref())
	}

	/// `public boolean isMethodsFirst()`
	pub fn is_methods_first(&self) -> bool {
		self.methods_first
	}

	/// `public boolean isMethodVarsFirst()`
	pub fn is_method_vars_first(&self) -> bool {
		self.method_vars_first
	}
}

/// `private static <T> Collection<T> sort(Collection<T> inputs, Comparator<? super T> comparator)`
fn sort<T>(inputs: Vec<T>, comparator: Option<&Comparator<T>>) -> Vec<T> {
	let Some(comparator) = comparator else { return inputs };
	if inputs.len() < 2 {
		return inputs;
	}
	// new ArrayList<>(inputs); ret.sort(comparator)
	let mut ret = inputs;
	tim_sort::sort_by(&mut ret, |a, b| comparator(a, b).cmp(&0));
	ret
}

// ---- comparator factories ----

/// `public static <T extends ElementMappingView> Comparator<T> compareBySrcName()`
pub fn compare_by_src_name<T: SrcNameView + 'static>() -> Comparator<T> {
	Rc::new(|a: &T, b: &T| {
		if a.is_class_mapping_view() || b.is_class_mapping_view() {
			compare_nestaware_string_string_boolean(a.src_name().as_ref(), b.src_name().as_ref(), false)
		} else {
			compare_string_string(a.src_name().as_ref(), b.src_name().as_ref())
		}
	})
}

/// `public static <T extends MemberMappingView> Comparator<T> compareBySrcNameDesc()`
pub fn compare_by_src_name_desc<T: MemberSrcDescView + 'static>() -> Comparator<T> {
	Rc::new(|a: &T, b: &T| {
		let cmp = compare_string_string(a.src_name().as_ref(), b.src_name().as_ref());
		if cmp != 0 {
			cmp
		} else {
			compare_string_string(a.src_desc().as_ref(), b.src_desc().as_ref())
		}
	})
}

/// `public static <T extends ElementMappingView> Comparator<T> compareBySrcNameShortFirst()`
pub fn compare_by_src_name_short_first<T: SrcNameView + 'static>() -> Comparator<T> {
	Rc::new(|a: &T, b: &T| {
		if a.is_class_mapping_view() || b.is_class_mapping_view() {
			compare_nestaware_string_string_boolean(a.src_name().as_ref(), b.src_name().as_ref(), true)
		} else {
			compare_short_first_string_string(a.src_name().as_ref(), b.src_name().as_ref())
		}
	})
}

/// `public static <T extends MemberMappingView> Comparator<T> compareBySrcNameDescShortFirst()`
pub fn compare_by_src_name_desc_short_first<T: MemberSrcDescView + 'static>() -> Comparator<T> {
	Rc::new(|a: &T, b: &T| {
		let cmp = compare_short_first_string_string(a.src_name().as_ref(), b.src_name().as_ref());
		if cmp != 0 {
			cmp
		} else {
			compare_string_string(a.src_desc().as_ref(), b.src_desc().as_ref())
		}
	})
}

// ---- string comparisons ----

/// `public static int compare(@Nullable String a, @Nullable String b)`
pub fn compare_string_string(a: Option<&JStr>, b: Option<&JStr>) -> i32 {
	match (a, b) {
		(Some(a), Some(b)) => ALPHANUM.compare(a, b),
		_ => compare_null_last(a, b),
	}
}

/// `public static int compare(String a, int startA, int endA, String b, int startB, int endB)`
pub fn compare_string_int_int_string_int_int(a: &JStr, start_a: i32, end_a: i32, b: &JStr, start_b: i32, end_b: i32) -> i32 {
	ALPHANUM.compare(&a.substring(start_a, end_a), &b.substring(start_b, end_b))
}

/// `public static int compareShortFirst(@Nullable String a, @Nullable String b)`
pub fn compare_short_first_string_string(a: Option<&JStr>, b: Option<&JStr>) -> i32 {
	let (Some(a), Some(b)) = (a, b) else { return compare_null_last(a, b) };
	let cmp = a.len_utf16() as i32 - b.len_utf16() as i32;
	if cmp != 0 {
		cmp
	} else {
		ALPHANUM.compare(a, b)
	}
}

/// `public static int compareShortFirst(String a, int startA, int endA, String b, int startB, int endB)`
pub fn compare_short_first_string_int_int_string_int_int(
	a: &JStr,
	start_a: i32,
	end_a: i32,
	b: &JStr,
	start_b: i32,
	end_b: i32,
) -> i32 {
	let len_a = end_a - start_a;
	let len_b = end_b - start_b;
	let ret = compare_int(len_a, len_b);
	if ret != 0 {
		ret
	} else {
		ALPHANUM.compare(&a.substring(start_a, end_a), &b.substring(start_b, end_b))
	}
}

/// `public static int compareNestaware(@Nullable String a, @Nullable String b)`
pub fn compare_nestaware_string_string(a: Option<&JStr>, b: Option<&JStr>) -> i32 {
	compare_nestaware_string_string_boolean(a, b, false)
}

/// `public static int compareShortFirstNestaware(@Nullable String a, @Nullable String b)`
pub fn compare_short_first_nestaware(a: Option<&JStr>, b: Option<&JStr>) -> i32 {
	compare_nestaware_string_string_boolean(a, b, true)
}

/// `String.indexOf(int ch, int fromIndex)` for a BMP char.
fn index_of_from(s: &JStr, ch: u16, from: i32) -> i32 {
	let units = &*s.as_utf16();
	let from = from.max(0) as usize;
	if from >= units.len() {
		return -1;
	}
	units[from..].iter().position(|&c| c == ch).map_or(-1, |i| (from + i) as i32)
}

/// `private static int compareNestaware(@Nullable String a, @Nullable String b, boolean shortFirst)`
fn compare_nestaware_string_string_boolean(a: Option<&JStr>, b: Option<&JStr>, short_first: bool) -> i32 {
	let (Some(a), Some(b)) = (a, b) else { return compare_null_last(a, b) };
	let mut pos = 0;
	loop {
		let end_a = index_of_from(a, b'$' as u16, pos);
		let end_b = index_of_from(b, b'$' as u16, pos);
		let positive_end_a = if end_a < 0 { a.len_utf16() as i32 } else { end_a };
		let positive_end_b = if end_b < 0 { b.len_utf16() as i32 } else { end_b };
		let ret = if short_first {
			compare_short_first_string_int_int_string_int_int(a, pos, positive_end_a, b, pos, positive_end_b)
		} else {
			compare_string_int_int_string_int_int(a, pos, positive_end_a, b, pos, positive_end_b)
		};
		if ret != 0 {
			return ret;
		}
		if (end_a < 0) != (end_b < 0) {
			return if end_a < 0 { -1 } else { 1 };
		}
		// JAVA: the next segment of both strings starts after a's '$'
		pos = end_a + 1;
		if pos <= 0 {
			break;
		}
	}
	0
}

/// `public static int compareNullLast(@Nullable String a, @Nullable String b)`
pub fn compare_null_last(a: Option<&JStr>, b: Option<&JStr>) -> i32 {
	match (a, b) {
		(None, None) => 0,
		(None, Some(_)) => 1,
		(Some(_), None) => -1,
		(Some(a), Some(b)) => ALPHANUM.compare(a, b),
	}
}

#[cfg(test)]
mod tests {
	//! Fixtures in `testdata/visit_order/`, produced by `VoTest.java` against mapping-io-0.8.0.jar:
	//! `expected.txt` = the visits a `MemoryMappingTree` built from `input.txt` replays under
	//! several `VisitOrder`s; `vectors.txt` = `compare` / `compareShortFirst` /
	//! `compareNestaware` / `compareShortFirstNestaware` / `compareNullLast` on fixed and random
	//! strings (UTF-16 units in hex, `-` = empty, `null`).
	use jadx_java::java::{JResult, JStr};

	use super::*;
	use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
	use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
	use crate::ext::mapping_io::tree::memory_mapping_tree::MemoryMappingTree;

	#[derive(Default)]
	struct Rec {
		log: Vec<String>,
	}

	fn opt(s: Option<&JStr>) -> String {
		s.map_or_else(|| "null".to_string(), |s| s.to_string())
	}

	impl MappingVisitor for Rec {
		fn visit_namespaces(&mut self, _s: &JStr, _d: &[JStr]) -> JResult<()> {
			Ok(())
		}
		fn visit_class(&mut self, n: &JStr) -> JResult<bool> {
			self.log.push(format!("c {}", n));
			Ok(true)
		}
		fn visit_field(&mut self, n: &JStr, d: Option<&JStr>) -> JResult<bool> {
			self.log.push(format!("\tf {} {}", n, opt(d)));
			Ok(true)
		}
		fn visit_method(&mut self, n: &JStr, d: Option<&JStr>) -> JResult<bool> {
			self.log.push(format!("\tm {} {}", n, opt(d)));
			Ok(true)
		}
		fn visit_method_arg(&mut self, a: i32, l: i32, n: Option<&JStr>) -> JResult<bool> {
			self.log.push(format!("\t\ta {} {} {}", a, l, opt(n)));
			Ok(true)
		}
		fn visit_method_var(&mut self, a: i32, l: i32, s: i32, e: i32, n: Option<&JStr>) -> JResult<bool> {
			self.log.push(format!("\t\tv {} {} {} {} {}", a, l, s, e, opt(n)));
			Ok(true)
		}
		fn visit_dst_name(&mut self, _k: MappedElementKind, _ns: i32, _n: &JStr) -> JResult<()> {
			Ok(())
		}
		fn visit_comment(&mut self, _k: MappedElementKind, _c: &JStr) -> JResult<()> {
			Ok(())
		}
	}

	/// `\uXXXX` escapes of input.txt → UTF-16
	fn unesc(s: &str) -> JStr {
		let mut units: Vec<u16> = Vec::new();
		let mut rest = s;
		while let Some(i) = rest.find("\\u") {
			units.extend(rest[..i].encode_utf16());
			units.push(u16::from_str_radix(&rest[i + 2..i + 6], 16).unwrap());
			rest = &rest[i + 6..];
		}
		units.extend(rest.encode_utf16());
		JStr::from_utf16(&units)
	}

	/// Java's `ch > 0x7e → \uxxxx` escaping of expected.txt
	fn esc(s: &str) -> String {
		let mut out = String::new();
		for u in s.encode_utf16() {
			if u > 0x7e {
				out.push_str(&format!("\\u{:04x}", u));
			} else {
				out.push(u as u8 as char);
			}
		}
		out
	}

	fn build_tree() -> MemoryMappingTree {
		let mut t = MemoryMappingTree::new();
		t.visit_namespaces(&JStr::from("src"), &[JStr::from("dst")]).unwrap();
		t.visit_content().unwrap();
		for line in include_str!("testdata/visit_order/input.txt").lines() {
			let line = unesc(line).to_string();
			let p: Vec<&str> = line.split(' ').collect();
			let s = |i: usize| JStr::from(p[i]);
			let n = |i: usize| p[i].parse::<i32>().unwrap();
			match p[0] {
				"c" => {
					t.visit_class(&s(1)).unwrap();
				}
				"f" => {
					t.visit_field(&s(1), Some(&s(2))).unwrap();
				}
				"m" => {
					t.visit_method(&s(1), Some(&s(2))).unwrap();
				}
				"a" => {
					t.visit_method_arg(n(1), n(2), Some(&s(3))).unwrap();
				}
				"v" => {
					t.visit_method_var(n(1), n(2), n(3), n(4), Some(&s(5))).unwrap();
				}
				_ => unreachable!("{}", line),
			}
		}
		t.visit_end().unwrap();
		t
	}

	#[test]
	fn visit_orders_match_mapping_io() {
		let t = build_tree();
		let orders: Vec<(&str, VisitOrder)> = vec![
			("input", VisitOrder::create_by_input_order()),
			("name", VisitOrder::create_by_name()),
			(
				"custom",
				VisitOrder::create_by_input_order()
					.classes_by_src_name_short_first()
					.field_comparator(Some(compare_by_src_name_desc_short_first()))
					.methods_by_src_name_desc()
					.method_args_by_position()
					.method_vars_by_lvt_row_index()
					.methods_first()
					.method_vars_first(),
			),
			(
				"custom2",
				VisitOrder::create_by_name()
					.field_comparator(Some(compare_by_src_name_short_first()))
					.method_comparator(Some(compare_by_src_name_short_first()))
					.methods_first()
					.fields_first()
					.method_vars_first()
					.method_args_first(),
			),
		];
		let mut out = String::new();
		for (name, order) in &orders {
			let mut r = Rec::default();
			t.accept_mapping_visitor_visit_order(&mut r, order).unwrap();
			out.push_str(&format!("== {}\n", name));
			for s in &r.log {
				out.push_str(&esc(s));
				out.push('\n');
			}
		}
		assert_eq!(out, include_str!("testdata/visit_order/expected.txt"));
	}

	fn parse_hex(s: &str) -> Option<JStr> {
		match s {
			"null" => None,
			"-" => Some(JStr::new()),
			_ => {
				let units: Vec<u16> = s.split(',').map(|h| u16::from_str_radix(h, 16).unwrap()).collect();
				Some(JStr::from_utf16(&units))
			}
		}
	}

	/// The vector lines whose strings contain the root collator's contraction `U+0308 U+0301`.
	fn has_contraction(line: &str) -> bool {
		line.contains("308,301")
	}

	fn check_vectors(select: impl Fn(&str) -> bool) -> usize {
		let mut checked = 0;
		for line in include_str!("testdata/visit_order/vectors.txt").lines() {
			if line.starts_with('#') || !select(line) {
				continue;
			}
			let f: Vec<&str> = line.split('\t').collect();
			let a = parse_hex(f[0]);
			let b = parse_hex(f[1]);
			let (a, b) = (a.as_ref(), b.as_ref());
			let expected: Vec<i32> = f[2..].iter().map(|x| x.parse().unwrap()).collect();
			let actual = vec![
				compare_string_string(a, b),
				compare_short_first_string_string(a, b),
				compare_nestaware_string_string(a, b),
				compare_short_first_nestaware(a, b),
				compare_null_last(a, b),
			];
			assert_eq!(actual, expected, "{}", line);
			checked += 1;
		}
		checked
	}

	#[test]
	fn string_comparisons_match_mapping_io() {
		assert!(check_vectors(|l| !has_contraction(l)) > 5000);
	}

	/// JDK root `RuleBasedCollator` contracts `U+0308 U+0301` (U+0344's decomposition) into the
	/// single element `0x5400`: `collator.compare("\u0308\u0301", "\u0344") == 0`.
	#[test]
	fn string_comparisons_with_contraction_match_mapping_io() {
		assert!(check_vectors(has_contraction) > 10);
	}

	#[test]
	fn sort_keeps_input_without_comparator() {
		let order = VisitOrder::create_by_input_order();
		assert!(!order.is_methods_first());
		assert!(!order.is_method_vars_first());
		let order = VisitOrder::create_by_name().methods_first().method_vars_first();
		assert!(order.is_methods_first());
		assert!(order.is_method_vars_first());
	}
}
