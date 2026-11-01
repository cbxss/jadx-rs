// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeUpdateRegistry.java

use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::visitors::typeinference::i_type_listener::ITypeListener;
use crate::ir::Shared;
use crate::java::list::JList;
use crate::java::util::EnumMap;

/// Java `public class TypeUpdateRegistry`. Value class with identity equality (TYPES.tsv); the
/// listeners are `ITypeListener` interface handles, so `Shared<dyn ITypeListener>` (PORTING.md
/// rule 9).
pub struct TypeUpdateRegistry {
	/// Java `private final Map<InsnType, List<ITypeListener>> listenersMap = new EnumMap<>(InsnType.class);`
	/// (OWNERSHIP.tsv: EnumMap, owned). Lookup-only, never iterated.
	listeners_map: EnumMap<InsnType, JList<Shared<dyn ITypeListener>>>,
}

impl TypeUpdateRegistry {
	/// Java implicit default constructor (field initializer `new EnumMap<>(InsnType.class)`).
	pub fn new() -> Self {
		// JAVA: private final Map<InsnType, List<ITypeListener>> listenersMap = new EnumMap<>(InsnType.class);
		TypeUpdateRegistry { listeners_map: EnumMap::new() }
	}

	/// Java `public void add(InsnType insnType, ITypeListener listener)`.
	pub fn add(&mut self, insn_type: InsnType, listener: Shared<dyn ITypeListener>) {
		// JAVA: listenersMap.computeIfAbsent(insnType, k -> new ArrayList<>(3)).add(listener);
		self.listeners_map.compute_if_absent(insn_type, |_k| JList::with_capacity(3)).add(listener);
	}

	/// Java `@NotNull public List<ITypeListener> getListenersForInsn(InsnType insnType)`.
	/// Java returns `Collections.emptyList()` when absent; that is `&[]` here (PORTING.md resolved
	/// question 6), and an internal list is a live `&[T]` view.
	pub fn get_listeners_for_insn(&self, insn_type: InsnType) -> &[Shared<dyn ITypeListener>] {
		// JAVA: List<ITypeListener> list = listenersMap.get(insnType);
		let list: Option<&JList<Shared<dyn ITypeListener>>> = self.listeners_map.get(insn_type);
		match list {
			// JAVA: if (list == null) return Collections.emptyList();
			None => &[],
			// JAVA: return list;
			Some(list) => list,
		}
	}
}
