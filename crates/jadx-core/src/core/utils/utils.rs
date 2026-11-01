// Ported from jadx-core/src/main/java/jadx/core/utils/Utils.java

use std::collections::VecDeque;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Arc;

use crate::api::i_code_writer::ICodeWriter;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::{Ctx, JavaToString};
use crate::java::exceptions::{java_try, throw, StackTraceElement, EXCEPTION, ILLEGAL_ARGUMENT_EXCEPTION, OUT_OF_MEMORY_ERROR};
use crate::java::lang::Integer;
use crate::java::util::concurrent::{Runnable, Thread, ThreadFactory};
use crate::java::util::{HashMap, HashSet};
use crate::java::{JList, JStr, JStrBuilder, JavaHash, JavaThrowable};
use crate::jthrow;

/// Java `JadxDecompiler.class.getPackage().getName()`.
const JADX_API_PACKAGE: &str = "jadx.api";
/// Java `DepthTraversal.class.getName()`.
const STACKTRACE_STOP_CLS_NAME: &str = "jadx.core.dex.visitors.DepthTraversal";

// Java `private Utils() {}`: no instances; static methods are free functions.

pub fn clean_object_name(obj: &JStr) -> JStr {
	if obj.char_at(0) == 'L' as u16 {
		let last = (obj.len_utf16() as i32).wrapping_sub(1);
		if obj.char_at(last) == ';' as u16 {
			return obj.substring(1, last).replace(&JStr::from("/"), &JStr::from("."));
		}
	}
	obj.clone()
}

pub fn cut_object(obj: &JStr) -> JStr {
	if obj.char_at(0) == 'L' as u16 {
		return obj.substring(1, (obj.len_utf16() as i32).wrapping_sub(1));
	}
	obj.clone()
}

pub fn make_qualified_object_name(obj: &JStr) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append_char('L' as u16);
	sb.append(&obj.replace(&JStr::from("."), &JStr::from("/")));
	sb.append_char(';' as u16);
	sb.build()
}

pub fn smali_name_to_java_name(desc_string: &JStr) -> JStr {
	if desc_string.is_empty() {
		return desc_string.clone();
	}

	let java_name: JStr;
	let c = desc_string.char_at(0);
	if c == 'V' as u16 {
		java_name = JStr::from("void");
	} else if c == 'Z' as u16 {
		java_name = JStr::from("boolean");
	} else if c == 'C' as u16 {
		java_name = JStr::from("char");
	} else if c == 'B' as u16 {
		java_name = JStr::from("byte");
	} else if c == 'S' as u16 {
		java_name = JStr::from("short");
	} else if c == 'I' as u16 {
		java_name = JStr::from("int");
	} else if c == 'F' as u16 {
		java_name = JStr::from("float");
	} else if c == 'J' as u16 {
		java_name = JStr::from("long");
	} else if c == 'D' as u16 {
		java_name = JStr::from("double");
	} else if c == 'L' as u16 {
		java_name = clean_object_name_with_inner_class(desc_string);
	} else if c == '[' as u16 {
		// Java: String.format("%s[]", smaliNameToJavaName(descString.substring(1, descString.length())))
		let inner = smali_name_to_java_name(&desc_string.substring(1, desc_string.len_utf16() as i32));
		let mut sb = JStrBuilder::new();
		sb.append(&inner).append_str("[]");
		java_name = sb.build();
	} else {
		java_name = desc_string.clone();
	}
	java_name
}

fn clean_object_name_with_inner_class(obj: &JStr) -> JStr {
	// Probably can just update the Utils.cleanObjectName method?
	let result = clean_object_name(obj);
	result.replace(&JStr::from("$"), &JStr::from("."))
}

pub fn java_name_to_smali_name(desc_string: &JStr) -> JStr {
	if desc_string.is_empty() {
		return desc_string.clone();
	}

	if desc_string.ends_with(&JStr::from("[]")) {
		// Java: String.format("[%s", javaNameToSmaliName(descString.substring(0, descString.length() - 2)))
		let inner = java_name_to_smali_name(
			&desc_string.substring(0, (desc_string.len_utf16() as i32).wrapping_sub(2)),
		);
		let mut sb = JStrBuilder::new();
		sb.append_char('[' as u16).append(&inner);
		return sb.build();
	}

	let java_name: JStr;
	if *desc_string == "void" {
		java_name = JStr::from("V");
	} else if *desc_string == "boolean" {
		java_name = JStr::from("Z");
	} else if *desc_string == "char" {
		java_name = JStr::from("C");
	} else if *desc_string == "byte" {
		java_name = JStr::from("B");
	} else if *desc_string == "short" {
		java_name = JStr::from("S");
	} else if *desc_string == "int" {
		java_name = JStr::from("I");
	} else if *desc_string == "float" {
		java_name = JStr::from("F");
	} else if *desc_string == "long" {
		java_name = JStr::from("J");
	} else if *desc_string == "double" {
		java_name = JStr::from("D");
	} else {
		java_name = make_qualified_object_name(desc_string);
	}
	java_name
}

pub fn str_repeat(str: &JStr, count: i32) -> JStr {
	if count < 1 {
		return JStr::new();
	}
	if count == 1 {
		return str.clone();
	}
	let mut sb = JStrBuilder::new();
	for _i in 0..count {
		sb.append(str);
	}
	sb.build()
}

/// Java `listToString(Iterable<?> objects)`.
pub fn list_to_string_iterable<'a, T: JavaToString + 'a>(
	cx: &Ctx<'_>,
	objects: impl IntoIterator<Item = &'a T>,
) -> JStr {
	list_to_string_iterable_string(cx, objects, &JStr::from(", "))
}

/// Java `listToString(Iterable<?> objects, String joiner)`.
pub fn list_to_string_iterable_string<'a, T: JavaToString + 'a>(
	cx: &Ctx<'_>,
	objects: impl IntoIterator<Item = &'a T>,
	joiner: &JStr,
) -> JStr {
	// JAVA: `objects == null` -> "" unreachable — callers pass non-null iterables (PORTING.md
	// resolved question 3); the null case is not representable here.
	list_to_string_iterable_string_function(objects, joiner, |o: &T| o.java_to_string(cx))
}

/// Java `<T> listToString(Iterable<T> objects, Function<T, String> toStr)`.
///
/// `T` is the iterator's item (`&X` for slices / lists, `(&K, &V)` for map entry iteration).
/// Callers without a `Ctx` use this overload with the element's tier method
/// (`|t| t.java_to_string_no_cx()`): `Objects::toString` equals `toString()` for non-null values.
pub fn list_to_string_iterable_function<T>(
	objects: impl IntoIterator<Item = T>,
	to_str: impl FnMut(T) -> JStr,
) -> JStr {
	list_to_string_iterable_string_function(objects, &JStr::from(", "), to_str)
}

/// Java `<T> listToString(Iterable<T> objects, String joiner, Function<T, String> toStr)`.
pub fn list_to_string_iterable_string_function<T>(
	objects: impl IntoIterator<Item = T>,
	joiner: &JStr,
	to_str: impl FnMut(T) -> JStr,
) -> JStr {
	let mut sb = JStrBuilder::new();
	list_to_string_string_builder_iterable_string_function(&mut sb, objects, joiner, to_str);
	sb.build()
}

/// Java `<T> listToString(StringBuilder sb, Iterable<T> objects, String joiner)`.
pub fn list_to_string_string_builder_iterable_string<'a, T: JavaToString + 'a>(
	cx: &Ctx<'_>,
	sb: &mut JStrBuilder,
	objects: impl IntoIterator<Item = &'a T>,
	joiner: &JStr,
) {
	list_to_string_string_builder_iterable_string_function(sb, objects, joiner, |o: &T| o.java_to_string(cx));
}

/// Java `<T> listToString(StringBuilder sb, Iterable<T> objects, String joiner, Function<T, String> toStr)`.
pub fn list_to_string_string_builder_iterable_string_function<T>(
	sb: &mut JStrBuilder,
	objects: impl IntoIterator<Item = T>,
	joiner: &JStr,
	mut to_str: impl FnMut(T) -> JStr,
) {
	// JAVA: `objects == null` -> return unreachable — callers pass non-null iterables (PORTING.md
	// resolved question 3).
	let mut it = objects.into_iter();
	if let Some(first) = it.next() {
		sb.append(&to_str(first));
	}
	for next in it {
		sb.append(joiner).append(&to_str(next));
	}
}

/// Java `<T> arrayToStr(T[] arr)` (`String.valueOf` per element). Needs `cx` for the generic
/// element `toString` (resolved question 11); there is no Java `Function` overload, so a caller
/// with only `root` / nothing has no cx-free path here (reported as a guide gap).
pub fn array_to_str<T: JavaToString>(cx: &Ctx<'_>, arr: &[T]) -> JStr {
	// JAVA: `arr == null` -> len 0 unreachable — callers pass non-null arrays.
	let len = arr.len();
	if len == 0 {
		return JStr::new();
	}
	let mut sb = JStrBuilder::new();
	sb.append(&arr[0].java_to_string(cx));
	for i in 1..len {
		sb.append_str(", ").append(&arr[i].java_to_string(cx));
	}
	sb.build()
}

pub fn concat_strings(list: &[JStr]) -> JStr {
	// JAVA: isEmpty(list) also covers `list == null`, unreachable here (non-null slice).
	if list.is_empty() {
		return JStr::new();
	}
	if list.len() == 1 {
		return list[0].clone();
	}
	let mut sb = JStrBuilder::new();
	for s in list {
		sb.append(s);
	}
	sb.build()
}

/// Java `currentStackTrace()`: `getStackTrace(new Exception())`.
pub fn current_stack_trace() -> JStr {
	get_stack_trace_throwable(&JavaThrowable::without_message(&crate::java::exceptions::EXCEPTION))
}

/// Java `currentStackTrace(int skipFrames)`.
pub fn current_stack_trace_int(skip_frames: i32) -> JStr {
	let e = JavaThrowable::without_message(&crate::java::exceptions::EXCEPTION);
	let stack_trace = e.get_stack_trace();
	let len = stack_trace.len() as i32;
	if skip_frames < len {
		// JAVA: Arrays.copyOfRange(stackTrace, skipFrames, len); a negative skip would throw.
		e.set_stack_trace(stack_trace[skip_frames.max(0) as usize..].to_vec());
	}
	get_stack_trace_throwable(&e)
}

pub fn get_full_stack_trace(throwable: &JavaThrowable) -> JStr {
	get_stack_trace_throwable_boolean(throwable, false)
}

/// Java `getStackTrace(Throwable throwable)`.
pub fn get_stack_trace_throwable(throwable: &JavaThrowable) -> JStr {
	get_stack_trace_throwable_boolean(throwable, true)
}

/// Java `private static String getStackTrace(Throwable throwable, boolean filter)`.
fn get_stack_trace_throwable_boolean(throwable: &JavaThrowable, filter: bool) -> JStr {
	// JAVA: `throwable == null` -> "" unreachable — callers pass a caught exception (PORTING.md
	// resolved question 3).
	let mut sw = JStrBuilder::new();
	if filter {
		filter_recursive(throwable);
	}
	print_stack_trace(throwable, &mut |c: u16| {
		sw.append_char(c);
	});
	sw.build()
}

pub fn append_stack_trace<W: ICodeWriter + ?Sized>(code: &mut W, throwable: &JavaThrowable) {
	// JAVA: `throwable == null` -> return unreachable — callers pass a caught exception.
	code.start_line();
	// Java: anonymous OutputStream whose write(int b) maps each char into the code writer.
	// JAVA: PrintWriter(w, true, UTF_8) encodes to UTF-8 bytes and `write` casts each byte to char;
	// non-ASCII text is therefore emitted byte-by-byte. Reproduced below by encoding to UTF-8.
	// JAVA: the encoder hands bytes to OutputStream.write(byte[], int, int), whose default loop
	// calls write(b[i]) with the signed byte widened to int, so `(char) b` is 0xFF80..0xFFFF for
	// bytes 0x80..0xFF: sign-extend before the char cast.
	let mut w = |b: u8| {
		let c = (b as i8) as i32 as u16;
		if c == '\n' as u16 {
			code.start_line();
		} else if c == '\r' as u16 {
			// ignore
		} else {
			code.add_char(c);
		}
	};
	filter_recursive(throwable);
	let mut units: Vec<u16> = Vec::new();
	print_stack_trace(throwable, &mut |c: u16| units.push(c));
	// UTF-8 encoding (PrintWriter with StandardCharsets.UTF_8; lone surrogates become '?').
	for ch in char::decode_utf16(units.iter().copied()) {
		let ch = ch.unwrap_or('?');
		let mut buf = [0u8; 4];
		for b in ch.encode_utf8(&mut buf).bytes() {
			w(b);
		}
	}
	// pw.flush(): nothing buffered.
}

/// Java `throwable.printStackTrace(pw)`: `toString()`, one `\tat <frame>` line per frame, then each
/// cause as `Caused by: ...` with the frames shared with the enclosing trace folded into
/// `\t... N more` (`Throwable.printEnclosedStackTrace`). Line separator is `\n`.
/// Frames come from the shadow Java stack (DIVERGENCES.md `Utils.getStackTrace`). Suppressed
/// exceptions are never added by the port; the dejaVu cycle check cannot trigger (causes are owned).
fn print_stack_trace(th: &JavaThrowable, out: &mut dyn FnMut(u16)) {
	fn emit(s: &str, out: &mut dyn FnMut(u16)) {
		for c in s.encode_utf16() {
			out(c);
		}
	}
	fn emit_j(s: &JStr, out: &mut dyn FnMut(u16)) {
		for &c in s.as_utf16() {
			out(c);
		}
	}
	emit_j(&throwable_to_string(th), out);
	out('\n' as u16);
	let mut trace = th.get_stack_trace();
	for el in &trace {
		emit(&format!("\tat {}", el), out);
		out('\n' as u16);
	}
	let mut cause = th.cause.as_deref();
	while let Some(c) = cause {
		// Java `printEnclosedStackTrace(s, enclosingTrace, CAUSE_CAPTION, "", dejaVu)`.
		let c_trace = c.get_stack_trace();
		let mut m = c_trace.len() as isize - 1;
		let mut n = trace.len() as isize - 1;
		while m >= 0 && n >= 0 && c_trace[m as usize] == trace[n as usize] {
			m -= 1;
			n -= 1;
		}
		let frames_in_common = c_trace.len() as isize - 1 - m;
		emit("Caused by: ", out);
		emit_j(&throwable_to_string(c), out);
		out('\n' as u16);
		for el in &c_trace[..(m + 1) as usize] {
			emit(&format!("\tat {}", el), out);
			out('\n' as u16);
		}
		if frames_in_common != 0 {
			emit(&format!("\t... {} more", frames_in_common), out);
			out('\n' as u16);
		}
		trace = c_trace;
		cause = c.cause.as_deref();
	}
}

/// Java `Throwable.toString()`: `<fqcn>` or `<fqcn>: <message>` (UTF-16 preserved).
// Same text as `impl Display for JavaThrowable` in crate::java::exceptions, but that Display maps
// lone surrogates to U+FFFD while Java's StringWriter keeps them; kept as JStr until the shared
// core offers a `JavaThrowable::to_jstring` (guide gap).
fn throwable_to_string(th: &JavaThrowable) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append_str(th.class.name);
	if let Some(m) = th.get_message() {
		sb.append_str(": ").append(m);
	}
	sb.build()
}

fn filter_recursive(th: &JavaThrowable) {
	// Java: try { filter(th); } catch (Exception e) { /* ignore filter exceptions */ }
	filter(th);
	if let Some(cause) = th.cause.as_deref() {
		filter_recursive(cause);
	}
}

fn filter(th: &JavaThrowable) {
	let stack_trace = th.get_stack_trace();
	let length = stack_trace.len();
	let mut prev_element = None;
	for i in 0..length {
		let stack_trace_element = stack_trace[i];
		let cls_name = stack_trace_element.get_class_name();
		if cls_name == STACKTRACE_STOP_CLS_NAME
			|| cls_name.starts_with(JADX_API_PACKAGE)
			|| prev_element == Some(stack_trace_element)
		{
			set_filtered_trace(th, &stack_trace, i);
			return;
		}
		prev_element = Some(stack_trace_element);
	}
	// stop condition not found -> just cut tail to any jadx class
	for i in (0..length).rev() {
		let cls_name = stack_trace[i].get_class_name();
		if cls_name.starts_with("jadx.") {
			if cls_name.starts_with("jadx.tests.") {
				continue;
			}
			set_filtered_trace(th, &stack_trace, i);
			return;
		}
	}
	// DIVERGENCE: Java leaves a trace without any jadx frame as is; the port can't verify such a
	// chain (see below), so it prints no frames.
	if length != 0 {
		th.set_stack_trace(Vec::new());
	}
}

/// Java `th.setStackTrace(Arrays.copyOfRange(stackTrace, 0, cut))`.
/// DIVERGENCE (DIVERGENCES.md `Utils.getStackTrace`): the shadow stack holds only the frames that
/// ported methods push, so the frames are kept only when `stackTrace[0..=cut]` (the printed frames
/// plus the frame that calls the last of them) is a complete Java call chain from the throw site;
/// otherwise no frames are printed, rather than a trace with gaps.
fn set_filtered_trace(th: &JavaThrowable, stack_trace: &[StackTraceElement], cut: usize) {
	if crate::java::exceptions::is_complete_chain(stack_trace, cut) {
		th.set_stack_trace(stack_trace[..cut].to_vec());
	} else {
		th.set_stack_trace(Vec::new());
	}
}

/// Java `collectionMap(Collection<T> list, Function<T, R> mapFunc)`: any collection, iterated in
/// its own (Java) order; `T` is the iterator's item (`&X` for slices / lists / `set.iter()`).
pub fn collection_map<T, R>(list: impl IntoIterator<Item = T>, mut map_func: impl FnMut(T) -> R) -> JList<R> {
	// JAVA: `list == null` unreachable (non-null collection).
	let mut it = list.into_iter().peekable();
	if it.peek().is_none() {
		return JList::empty_list();
	}
	let mut result = JList::with_capacity(it.size_hint().0);
	for t in it {
		result.add(map_func(t));
	}
	result
}

/// `mapFunc` returning Java `null` → `None` (skipped).
pub fn collection_map_no_null<T, R>(
	list: impl IntoIterator<Item = T>,
	mut map_func: impl FnMut(T) -> Option<R>,
) -> JList<R> {
	// JAVA: `list == null` unreachable (non-null collection).
	let mut it = list.into_iter().peekable();
	if it.peek().is_none() {
		return JList::empty_list();
	}
	let mut result = JList::with_capacity(it.size_hint().0);
	for t in it {
		let r = map_func(t);
		if let Some(r) = r {
			result.add(r);
		}
	}
	result
}

/// Java `t == element` (reference identity). `T: Copy + Eq` admits ID types (arena IDs compare by
/// ID: PORTING.md "Identity and equality") and keeps out `Shared` handles / value types, whose
/// `==` would silently be Java `equals`.
pub fn contains_in_list_by_ref<T: Copy + Eq>(list: &[T], element: &T) -> bool {
	// JAVA: isEmpty(list) also covers `list == null`, unreachable here.
	if list.is_empty() {
		return false;
	}
	for t in list {
		if t == element {
			return true;
		}
	}
	false
}

/// Java `t == element` (reference identity); see `contains_in_list_by_ref`.
pub fn index_in_list_by_ref<T: Copy + Eq>(list: &[T], element: &T) -> i32 {
	// JAVA: `list == null` unreachable (non-null slice).
	if list.is_empty() {
		return -1;
	}
	let size = list.len();
	for i in 0..size {
		let t = &list[i];
		if t == element {
			return i as i32;
		}
	}
	-1
}

pub fn lock_list<T>(list: JList<T>) -> JList<T> {
	if list.is_empty() {
		return JList::empty_list();
	}
	if list.len() == 1 {
		let first = list.into_items().into_iter().next().expect("size == 1");
		return JList::singleton_list(first);
	}
	// Java: new ImmutableList<>(list). JList's unmodifiable kind is the shared-core stand-in: its
	// mutators throw UnsupportedOperationException like ImmutableList's. (ImmutableList.toString
	// is "ImmutableList{[..]}"; no output path prints a locked list.)
	JList::unmodifiable(list.into_items())
}

/// Sub list from startIndex (inclusive) to list end
///
/// Java returns the list itself, `Collections.emptyList()` or a `subList` view: all read-only
/// views of the caller's list here.
pub fn list_tail<T>(list: &[T], start_index: i32) -> &[T] {
	if start_index == 0 {
		return list;
	}
	let size = list.len() as i32;
	if start_index >= size {
		return &[];
	}
	&list[start_index as usize..size as usize]
}

/// Java returns `first`/`second` itself when the other is empty (aliasing); here the lists are
/// moved in and the same list is moved back out.
pub fn merge_lists<T>(first: JList<T>, second: JList<T>) -> JList<T> {
	// JAVA: isEmpty also covers null, unreachable here.
	if first.is_empty() {
		return second;
	}
	if second.is_empty() {
		return first;
	}
	let mut result = JList::with_capacity(first.len() + second.len());
	result.add_all(first.into_items());
	result.add_all(second.into_items());
	result
}

pub fn merge_sets<T: JavaHash + Eq + Clone>(first: HashSet<T>, second: HashSet<T>) -> HashSet<T> {
	// JAVA: isEmpty also covers null, unreachable here.
	if first.is_empty() {
		return second;
	}
	if second.is_empty() {
		return first;
	}
	let mut result = HashSet::with_capacity(first.len() + second.len());
	for t in first.iter() {
		result.add(t.clone());
	}
	for t in second.iter() {
		result.add(t.clone());
	}
	result
}

/// Java returns `Collections.unmodifiableMap(result)`; callers only read it.
pub fn new_const_string_map(parameters: &[JStr]) -> HashMap<JStr, JStr> {
	let len = parameters.len() as i32;
	if len == 0 {
		// Java: Collections.emptyMap()
		return HashMap::new();
	}
	if len % 2 != 0 {
		jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Incorrect arguments count: {}", len);
	}
	let mut result = HashMap::with_capacity((len / 2) as usize);
	let mut i = 0;
	while i < len - 1 {
		result.insert(parameters[i as usize].clone(), parameters[(i + 1) as usize].clone());
		i += 2;
	}
	result
}

/// Merge two maps. Return HashMap as result. Second map will override values from first map.
pub fn merge_maps<K: JavaHash + Eq + Clone, V: Clone>(first: HashMap<K, V>, second: HashMap<K, V>) -> HashMap<K, V> {
	// JAVA: isEmpty also covers null, unreachable here.
	if first.is_empty() {
		return second;
	}
	if second.is_empty() {
		return first;
	}
	let mut result = HashMap::with_capacity(first.len() + second.len());
	for (k, v) in first.iter() {
		result.insert(k.clone(), v.clone());
	}
	for (k, v) in second.iter() {
		result.insert(k.clone(), v.clone());
	}
	result
}

/// Build map from list of values with value to key mapping function
/// <br>
/// Similar to:
/// <br>
/// `list.stream().collect(Collectors.toMap(mapKey, Function.identity()));`
pub fn group_by<K: JavaHash + Eq, V: Clone>(list: &[V], mut map_key: impl FnMut(&V) -> K) -> HashMap<K, V> {
	let mut map = HashMap::with_capacity(list.len());
	for v in list {
		map.insert(map_key(v), v.clone());
	}
	map
}

/// Simple DFS visit for tree (cycles not allowed)
pub fn tree_dfs_visit<T, C: IntoIterator<Item = T>>(
	root: T,
	children_provider: impl FnMut(&T) -> C,
	visitor: impl FnMut(&T),
) {
	multi_root_tree_dfs_visit(vec![root], children_provider, visitor);
}

pub fn multi_root_tree_dfs_visit<T, C: IntoIterator<Item = T>>(
	roots: impl IntoIterator<Item = T>,
	mut children_provider: impl FnMut(&T) -> C,
	mut visitor: impl FnMut(&T),
) {
	let mut queue: VecDeque<T> = roots.into_iter().collect();
	loop {
		let current = queue.pop_back();
		let Some(current) = current else {
			return;
		};
		visitor(&current);
		for child in children_provider(&current) {
			queue.push_back(child);
		}
	}
}

/// Java `getOne(@Nullable List<T> list)`.
pub fn get_one_list<T>(list: Option<&[T]>) -> Option<&T> {
	match list {
		Some(list) if list.len() == 1 => Some(&list[0]),
		_ => None,
	}
}

/// Java `getOne(@Nullable Collection<T> collection)`: any collection (`set.iter()`, a list, ...).
/// `size() != 1` is checked by iterating at most two elements (read-only, same result).
pub fn get_one_collection<I: IntoIterator>(collection: Option<I>) -> Option<I::Item> {
	let Some(collection) = collection else {
		return None;
	};
	let mut it = collection.into_iter();
	let first = it.next()?;
	if it.next().is_some() {
		// size() > 1
		return None;
	}
	Some(first)
}

pub fn is_set_contains_any<T: JavaHash + Eq>(input_set: &HashSet<T>, search_keys: &HashSet<T>) -> bool {
	for t in input_set.iter() {
		if search_keys.contains(t) {
			return true;
		}
	}
	false
}

/// Java `first(List<T> list)`.
pub fn first_list<T>(list: &[T]) -> Option<&T> {
	if list.is_empty() {
		return None;
	}
	Some(&list[0])
}

/// Java `first(Iterable<T> list)`.
pub fn first_iterable<I: IntoIterator>(list: I) -> Option<I::Item> {
	let mut it = list.into_iter();
	it.next()
}

/// Java `last(List<T> list)`.
pub fn last_list<T>(list: &[T]) -> Option<&T> {
	if list.is_empty() {
		return None;
	}
	Some(&list[list.len() - 1])
}

/// Java `last(Iterable<T> list)`.
pub fn last_iterable<I: IntoIterator>(list: I) -> Option<I::Item> {
	let mut it = list.into_iter();
	let mut next = it.next()?;
	loop {
		match it.next() {
			Some(n) => next = n,
			None => return Some(next),
		}
	}
}

pub fn get_or_else<T>(obj: Option<T>, default_obj: T) -> T {
	match obj {
		None => default_obj,
		Some(obj) => obj,
	}
}

/// Java `isEmpty(Collection<T> col)`: null-tolerant; any collection (`Option<&[T]>`,
/// `Some(set.iter())`, ...). Emptiness is read by peeking one element (read-only).
pub fn is_empty_collection<I: IntoIterator>(col: Option<I>) -> bool {
	match col {
		None => true,
		Some(col) => col.into_iter().next().is_none(),
	}
}

/// Java `notEmpty(Collection<T> col)`.
pub fn not_empty_collection<I: IntoIterator>(col: Option<I>) -> bool {
	match col {
		Some(col) => col.into_iter().next().is_some(),
		None => false,
	}
}

/// Java `isEmpty(Map<K, V> map)`.
pub fn is_empty_map<K: JavaHash + Eq, V>(map: Option<&HashMap<K, V>>) -> bool {
	match map {
		None => true,
		Some(map) => map.is_empty(),
	}
}

/// Java `isEmpty(T[] arr)`.
pub fn is_empty_t_arr<T>(arr: Option<&[T]>) -> bool {
	match arr {
		None => true,
		Some(arr) => arr.is_empty(),
	}
}

/// Java `notEmpty(T[] arr)`.
pub fn not_empty_t_arr<T>(arr: Option<&[T]>) -> bool {
	match arr {
		Some(arr) => !arr.is_empty(),
		None => false,
	}
}

pub fn check_thread_interrupt() {
	if Thread::current_thread().is_interrupted() {
		jthrow!(JADX_RUNTIME_EXCEPTION, "Thread interrupted");
	}
}

pub fn simple_thread_factory(name: &JStr) -> SimpleThreadFactory {
	SimpleThreadFactory::new(name.clone())
}

/// Java `private static final AtomicInteger POOL` of `SimpleThreadFactory`.
// JAVA: static mutable state; kept as a process-wide atomic (it only numbers thread names).
static POOL: AtomicI32 = AtomicI32::new(0);

/// Java `private static final class SimpleThreadFactory implements ThreadFactory`.
pub struct SimpleThreadFactory {
	number: AtomicI32,
	name: JStr,
}

impl SimpleThreadFactory {
	fn new(name: JStr) -> SimpleThreadFactory {
		SimpleThreadFactory { number: AtomicI32::new(0), name }
	}
}

impl ThreadFactory for SimpleThreadFactory {
	/// Java `Thread newThread(@NotNull Runnable r)`.
	fn new_thread(&self, r: Runnable) -> Thread {
		let mut thread_name = JStrBuilder::new();
		thread_name
			.append_str("jadx-")
			.append(&self.name)
			.append_char('-' as u16)
			.append_str(&POOL.fetch_add(1, Ordering::SeqCst).wrapping_add(1).to_string())
			.append_char('-' as u16)
			.append_str(&self.number.fetch_add(1, Ordering::SeqCst).wrapping_add(1).to_string());
		let thread = Thread::new_runnable_string(r, thread_name.build());
		// thread.setUncaughtExceptionHandler(EXC_HANDLER)
		thread.set_uncaught_exception_handler(Some(Arc::new(|th: &Thread, e: &JavaThrowable| {
			EXC_HANDLER.uncaught_exception(th, e)
		})));
		thread
	}
}

/// Java `private static final SimpleUncaughtExceptionHandler EXC_HANDLER`.
static EXC_HANDLER: SimpleUncaughtExceptionHandler = SimpleUncaughtExceptionHandler;

/// Java `private static class SimpleUncaughtExceptionHandler implements Thread.UncaughtExceptionHandler`.
pub struct SimpleUncaughtExceptionHandler;

impl SimpleUncaughtExceptionHandler {
	/// Java `void uncaughtException(Thread thread, Throwable e)`.
	pub fn uncaught_exception(&self, thread: &Thread, e: &JavaThrowable) {
		if e.is_instance_of(&OUT_OF_MEMORY_ERROR) {
			thread.interrupt();
			tracing::error!("OutOfMemoryError in thread: {}, forcing interrupt", thread.get_name());
		} else {
			tracing::error!("Uncaught thread exception, thread: {}\n{}", thread.get_name(), get_full_stack_trace(e));
		}
	}
}

/// @deprecated env vars shouldn't be used in core modules.
///             Prefer to parse in `app` (use JadxCommonEnv from 'app-commons') and set in jadx args.
#[deprecated]
pub fn get_env_var_bool(var_name: &JStr, def_value: bool) -> bool {
	// JAVA: System.getenv decodes with the platform charset; non-Unicode values are decoded lossily.
	let str_value: Option<JStr> =
		std::env::var_os(var_name.to_string_lossy()).map(|v| JStr::from(v.to_string_lossy().into_owned()));
	let Some(str_value) = str_value else {
		return def_value;
	};
	str_value.equals_ignore_case(&JStr::from("true"))
}

/// @deprecated env vars shouldn't be used in core modules.
///             Prefer to parse in `app` (use JadxCommonEnv from 'app-commons') and set in jadx args.
#[deprecated]
pub fn get_env_var_int(var_name: &JStr, def_value: i32) -> i32 {
	let str_value: Option<JStr> =
		std::env::var_os(var_name.to_string_lossy()).map(|v| JStr::from(v.to_string_lossy().into_owned()));
	let Some(str_value) = str_value else {
		return def_value;
	};
	// NumberFormatException (unchecked) unwinds as in Java.
	Integer::parse_int(&str_value)
}

pub fn safe_parse_int(value: Option<&JStr>, def_value: i32) -> i32 {
	let Some(value) = value.filter(|v| !v.is_empty()) else {
		return def_value;
	};
	match java_try(|| Ok(Integer::parse_int(value))) {
		Ok(v) => v,
		Err(e) if e.is_instance_of(&EXCEPTION) => def_value,
		// not an Exception (an Error): unchecked, propagates as in Java
		Err(e) => throw(e),
	}
}

pub fn safe_parse_integer(value: Option<&JStr>) -> Option<i32> {
	let Some(value) = value.filter(|v| !v.is_empty()) else {
		return None;
	};
	match java_try(|| Ok(Integer::parse_int(value))) {
		Ok(v) => Some(v),
		Err(e) if e.is_instance_of(&EXCEPTION) => None,
		// not an Exception (an Error): unchecked, propagates as in Java
		Err(e) => throw(e),
	}
}
