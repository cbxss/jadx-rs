// Ported from jadx-core/src/main/java/jadx/core/utils/PassMerge.java

use std::cmp::Ordering;

use crate::api::plugins::pass::jadx_pass::JadxPass;
use crate::api::plugins::pass::jadx_pass_info::{self, JadxPassInfo};
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::utils::exceptions::jadx_runtime_exception;
use crate::core::utils::list_utils;
use crate::core::utils::utils;
use crate::ir::Shared;
use crate::java::exceptions::{self, JavaThrowable, ILLEGAL_STATE_EXCEPTION};
use crate::java::util::{HashMap, HashSet, IdentityMap};
use crate::java::{fmt, JList, JStr, JStrBuilder};

/// Java `public class PassMerge`.
///
/// `visitors` is the caller's list, stored by reference and mutated in place by `merge`
/// (`RootNode.preDecompilePasses`, `ProcessClass.passes`), so it is a `&'a mut` borrow of the
/// owner's `Vec` (OWNERSHIP.tsv: `Vec<IDexTreeVisitor>`). `IDexTreeVisitor` and `JadxPass` are
/// identity interfaces with an empty TYPES.tsv Rust column: `Shared<dyn ..>` handles
/// (PORTING.md resolved question 9).
///
/// `namesMap` is an `IdentityHashMap<IDexTreeVisitor, String>`: keyed by `Shared::identity()`.
/// It is lookup-only (never iterated), so Java's nondeterministic identity order is not observable.
pub struct PassMerge<'a> {
	visitors: &'a mut Vec<Shared<dyn IDexTreeVisitor>>,

	merge_passes_names: Option<HashSet<JStr>>,
	names_map: Option<IdentityMap<usize, JStr>>,
}

impl<'a> PassMerge<'a> {
	/// Java `public PassMerge(List<IDexTreeVisitor> visitors)`.
	pub fn new(visitors: &'a mut Vec<Shared<dyn IDexTreeVisitor>>) -> PassMerge<'a> {
		PassMerge { visitors, merge_passes_names: None, names_map: None }
	}

	/// Java `public void merge(List<JadxPass> customPasses, Function<JadxPass, IDexTreeVisitor> wrap)`.
	///
	/// `customPasses` is `Map.get(..)` in `RootNode.mergePasses`, so it can be null: `Option`.
	pub fn merge(
		&mut self,
		custom_passes: Option<&[Shared<dyn JadxPass>]>,
		mut wrap: impl FnMut(Shared<dyn JadxPass>) -> Shared<dyn IDexTreeVisitor>,
	) {
		if utils::is_empty_collection(custom_passes) {
			return;
		}
		let custom_passes = custom_passes.expect("NPE: customPasses");
		let mut merge_passes: JList<MergePass> = list_utils::map(custom_passes.iter(), |p| {
			// Java argument order: wrap.apply(p) before p.getInfo().
			let visitor = wrap(p.clone());
			let info = p.get_ref().get_info();
			MergePass::new(p.clone(), visitor, info)
		});
		link_deps(&mut merge_passes);
		// JAVA: `ArrayList.sort` is TimSort (countRunAndMakeAscending + binarySort below 32
		// elements). This comparator (ExtDeps.thenComparing(InvertedDeps)) is not a total order
		// (InvertedDeps returns 0 for unlinked passes, non-transitive), so the resulting order is
		// algorithm-dependent and `JList::sort_by` (Rust driftsort) may order some dependency graphs
		// differently, or panic on a detected non-total order. PORTING.md prescribes stable
		// `sort_by`; a Java-exact TimSort belongs in the shared core (guide gap).
		let ext_deps_comparator = ExtDepsComparator::new(&self.visitors[..]);
		merge_passes.sort_by(|a, b| {
			ext_deps_comparator
				.compare(a, b)
				.then_with(|| InvertedDepsComparator::instance().compare(a, b))
		});

		let mut names_map: IdentityMap<usize, JStr> = IdentityMap::default();
		for p in self.visitors.iter() {
			let name = p.get_ref().get_name();
			names_map.insert(p.identity(), name);
		}
		for p in merge_passes.iter() {
			names_map.insert(p.get_visitor().identity(), p.get_name());
		}
		self.names_map = Some(names_map);

		let mut merge_passes_names: HashSet<JStr> = HashSet::new();
		for p in merge_passes.iter() {
			merge_passes_names.add(p.get_name());
		}
		self.merge_passes_names = Some(merge_passes_names);

		for merge_pass in merge_passes.iter() {
			let pos = self.search_insert_pos(merge_pass);
			if pos == -1 {
				self.visitors.push(merge_pass.get_visitor().clone());
			} else {
				self.visitors.insert(pos as usize, merge_pass.get_visitor().clone());
			}
		}
	}

	/// Java `private int searchInsertPos(MergePass pass)`.
	fn search_insert_pos(&self, pass: &MergePass) -> i32 {
		let run_after = pass.after();
		let run_before = pass.before();
		if run_after.is_empty() && run_before.is_empty() {
			return -1; // last
		}
		if list_utils::is_single_element(run_after, &*jadx_pass_info::START) {
			return 0;
		}
		if list_utils::is_single_element(run_before, &*jadx_pass_info::END) {
			return -1;
		}
		let names_map = self.names_map.as_ref().expect("NPE: namesMap");
		let merge_passes_names = self.merge_passes_names.as_ref().expect("NPE: mergePassesNames");
		let visitors_count = self.visitors.len() as i32;
		let mut name_pos_map: HashMap<JStr, i32> = HashMap::with_capacity(visitors_count as usize);
		for i in 0..visitors_count {
			// JAVA: namesMap.get(..) is never null here — every visitor in the list was put into
			// namesMap in merge() (original visitors first, then all merge pass visitors).
			let name = names_map
				.get(&self.visitors[i as usize].identity())
				.cloned()
				.expect("NPE: namesMap entry");
			name_pos_map.insert(name, i);
		}
		let mut after: i32 = -1;
		for name in run_after.iter() {
			let pos = name_pos_map.get(name).copied();
			if let Some(pos) = pos {
				after = std::cmp::max(after, pos);
			} else {
				if merge_passes_names.contains(name) {
					// ignore known passes
					continue;
				}
				let mut msg = JStrBuilder::new();
				msg.append_str("Ordering pass not found: ")
					.append(name)
					.append_str(", listed in 'runAfter' of pass: ")
					.append(&pass.to_jstring())
					.append_str("\n all passes: ")
					.append(&self.all_passes_names());
				exceptions::throw(jadx_runtime_exception::new_string(Some(msg.build())));
			}
		}
		let mut before: i32 = i32::MAX;
		for name in run_before.iter() {
			let pos = name_pos_map.get(name).copied();
			if let Some(pos) = pos {
				before = std::cmp::min(before, pos);
			} else {
				if merge_passes_names.contains(name) {
					// ignore known passes
					continue;
				}
				let mut msg = JStrBuilder::new();
				msg.append_str("Ordering pass not found: ")
					.append(name)
					.append_str(", listed in 'runBefore' of pass: ")
					.append(&pass.to_jstring())
					.append_str("\n all passes: ")
					.append(&self.all_passes_names());
				exceptions::throw(jadx_runtime_exception::new_string(Some(msg.build())));
			}
		}
		if before <= after {
			let mut msg = JStrBuilder::new();
			msg.append_str("Conflict order requirements for pass: ")
				.append(&pass.to_jstring())
				.append_str("\n run after: ")
				.append(&fmt::collection_to_string(run_after.iter(), |s: &JStr| s.clone()))
				.append_str("\n run before: ")
				.append(&fmt::collection_to_string(run_before.iter(), |s: &JStr| s.clone()))
				.append_str("\n passes: ")
				.append(&self.all_passes_names());
			exceptions::throw(jadx_runtime_exception::new_string(Some(msg.build())));
		}
		if after == -1 {
			if before == i32::MAX {
				// not ordered, put at last
				return -1;
			}
			return before;
		}
		let pos = after.wrapping_add(1);
		if pos >= visitors_count {
			-1
		} else {
			pos
		}
	}

	/// Java `ListUtils.map(visitors, namesMap::get)` rendered by `List.toString()` (used only in
	/// exception messages; a missing name renders as `null`, like Java's `null` element).
	fn all_passes_names(&self) -> JStr {
		let names_map = self.names_map.as_ref().expect("NPE: namesMap");
		let names: JList<Option<JStr>> =
			list_utils::map(self.visitors.iter(), |v| names_map.get(&v.identity()).cloned());
		fmt::collection_to_string(names.iter(), |n: &Option<JStr>| {
			n.clone().unwrap_or_else(|| JStr::from("null"))
		})
	}
}

/// Java `private static final class MergePass`.
struct MergePass {
	pass: Shared<dyn JadxPass>,
	visitor: Shared<dyn IDexTreeVisitor>,
	info: Shared<dyn JadxPassInfo>,
	// copy dep lists for future modifications
	before: JList<JStr>,
	after: JList<JStr>,
}

impl MergePass {
	/// Java `private MergePass(JadxPass pass, IDexTreeVisitor visitor, JadxPassInfo info)`.
	fn new(
		pass: Shared<dyn JadxPass>,
		visitor: Shared<dyn IDexTreeVisitor>,
		info: Shared<dyn JadxPassInfo>,
	) -> MergePass {
		let before = JList::from(info.get().run_before().to_vec());
		let after = JList::from(info.get().run_after().to_vec());
		MergePass { pass, visitor, info, before, after }
	}

	/// Java `public JadxPass getPass()`.
	#[allow(dead_code)]
	fn get_pass(&self) -> &Shared<dyn JadxPass> {
		&self.pass
	}

	/// Java `public IDexTreeVisitor getVisitor()`.
	fn get_visitor(&self) -> &Shared<dyn IDexTreeVisitor> {
		&self.visitor
	}

	/// Java `public String getName()`: `info.getName()`.
	fn get_name(&self) -> JStr {
		self.info.get_ref().get_name()
	}

	/// Java `public JadxPassInfo getInfo()`.
	fn get_info(&self) -> Shared<dyn JadxPassInfo> {
		self.info.clone()
	}

	/// Java `public List<String> before()`.
	fn before(&self) -> &JList<JStr> {
		&self.before
	}

	/// Mutable twin of `before()` (Java `linkDeps` adds to the returned live list).
	fn before_mut(&mut self) -> &mut JList<JStr> {
		&mut self.before
	}

	/// Java `public List<String> after()`.
	fn after(&self) -> &JList<JStr> {
		&self.after
	}

	/// Mutable twin of `after()` (Java `linkDeps` adds to the returned live list).
	fn after_mut(&mut self) -> &mut JList<JStr> {
		&mut self.after
	}

	/// Java `public String toString()`: `info.getName()`.
	fn to_jstring(&self) -> JStr {
		self.info.get_ref().get_name()
	}
}

/// Java `private static void linkDeps(List<MergePass> mergePasses)`.
///
/// Make deps double linked
fn link_deps(merge_passes: &mut JList<MergePass>) {
	// Java: mergePasses.stream().collect(Collectors.toMap(MergePass::getName, p -> p)) — values are
	// indexes into `merge_passes`. `toMap` throws IllegalStateException on a duplicate key.
	let mut map: HashMap<JStr, usize> = HashMap::new();
	for (i, p) in merge_passes.iter().enumerate() {
		let name = p.get_name();
		if let Some(&existing) = map.get(&name) {
			let mut msg = JStrBuilder::new();
			msg.append_str("Duplicate key ")
				.append(&name)
				.append_str(" (attempted merging values ")
				.append(&merge_passes[existing].to_jstring())
				.append_str(" and ")
				.append(&p.to_jstring())
				.append_str(")");
			exceptions::throw(JavaThrowable::new(&ILLEGAL_STATE_EXCEPTION, msg.build()));
		}
		map.insert(name, i);
	}
	for i in 0..merge_passes.len() {
		// Copies of the info lists: the info guard must not be held while `get_name()` re-locks
		// the same info. The info lists are not modified during this loop.
		let info = merge_passes[i].get_info();
		let run_after: Vec<JStr> = info.get().run_after().to_vec();
		let run_before: Vec<JStr> = info.get().run_before().to_vec();
		for after in run_after.iter() {
			let before_pass = map.get(after).copied();
			if let Some(before_pass) = before_pass {
				let pass_name = merge_passes[i].get_name();
				merge_passes.get_mut(before_pass).before_mut().add(pass_name);
			}
		}
		for before in run_before.iter() {
			let after_pass = map.get(before).copied();
			if let Some(after_pass) = after_pass {
				let pass_name = merge_passes[i].get_name();
				merge_passes.get_mut(after_pass).after_mut().add(pass_name);
			}
		}
	}
}

/// Java `private static class ExtDepsComparator implements Comparator<MergePass>`.
///
/// Place passes with visitors dependencies before others.
struct ExtDepsComparator {
	names: HashSet<JStr>,
}

impl ExtDepsComparator {
	/// Java `public ExtDepsComparator(List<IDexTreeVisitor> visitors)`.
	fn new(visitors: &[Shared<dyn IDexTreeVisitor>]) -> ExtDepsComparator {
		let mut names: HashSet<JStr> = HashSet::new();
		for v in visitors.iter() {
			let name = v.get_ref().get_name();
			names.add(name);
		}
		ExtDepsComparator { names }
	}

	/// Java `public int compare(MergePass first, MergePass second)`.
	fn compare(&self, first: &MergePass, second: &MergePass) -> Ordering {
		let is_first = self.contains_visitor(first.before()) || self.contains_visitor(first.after());
		let is_second = self.contains_visitor(second.before()) || self.contains_visitor(second.after());
		// Java: -Boolean.compare(isFirst, isSecond)
		is_first.cmp(&is_second).reverse()
	}

	/// Java `private boolean containsVisitor(List<String> deps)`.
	fn contains_visitor(&self, deps: &[JStr]) -> bool {
		for dep in deps.iter() {
			if self.names.contains(dep) {
				return true;
			}
		}
		false
	}
}

/// Java `private static class InvertedDepsComparator implements Comparator<MergePass>`.
///
/// Sort to get inverted dependencies i.e. if pass depends on another place it before.
struct InvertedDepsComparator;

impl InvertedDepsComparator {
	/// Java `public static final InvertedDepsComparator INSTANCE` (stateless: a fresh value).
	fn instance() -> InvertedDepsComparator {
		InvertedDepsComparator
	}

	/// Java `public int compare(MergePass first, MergePass second)`.
	fn compare(&self, first: &MergePass, second: &MergePass) -> Ordering {
		let second_name = second.get_name();
		if first.before().contains(&second_name) || first.after().contains(&second_name) {
			return Ordering::Greater;
		}
		let first_name = first.get_name();
		if second.before().contains(&first_name) || second.after().contains(&first_name) {
			return Ordering::Less;
		}
		Ordering::Equal
	}
}
