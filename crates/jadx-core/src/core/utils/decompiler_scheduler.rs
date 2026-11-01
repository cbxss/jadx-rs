// Ported from jadx-core/src/main/java/jadx/core/utils/DecompilerScheduler.java

use std::cmp::Ordering;

use crate::api::i_decompile_scheduler::IDecompileScheduler;
use crate::api::java_class::JavaClass;
use crate::core::dex::nodes::class_node::{ClassNode, ClassNodeKey};
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::utils;
use crate::java::exceptions::{java_try, BOOTSTRAP_METHOD_ERROR, EXCEPTION, STACK_OVERFLOW_ERROR};
use crate::java::lang::System;
use crate::java::util::HashSet;
use crate::java::{JList, JStr, JStrBuilder};
use crate::jthrow;

// Java LOG (slf4j) is represented by the tracing calls at their original use sites.

const MERGED_BATCH_SIZE: i32 = 16;
const DEBUG_BATCHES: bool = false;

/// Java `public class DecompilerScheduler implements IDecompileScheduler` (stateless, implicit
/// default constructor).
#[derive(Debug, Default)]
pub struct DecompilerScheduler;

impl DecompilerScheduler {
	/// Java implicit default constructor `DecompilerScheduler()`.
	pub fn new() -> DecompilerScheduler {
		DecompilerScheduler
	}

	/// Put classes with many dependencies at the end.
	/// Build batches for dependencies of single class to avoid locking from another thread.
	pub fn internal_batches(&self, root: &mut RootNode, classes: &JList<JavaClass>) -> JList<JList<JavaClass>> {
		let deps = sum_dependencies(root, classes);
		// Set<JavaClass> keyed by JavaClass.equals/hashCode = ClassNode.equals/hashCode of `cls`
		let mut added: HashSet<ClassNodeKey> = HashSet::with_capacity(classes.len());
		// Comparator<JavaClass> cmpDepSize = Comparator.comparingInt(JavaClass::getTotalDepsCount);
		let mut result: JList<JList<JavaClass>> = JList::new();
		let mut merged_batch: JList<JavaClass> = JList::with_capacity(MERGED_BATCH_SIZE as usize);
		for dep_info in &deps {
			let cls = dep_info.get_cls().clone();
			if !added.add(ClassNodeKey::of(root, cls.get_class_node())) {
				continue;
			}
			let deps_size = cls.get_total_deps_count(root);
			if deps_size == 0 {
				// add classes without dependencies in merged batch
				merged_batch.add(cls);
				if merged_batch.len() as i32 >= MERGED_BATCH_SIZE {
					result.add(merged_batch);
					merged_batch = JList::with_capacity(MERGED_BATCH_SIZE as usize);
				}
			} else {
				let mut batch: JList<JavaClass> = JList::new();
				for dep in cls.get_dependencies(root) {
					let top_dep = dep.get_top_parent_class(root);
					let top_dep_key = ClassNodeKey::of(root, top_dep.get_class_node());
					if !added.contains(&top_dep_key) {
						batch.add(top_dep);
						added.add(top_dep_key);
					}
				}
				{
					let root_ref: &RootNode = root;
					batch.sort_by(|a, b| a.get_total_deps_count(root_ref).cmp(&b.get_total_deps_count(root_ref)));
				}
				batch.add(cls);
				result.add(utils::lock_list(batch));
			}
		}
		if !merged_batch.is_empty() {
			result.add(merged_batch);
		}
		if DEBUG_BATCHES {
			self.dump_batches_stats(root, classes, &result, &deps);
		}
		result
	}

	fn dump_batches_stats(
		&self,
		root: &RootNode,
		classes: &JList<JavaClass>,
		result: &JList<JList<JavaClass>>,
		deps: &JList<DepInfo>,
	) {
		let cls_in_batches: i32 = result.iter().map(|l| l.len() as i32).fold(0i32, |a, b| a.wrapping_add(b));
		let avg: f64 = if result.is_empty() {
			-1.0
		} else {
			// IntStream.average(): sum as long, divided as double
			let sum: i64 = result.iter().map(|l| l.len() as i64).sum();
			sum as f64 / result.len() as f64
		};
		let max_single_deps: i32 = classes.iter().map(|c| c.get_total_deps_count(root)).max().unwrap_or(-1);
		let max_sub_deps: i32 = deps.iter().map(|d| d.get_deps_count()).max().unwrap_or(-1);
		// JAVA: String.format("%.2f", avg) rounds HALF_UP; Rust `{:.2}` rounds exact ties to even
		// (debug-only code, DEBUG_BATCHES is false)
		tracing::info!(
			"Batches stats:\n input classes: {},\n classes in batches: {},\n batches: {},\n average batch size: {},\n max single deps count: {},\n max sub deps count: {}",
			classes.len(),
			cls_in_batches,
			result.len(),
			format!("{:.2}", avg),
			max_single_deps,
			max_sub_deps
		);
	}
}

impl IDecompileScheduler for DecompilerScheduler {
	fn build_batches(&self, root: &mut RootNode, classes: &JList<JavaClass>) -> JList<JList<JavaClass>> {
		let r = java_try(|| {
			let start: i64 = System::current_time_millis();
			let result = self.internal_batches(root, classes);
			if tracing::enabled!(tracing::Level::DEBUG) {
				tracing::debug!(
					"Build decompilation batches in {}ms for {} classes",
					System::current_time_millis() - start,
					classes.len()
				);
			}
			if DEBUG_BATCHES {
				check(&result, classes);
			}
			Ok(result)
		});
		match r {
			Ok(result) => return result,
			Err(e) if e.is_instance_of(&STACK_OVERFLOW_ERROR) || e.is_instance_of(&BOOTSTRAP_METHOD_ERROR) => {
				tracing::warn!("Stack overflow while building decompile batches, continue with fallback");
			}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				tracing::warn!(error = %e, "Build batches failed (continue with fallback)");
			}
			Err(e) => return e.rethrow::<JList<JList<JavaClass>>>().expect("unchecked rethrow unwinds"),
		}
		build_fallback(root, classes)
	}
}

fn sum_dependencies(root: &mut RootNode, classes: &JList<JavaClass>) -> JList<DepInfo> {
	let mut deps: JList<DepInfo> = JList::with_capacity(classes.len());
	for cls in classes {
		let mut count: i32 = 0;
		for dep in cls.get_dependencies(root) {
			count = count.wrapping_add(1i32.wrapping_add(dep.get_total_deps_count(root)));
		}
		deps.add(DepInfo::new(cls.clone(), count));
	}
	{
		let root_ref: &RootNode = root;
		// Collections.sort(deps): stable, by DepInfo.compareTo
		deps.sort_by(|a, b| a.compare_to(root_ref, b));
	}
	deps
}

/// Java `private static final class DepInfo implements Comparable<DepInfo>`.
/// `compareTo` reads the root (`ClassNode.compareTo`), so it is a method taking `root` used with
/// `sort_by` instead of `Ord`.
#[derive(Debug, Clone)]
struct DepInfo {
	cls: JavaClass,
	deps_count: i32,
}

impl DepInfo {
	fn new(cls: JavaClass, deps_count: i32) -> DepInfo {
		DepInfo { cls, deps_count }
	}

	pub fn get_cls(&self) -> &JavaClass {
		&self.cls
	}

	pub fn get_deps_count(&self) -> i32 {
		self.deps_count
	}

	pub fn compare_to(&self, root: &RootNode, o: &DepInfo) -> Ordering {
		let deps = self.deps_count.cmp(&o.deps_count);
		if deps == Ordering::Equal {
			return ClassNode::compare_to(root, self.cls.get_class_node(), o.cls.get_class_node());
		}
		deps
	}

	pub fn to_jstring(&self, root: &RootNode) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&self.cls.to_jstring(root));
		sb.append_str(":");
		sb.append_str(&self.deps_count.to_string());
		sb.build()
	}
}

fn build_fallback(root: &RootNode, classes: &JList<JavaClass>) -> JList<JList<JavaClass>> {
	let mut sorted: Vec<JavaClass> = classes.iter().cloned().collect();
	// Stream.sorted is stable
	sorted.sort_by(|a, b| {
		ClassNode::get_total_deps_count(root, a.get_class_node())
			.cmp(&ClassNode::get_total_deps_count(root, b.get_class_node()))
	});
	let mut out: JList<JList<JavaClass>> = JList::new();
	for c in sorted {
		out.add(JList::singleton_list(c));
	}
	out
}

fn check(result: &JList<JList<JavaClass>>, classes: &JList<JavaClass>) {
	let class_in_batches: i32 = result.iter().map(|l| l.len() as i32).fold(0i32, |a, b| a.wrapping_add(b));
	if classes.len() as i32 != class_in_batches {
		jthrow!(
			JADX_RUNTIME_EXCEPTION,
			"Incorrect number of classes in result batch: {}, expected: {}",
			class_in_batches,
			classes.len()
		);
	}
}
