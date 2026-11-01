// Ported from jadx-core/src/main/java/jadx/core/xmlgen/ResourceStorage.java

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::api::security::i_jadx_security::IJadxSecurity;
use crate::core::xmlgen::entry::resource_entry::ResourceEntry;
use crate::ir::Shared;
use crate::java::jstr::{JStr, JStrBuilder};
use crate::java::util::HashMap;
use crate::java::JList;

/// Key wrapper for Java's `RES_ENTRY_NAME_COMPARATOR`:
/// `Comparator.comparing(ResourceEntry::getConfig).thenComparing(ResourceEntry::getTypeName)
/// .thenComparing(ResourceEntry::getKeyName)`.
///
/// Holds copies of the three fields the comparator reads; they are `final` in `ResourceEntry`, so
/// they never change while keyed (PORTING.md: `TreeMap` -> `BTreeMap` with a key wrapper whose
/// `Ord` is the Java comparator).
#[derive(Clone)]
struct ResEntryNameKey {
	config: JStr,
	type_name: JStr,
	key_name: JStr,
}

impl ResEntryNameKey {
	fn of(entry: &ResourceEntry) -> ResEntryNameKey {
		ResEntryNameKey {
			config: entry.get_config().clone(),
			type_name: entry.get_type_name().clone(),
			key_name: entry.get_key_name().clone(),
		}
	}
}

impl PartialEq for ResEntryNameKey {
	fn eq(&self, other: &Self) -> bool {
		self.cmp(other) == Ordering::Equal
	}
}

impl Eq for ResEntryNameKey {}

impl PartialOrd for ResEntryNameKey {
	fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
		Some(self.cmp(other))
	}
}

impl Ord for ResEntryNameKey {
	fn cmp(&self, other: &Self) -> Ordering {
		self.config
			.java_cmp(&other.config)
			.then_with(|| self.type_name.java_cmp(&other.type_name))
			.then_with(|| self.key_name.java_cmp(&other.key_name))
	}
}

/// Java `public class ResourceStorage`. TYPES.tsv: scope `value`, equality `identity`.
///
/// `ResourceEntry` objects are held as `Shared<ResourceEntry>`: Java aliases the same entry in
/// `list`, in `uniqNameEntries` and in the caller (`ResTableBinaryParser.buildResourceEntry` adds
/// the entry, then the caller mutates it via `setNamedValues`/`setSimpleValue`), and `replace`
/// looks entries up by identity (`List.indexOf` with `ResourceEntry`'s identity `equals`).
pub struct ResourceStorage {
	/// OWNERSHIP.tsv: `ResourceStorage.list`, `ArrayList`, final.
	list: JList<Shared<ResourceEntry>>,
	/// OWNERSHIP.tsv: `ResourceStorage.security`, final. Interface with identity equality and open
	/// implementors, shared with `JadxArgs.security` -> `Shared<dyn IJadxSecurity>`.
	security: Shared<dyn IJadxSecurity>,

	/// OWNERSHIP.tsv: `ResourceStorage.appPackage`, `Option<JStr>` (default null).
	app_package: Option<JStr>,

	/// Names in one config and type must be unique
	///
	/// OWNERSHIP.tsv: `ResourceStorage.uniqNameEntries`, `TreeMap` with
	/// `RES_ENTRY_NAME_COMPARATOR` (SORTED_NEEDS_JAVA_CMP), final.
	uniq_name_entries: BTreeMap<ResEntryNameKey, Shared<ResourceEntry>>,

	/// Preserve same name for same id across different configs
	///
	/// OWNERSHIP.tsv: `ResourceStorage.renames`, `java_util::HashMap<i32, JStr>`, final.
	renames: HashMap<i32, JStr>,
}

impl ResourceStorage {
	/// Java `public ResourceStorage(IJadxSecurity security)`.
	pub fn new(security: Shared<dyn IJadxSecurity>) -> ResourceStorage {
		ResourceStorage {
			list: JList::new(),
			security,
			app_package: None,
			uniq_name_entries: BTreeMap::new(),
			renames: HashMap::new(),
		}
	}

	/// Java `public void add(ResourceEntry resEntry)`.
	pub fn add(&mut self, res_entry: Shared<ResourceEntry>) {
		self.list.add(res_entry.clone());
		let key = ResEntryNameKey::of(&res_entry.get());
		// TreeMap.put: an equal existing key is kept, only the value is replaced (same as BTreeMap).
		self.uniq_name_entries.insert(key, res_entry);
	}

	/// Java `public void replace(ResourceEntry prevResEntry, ResourceEntry newResEntry)`.
	pub fn replace(&mut self, prev_res_entry: &Shared<ResourceEntry>, new_res_entry: Shared<ResourceEntry>) {
		// List.indexOf with ResourceEntry identity equals
		let idx: i32 = match self.list.iter().position(|e| e.ptr_eq(prev_res_entry)) {
			Some(i) => i as i32,
			None => -1,
		};
		if idx != -1 {
			self.list.set(idx as usize, new_res_entry);
		}
		// don't remove from unique names so old name stays occupied
	}

	/// Java `public void addRename(ResourceEntry entry)`.
	pub fn add_rename_resource_entry(&mut self, entry: &Shared<ResourceEntry>) {
		let (id, key_name) = {
			let e = entry.get();
			(e.get_id(), e.get_key_name().clone())
		};
		self.add_rename_int_string(id, key_name);
	}

	/// Java `public void addRename(int id, String keyName)`.
	pub fn add_rename_int_string(&mut self, id: i32, key_name: JStr) {
		self.renames.insert(id, key_name);
	}

	/// Java `public String getRename(int id)` (null if absent).
	pub fn get_rename(&self, id: i32) -> Option<JStr> {
		self.renames.get(&id).cloned()
	}

	/// Java `public ResourceEntry searchEntryWithSameName(ResourceEntry resourceEntry)` (null if
	/// absent). Only the comparator fields are read, so a plain borrow suffices: the Java caller
	/// (ResTableBinaryParser.java:441) passes a freshly built entry that is not yet stored.
	pub fn search_entry_with_same_name(&self, resource_entry: &ResourceEntry) -> Option<Shared<ResourceEntry>> {
		let key = ResEntryNameKey::of(resource_entry);
		self.uniq_name_entries.get(&key).cloned()
	}

	/// Java `public void finish()`.
	pub fn finish(&mut self) {
		// Comparator.comparingInt(ResourceEntry::getId); List.sort is stable
		// read ids one lock at a time (a sort may compare an element with itself)
		self.list.sort_by(|a, b| {
			let ia = a.get().get_id();
			let ib = b.get().get_id();
			ia.cmp(&ib)
		});
		self.uniq_name_entries.clear();
		self.renames.clear();
	}

	/// Java `public int size()`.
	pub fn size(&self) -> i32 {
		self.list.len() as i32
	}

	/// Java `public Iterable<ResourceEntry> getResources()` (live internal list).
	pub fn get_resources(&self) -> &[Shared<ResourceEntry>] {
		&self.list
	}

	/// Java `public String getAppPackage()` (null until `setAppPackage`).
	pub fn get_app_package(&self) -> Option<&JStr> {
		self.app_package.as_ref()
	}

	/// Java `public void setAppPackage(String appPackage)`.
	pub fn set_app_package(&mut self, app_package: &JStr) {
		self.app_package = Some(self.security.get().verify_app_package(app_package));
	}

	/// Java `public Map<Integer, String> getResourcesNames()`.
	pub fn get_resources_names(&self) -> HashMap<i32, JStr> {
		let mut map: HashMap<i32, JStr> = HashMap::new();
		for entry in self.list.iter() {
			let entry = entry.get();
			let mut sb = JStrBuilder::new();
			sb.append(entry.get_type_name());
			sb.append_char('/' as u16);
			sb.append(entry.get_key_name());
			map.insert(entry.get_id(), sb.build());
		}
		map
	}
}
