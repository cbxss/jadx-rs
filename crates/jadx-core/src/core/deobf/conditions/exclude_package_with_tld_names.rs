// Ported from jadx-core/src/main/java/jadx/core/deobf/conditions/ExcludePackageWithTLDNames.java

//! `public class ExcludePackageWithTLDNames extends AbstractDeobfCondition`: provides the list of
//! top level domains so root packages named like a TLD are excluded from deobfuscation.
//!
//! Subclass mechanics (PORTING.md rule 5): the class has no fields and an implicit no-arg
//! constructor, so `new()` returns the base value of this subclass kind, and the one override
//! (`check(PackageNode)`) is an associated function taking the base; the base dispatches to it.
//!
//! GUIDE GAP: `loadTldSet()` reads the classpath resource `tlds.txt` (relative to this class's
//! package, `jadx/core/deobf/conditions/tlds.txt`). The shared core has no classpath resource
//! loader and `tlds.txt` is not in this repo, so the read is a `todo!` inside the Java `try`.

use std::sync::LazyLock;

use crate::api::deobf::i_deobf_condition::Action;
use crate::core::deobf::conditions::abstract_deobf_condition::{AbstractDeobfCondition, AbstractDeobfConditionKind};
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::exceptions::jadx_runtime_exception::new_string_throwable;
use crate::ir::PackageId;
use crate::java::exceptions::{self, java_try, JResult, EXCEPTION};
use crate::java::util::HashSet;
use crate::java::JStr;

/// Java `ExcludePackageWithTLDNames.TldHolder` (nested class, "Lazy load TLD set"): holds the static
/// `TLD_SET`. The `LazyLock` runs `loadTldSet()` on first use, as the JVM runs the holder's
/// static initializer on first access.
pub struct TldHolder;

static TLD_HOLDER_TLD_SET: LazyLock<HashSet<JStr>> = LazyLock::new(load_tld_set);

impl TldHolder {
	/// `TldHolder.TLD_SET`
	pub fn tld_set() -> &'static HashSet<JStr> {
		&TLD_HOLDER_TLD_SET
	}
}

/// `private static Set<String> loadTldSet()`
fn load_tld_set() -> HashSet<JStr> {
	let tld_set = java_try(|| -> JResult<HashSet<JStr>> {
		// try (BufferedReader reader = new BufferedReader(new InputStreamReader(
		//         TldHolder.class.getResourceAsStream("tlds.txt")))) {
		//     return reader.lines()
		//             .filter(line -> !line.startsWith("#") && !line.isEmpty())
		//             .collect(Collectors.toSet());
		// }
		let lines: Vec<JStr> = todo!(
			"ExcludePackageWithTLDNames.java:24: needs classpath resource access (crate::java::io): \
			 TldHolder.class.getResourceAsStream(\"tlds.txt\") wrapped in BufferedReader/InputStreamReader, \
			 then reader.lines(); resource jadx/core/deobf/conditions/tlds.txt is not in this repo"
		);
		let mut set: HashSet<JStr> = HashSet::new();
		for line in lines {
			if !line.starts_with(&JStr::from("#")) && !line.is_empty() {
				set.add(line);
			}
		}
		Ok(set)
	});
	match tld_set {
		Ok(tld_set) => tld_set,
		// catch (Exception e) { throw new JadxRuntimeException("Failed to load top level domain list file: tlds.txt", e); }
		Err(e) if e.is_instance_of(&EXCEPTION) => exceptions::throw(new_string_throwable(
			Some(JStr::from("Failed to load top level domain list file: tlds.txt")),
			Some(e),
		)),
		Err(e) => exceptions::throw(e),
	}
}

/// Java `public class ExcludePackageWithTLDNames`: the subclass namespace (no instance fields).
pub struct ExcludePackageWithTLDNames;

impl ExcludePackageWithTLDNames {
	/// Implicit `ExcludePackageWithTLDNames()` constructor: `super()` of this subclass kind.
	pub fn new() -> AbstractDeobfCondition {
		AbstractDeobfCondition::new_kind(AbstractDeobfConditionKind::ExcludePackageWithTLDNames)
	}

	/// `@Override public Action check(PackageNode pkg)`: the override body, dispatched from the base.
	pub fn check_package_node(_this: &AbstractDeobfCondition, root: &RootNode, pkg: PackageId) -> Action {
		let pkg_node = &root.arenas.packages[pkg];
		if pkg_node.is_root() && TldHolder::tld_set().contains(&pkg_node.get_name()) {
			return Action::FORBID_RENAME;
		}
		Action::NO_ACTION
	}
}
