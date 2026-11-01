// Ported from jadx-core/src/main/java/jadx/core/deobf/DeobfPresets.java

use std::path::{Path, PathBuf};

use crate::api::args::generated_renames_mapping_file_mode::GeneratedRenamesMappingFileMode;
use crate::api::deobf::i_alias_provider::IAliasProvider;
use crate::api::deobf::i_rename_condition::IRenameCondition;
use crate::api::deobf::impl_::always_rename::AlwaysRename;
use crate::core::deobf::deobfuscator_visitor;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::files::file_utils;
use crate::ir::ids::{ClassId, ClassInfoId, FieldId, FieldInfoId, MethodId, MethodInfoId, PackageId};
use crate::ir::Shared;
use crate::java::exceptions::{java_try, JResult, EXCEPTION};
use crate::java::file::File;
use crate::java::io::BufferedReader;
use crate::java::nio::file::JPath;
use crate::java::nio::files;
use crate::java::util::HashMap;
use crate::java::{JList, JStr, JStrBuilder};

// JAVA: `private static final Logger LOG = LoggerFactory.getLogger(DeobfPresets.class);` -> `tracing`
// macros.

// JAVA: `private static final Charset MAP_FILE_CHARSET = UTF_8;` -> `files::read_string` /
// `files::write_string` (strict UTF-8; MalformedInputException / UnmappableCharacterException).

/// Java `public class DeobfPresets`.
///
/// TYPES.tsv: scope `value`, equality `identity` (no `PartialEq`).
pub struct DeobfPresets {
	/// Java `private final Path deobfMapFile;` (OWNERSHIP.tsv: `Path` -> `PathBuf`, same mapping as
	/// `JadxArgs`).
	deobf_map_file: PathBuf,

	/// Java `private final Map<String, String> pkgPresetMap = new HashMap<>();`
	pkg_preset_map: HashMap<JStr, JStr>,
	/// Java `private final Map<String, String> clsPresetMap = new HashMap<>();`
	cls_preset_map: HashMap<JStr, JStr>,
	/// Java `private final Map<String, String> fldPresetMap = new HashMap<>();`
	fld_preset_map: HashMap<JStr, JStr>,
	/// Java `private final Map<String, String> mthPresetMap = new HashMap<>();`
	mth_preset_map: HashMap<JStr, JStr>,
}

/// Java `public static DeobfPresets build(RootNode root)`.
pub fn build(root: &RootNode) -> DeobfPresets {
	let deobf_map_path: PathBuf = get_path_deobf_map_path(root);
	if root.get_args().get_generated_renames_mapping_file_mode() != GeneratedRenamesMappingFileMode::IGNORE {
		tracing::debug!("Deobfuscation map file set to: {}", deobf_map_path.to_jstring());
	}
	DeobfPresets::new(deobf_map_path)
}

/// Java `private static Path getPathDeobfMapPath(RootNode root)`.
fn get_path_deobf_map_path(root: &RootNode) -> PathBuf {
	let jadx_args = root.get_args();
	let deobf_map_file: Option<&File> = jadx_args.get_generated_renames_mapping_file();
	if let Some(deobf_map_file) = deobf_map_file {
		return deobf_map_file.to_path();
	}
	// JAVA: jadxArgs.getInputFiles().get(0) -> indexing (IndexOutOfBounds panic on empty list)
	let input_file_path: PathBuf = jadx_args.get_input_files()[0].to_path().to_absolute_path();
	let base_name: JStr = file_utils::get_path_base_name(&input_file_path);
	let mut sb = JStrBuilder::new();
	sb.append(&base_name);
	sb.append_str(".jobf");
	input_file_path
		.get_parent()
		.expect("NPE: DeobfPresets.java:63: inputFilePath.getParent()")
		.resolve(&sb.build())
}

impl DeobfPresets {
	/// Java `private DeobfPresets(Path deobfMapFile)`.
	fn new(deobf_map_file: PathBuf) -> DeobfPresets {
		DeobfPresets {
			deobf_map_file,
			pkg_preset_map: HashMap::new(),
			cls_preset_map: HashMap::new(),
			fld_preset_map: HashMap::new(),
			mth_preset_map: HashMap::new(),
		}
	}

	/// Loads deobfuscator presets
	///
	/// Java `public boolean load()`.
	pub fn load(&mut self) -> bool {
		if !files::exists(&self.deobf_map_file) {
			return false;
		}
		tracing::info!("Loading obfuscation map from: {}", self.deobf_map_file.to_absolute_path().to_jstring());
		// JAVA: try { ... } catch (Exception e) { LOG.error(...); return false; }
		let deobf_map_file: PathBuf = self.deobf_map_file.clone();
		match java_try(|| {
			let lines: JList<JStr> = read_all_lines(&deobf_map_file)?;
			for l in lines.iter() {
				let l: JStr = l.trim();
				if l.is_empty() || l.starts_with(&JStr::from("#")) {
					continue;
				}
				let va: Vec<JStr> = split_and_trim(&l);
				if va.len() != 2 {
					continue;
				}
				let orig_name: JStr = va[0].clone();
				let alias: JStr = va[1].clone();
				match l.char_at(0) {
					c if c == b'p' as u16 => {
						self.pkg_preset_map.insert(orig_name, alias);
					}
					c if c == b'c' as u16 => {
						self.cls_preset_map.insert(orig_name, alias);
					}
					c if c == b'f' as u16 => {
						self.fld_preset_map.insert(orig_name, alias);
					}
					c if c == b'm' as u16 => {
						self.mth_preset_map.insert(orig_name, alias);
					}
					c if c == b'v' as u16 => {
						// deprecated
					}
					_ => {}
				}
			}
			Ok(true)
		}) {
			Ok(v) => v,
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				tracing::error!(
					error = %e,
					"Failed to load deobfuscation map file '{}'",
					self.deobf_map_file.to_absolute_path().to_jstring()
				);
				false
			}
			// not an Exception (an Error): always unchecked, so `rethrow` unwinds
			Err(e) => match e.rethrow::<bool>() {
				Ok(v) => v,
				Err(e) => unreachable!("checked non-Exception throwable: {}", e),
			},
		}
	}

	/// Java `public void save() throws IOException`.
	pub fn save(&self) -> JResult<()> {
		let mut list: JList<JStr> = JList::new();
		for (key, value) in self.pkg_preset_map.iter() {
			list.add(format_entry("p ", key, value));
		}
		for (key, value) in self.cls_preset_map.iter() {
			list.add(format_entry("c ", key, value));
		}
		for (key, value) in self.fld_preset_map.iter() {
			list.add(format_entry("f ", key, value));
		}
		for (key, value) in self.mth_preset_map.iter() {
			list.add(format_entry("m ", key, value));
		}
		// JAVA: Collections.sort(list) -> stable sort by String.compareTo
		list.sort_by(|a, b| a.java_cmp(b));
		if list.is_empty() {
			if tracing::enabled!(tracing::Level::DEBUG) {
				tracing::debug!("Deobfuscation map is empty, not saving it");
			}
			return Ok(());
		}
		write_lines(&self.deobf_map_file, &list)?;
		tracing::info!("Deobfuscation map file saved as: {}", self.deobf_map_file.to_jstring());
		Ok(())
	}

	/// Java `public void fill(RootNode root)`.
	pub fn fill(&mut self, root: &RootNode) {
		for &pkg in root.get_packages().iter() {
			let pkg_node = &root.arenas.packages[pkg];
			if pkg_node.is_leaf() {
				// ignore middle packages
				if pkg_node.has_parent_alias() {
					self.pkg_preset_map
						.insert(pkg_node.get_pkg_info().get_full_name(), pkg_node.get_alias_pkg_info().get_full_name());
				} else if pkg_node.has_alias() {
					self.pkg_preset_map
						.insert(pkg_node.get_pkg_info().get_full_name(), pkg_node.get_alias_pkg_info().get_name());
				}
			}
		}
		for &cls in root.get_classes().iter() {
			let class_info: ClassInfoId = ClassNode::get_class_info(root, cls);
			if ClassInfo::has_alias(root, class_info) {
				self.cls_preset_map
					.insert(ClassInfo::make_raw_full_name(root, class_info), ClassInfo::get_alias_short_name(root, class_info));
			}
			for &fld in ClassNode::get_fields(root, cls).iter() {
				let field_info: FieldInfoId = FieldNode::get_field_info(root, fld);
				if FieldInfo::has_alias(root, field_info) {
					self.fld_preset_map.insert(FieldInfo::get_raw_full_id(root, field_info), FieldNode::get_alias(root, fld));
				}
			}
			for &mth in ClassNode::get_methods(root, cls).iter() {
				let method_info: MethodInfoId = MethodNode::get_method_info(root, mth);
				if MethodInfo::has_alias(root, method_info) {
					self.mth_preset_map
						.insert(MethodInfo::get_raw_full_id(root, method_info), MethodInfo::get_alias(root, method_info));
				}
			}
		}
	}

	/// Java `public void apply(RootNode root)`.
	pub fn apply(&self, root: &mut RootNode) {
		let rename_condition: Shared<dyn IRenameCondition> = Shared::new(AlwaysRename::instance()).upcast(|a| a as _);
		// JAVA: the anonymous provider reads `this`'s maps; `process` needs a 'static handle and
		// never mutates these presets, so the provider holds a copy of them.
		let alias_provider: Shared<dyn IAliasProvider> =
			Shared::new(PresetsAliasProvider { presets: self.copy_presets() }).upcast(|a| a as _);
		deobfuscator_visitor::process(root, &rename_condition, &alias_provider);
	}

	/// Snapshot of this object's maps for the `apply` alias provider (not Java).
	fn copy_presets(&self) -> DeobfPresets {
		DeobfPresets {
			deobf_map_file: self.deobf_map_file.clone(),
			pkg_preset_map: self.pkg_preset_map.clone(),
			cls_preset_map: self.cls_preset_map.clone(),
			fld_preset_map: self.fld_preset_map.clone(),
			mth_preset_map: self.mth_preset_map.clone(),
		}
	}

	/// Java `public void initIndexes(IAliasProvider aliasProvider)`.
	pub fn init_indexes(&self, alias_provider: &Shared<dyn IAliasProvider>) {
		alias_provider.get().init_indexes(
			self.pkg_preset_map.len() as i32,
			self.cls_preset_map.len() as i32,
			self.fld_preset_map.len() as i32,
			self.mth_preset_map.len() as i32,
		);
	}

	/// Java `public String getForCls(ClassInfo cls)`.
	pub fn get_for_cls(&self, root: &RootNode, cls: ClassInfoId) -> Option<JStr> {
		if self.cls_preset_map.is_empty() {
			return None;
		}
		self.cls_preset_map.get(&ClassInfo::make_raw_full_name(root, cls)).cloned()
	}

	/// Java `public String getForFld(FieldInfo fld)`.
	pub fn get_for_fld(&self, root: &RootNode, fld: FieldInfoId) -> Option<JStr> {
		if self.fld_preset_map.is_empty() {
			return None;
		}
		self.fld_preset_map.get(&FieldInfo::get_raw_full_id(root, fld)).cloned()
	}

	/// Java `public String getForMth(MethodInfo mth)`.
	pub fn get_for_mth(&self, root: &RootNode, mth: MethodInfoId) -> Option<JStr> {
		if self.mth_preset_map.is_empty() {
			return None;
		}
		self.mth_preset_map.get(&MethodInfo::get_raw_full_id(root, mth)).cloned()
	}

	/// Java `public void clear()`.
	pub fn clear(&mut self) {
		self.pkg_preset_map.clear();
		self.cls_preset_map.clear();
		self.fld_preset_map.clear();
		self.mth_preset_map.clear();
	}

	/// Java `public Path getDeobfMapFile()`.
	pub fn get_deobf_map_file(&self) -> &Path {
		&self.deobf_map_file
	}

	/// Java `public Map<String, String> getPkgPresetMap()`.
	pub fn get_pkg_preset_map(&self) -> &HashMap<JStr, JStr> {
		&self.pkg_preset_map
	}

	/// Mutating twin of `getPkgPresetMap()` (Java returns the live map).
	pub fn get_pkg_preset_map_mut(&mut self) -> &mut HashMap<JStr, JStr> {
		&mut self.pkg_preset_map
	}

	/// Java `public Map<String, String> getClsPresetMap()`.
	pub fn get_cls_preset_map(&self) -> &HashMap<JStr, JStr> {
		&self.cls_preset_map
	}

	/// Mutating twin of `getClsPresetMap()` (Java returns the live map).
	pub fn get_cls_preset_map_mut(&mut self) -> &mut HashMap<JStr, JStr> {
		&mut self.cls_preset_map
	}

	/// Java `public Map<String, String> getFldPresetMap()`.
	pub fn get_fld_preset_map(&self) -> &HashMap<JStr, JStr> {
		&self.fld_preset_map
	}

	/// Mutating twin of `getFldPresetMap()` (Java returns the live map).
	pub fn get_fld_preset_map_mut(&mut self) -> &mut HashMap<JStr, JStr> {
		&mut self.fld_preset_map
	}

	/// Java `public Map<String, String> getMthPresetMap()`.
	pub fn get_mth_preset_map(&self) -> &HashMap<JStr, JStr> {
		&self.mth_preset_map
	}

	/// Mutating twin of `getMthPresetMap()` (Java returns the live map).
	pub fn get_mth_preset_map_mut(&mut self) -> &mut HashMap<JStr, JStr> {
		&mut self.mth_preset_map
	}
}

/// Java `private static String[] splitAndTrim(String str)`.
fn split_and_trim(str: &JStr) -> Vec<JStr> {
	let mut v: Vec<JStr> = str.substring_from(2).split(&JStr::from("="));
	for i in 0..v.len() {
		v[i] = v[i].trim();
	}
	v
}

/// Java anonymous `new IAliasProvider() { ... }` in `apply(RootNode)`: reads the enclosing
/// `DeobfPresets` maps.
struct PresetsAliasProvider {
	presets: DeobfPresets,
}

impl IAliasProvider for PresetsAliasProvider {
	/// Java `public String forPackage(PackageNode pkg)`.
	fn for_package(&mut self, root: &RootNode, pkg: PackageId) -> Option<JStr> {
		self.presets.pkg_preset_map.get(&root.arenas.packages[pkg].get_pkg_info().get_full_name()).cloned()
	}

	/// Java `public String forClass(ClassNode cls)`.
	///
	/// `&mut RootNode` matches the trait (DeobfAliasProvider.forClass may intern a ClassInfo); this
	/// impl only reads. Returns `Option<JStr>`: Java returns `null` for "no preset", which
	/// `DeobfuscatorVisitor.process` checks (`alias != null`).
	fn for_class(&mut self, root: &mut RootNode, cls: ClassId) -> Option<JStr> {
		let root: &RootNode = root;
		self.presets.get_for_cls(root, ClassNode::get_class_info(root, cls))
	}

	/// Java `public String forField(FieldNode fld)`.
	fn for_field(&mut self, root: &RootNode, fld: FieldId) -> Option<JStr> {
		self.presets.get_for_fld(root, FieldNode::get_field_info(root, fld))
	}

	/// Java `public String forMethod(MethodNode mth)`.
	fn for_method(&mut self, root: &RootNode, mth: MethodId) -> Option<JStr> {
		self.presets.get_for_mth(root, MethodNode::get_method_info(root, mth))
	}
}

// ---- JDK helpers used above ----

/// `String.format("<prefix>%s = %s", key, value)`.
fn format_entry(prefix: &str, key: &JStr, value: &JStr) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append_str(prefix);
	sb.append(key);
	sb.append_str(" = ");
	sb.append(value);
	sb.build()
}

/// `Files.readAllLines(path, UTF_8)` (no `crate::java` equivalent): the JDK body, a
/// `BufferedReader.readLine` loop over the strictly decoded file.
fn read_all_lines(path: &Path) -> JResult<JList<JStr>> {
	let text: JStr = files::read_string(path)?;
	let mut reader = BufferedReader::from_jstr(&text);
	let mut result: JList<JStr> = JList::new();
	while let Some(line) = reader.read_line()? {
		result.add(line);
	}
	Ok(result)
}

/// `Files.write(path, lines, UTF_8, WRITE, CREATE, TRUNCATE_EXISTING)` (no `crate::java`
/// equivalent): each line followed by the line separator (`"\n"`). A lone surrogate throws
/// UnmappableCharacterException before the file is opened (Java truncates it first).
fn write_lines(path: &Path, lines: &[JStr]) -> JResult<()> {
	let mut sb = JStrBuilder::new();
	for line in lines {
		sb.append(line);
		sb.append_str("\n");
	}
	files::write_string(path, &sb.build())
}
