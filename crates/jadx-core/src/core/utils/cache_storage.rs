// Ported from jadx-core/src/main/java/jadx/core/utils/CacheStorage.java

use crate::java::util::HashSet;
use crate::java::JStr;

pub struct CacheStorage {
	root_pkgs: HashSet<JStr>,
}

impl CacheStorage {
	/// Java's implicit constructor and field initializer.
	pub fn new() -> CacheStorage {
		CacheStorage {
			// JAVA: CacheStorage.java:8 `private Set<String> rootPkgs = Collections.emptySet();`
			// DIVERGENCE: Java's default is an immutable empty set (add/remove throw UOE). Rust has
			// no immutable Set in crate::java, and `get_root_pkgs` returns `&HashSet` so no caller can
			// mutate it, so the UOE branch is unreachable here. Needs a DIVERGENCES.md row
			// (CacheStorage.java:8). Reads (NameGen.java:49 addAll) behave identically.
			root_pkgs: HashSet::new(),
		}
	}

	/// JAVA: `public Set<String> getRootPkgs() { return rootPkgs; }`: live view of the internal set.
	pub fn get_root_pkgs(&self) -> &HashSet<JStr> {
		&self.root_pkgs
	}

	/// JAVA: `public void setRootPkgs(Set<String> rootPkgs) { this.rootPkgs = rootPkgs; }`
	/// Java stores the caller's set by reference. Rust takes ownership. This is equivalent because
	/// the only caller (RenameVisitor.java:246) does not mutate the set afterwards: it reads it back
	/// through `get_root_pkgs()`.
	pub fn set_root_pkgs(&mut self, root_pkgs: HashSet<JStr>) {
		self.root_pkgs = root_pkgs;
	}
}
