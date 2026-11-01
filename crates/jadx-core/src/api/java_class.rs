// Ported from jadx-core/src/main/java/jadx/api/JavaClass.java

use crate::api::i_code_info::ICodeInfo;
use crate::api::jadx_decompiler::JadxDecompiler;
use crate::api::java_field::JavaField;
use crate::api::java_method::JavaMethod;
use crate::api::java_node::JavaNode;
use crate::api::java_package::JavaPackage;
use crate::api::jadx_decompiler;
use crate::api::metadata::i_code_annotation::{AnnType, ICodeAnnotation};
use crate::api::metadata::i_code_metadata::ICodeMetadata;
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::api::metadata::impl_::code_metadata_storage::CodeMetadataStorage;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::nodes::anonymous_class_attr::AnonymousClassAttr;
use crate::core::dex::attributes::nodes::inlined_attr::InlinedAttr;
use crate::core::dex::info::access_info::AccessInfo;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::list_utils;
use crate::ir::context::{Ctx, Unit};
use crate::ir::shared::WeakShared;
use crate::ir::{AttrRef, ClassId, FieldId, MethodId, Shared, UnitId};
use crate::java::exceptions::{java_try, throw};
use crate::java::util::HashMap;
use crate::java::{JList, JStr};

/// Mutable state of one Java `JavaClass` object: the lazily loaded lists and `listsLoaded`.
///
/// Java shares one `JavaClass` object between `ClassNode.javaNode`, `JavaField.parent`,
/// `JavaMethod.parent`, `JavaPackage.classes`, etc., and `load()` / `reload()` / `unload()` mutate
/// it in place. The Rust `JavaClass` is a cloneable handle (other files hold it by value and
/// derive `Clone`), so this state is a `Shared` cell all clones alias. Each list is a `Shared`
/// handle that `loadLists` replaces (Java assigns a new unmodifiable list to the field and never
/// mutates the old one), so a list handed out by a getter keeps its Java identity.
///
/// GUIDE GAP: OWNERSHIP.tsv lists `innerClasses` / `inlinedClasses` / `fields` / `methods` as
/// by-value lists and `listsLoaded` as a plain field of `JavaClass`; this aliased state needs an
/// `overrides.tsv` row (rule 13b / Tables), which this file cannot add.
struct JavaClassState {
	inner_classes: Shared<JList<JavaClass>>,
	inlined_classes: Shared<JList<JavaClass>>,
	fields: Shared<JList<JavaField>>,
	methods: Shared<JList<JavaMethod>>,
	lists_loaded: bool,
}

/// Java `public final class JavaClass implements JavaNode`.
///
/// TYPES.tsv: value scope, `java` equality. `cls` is a root arena node (`ClassId`), so members
/// reading it take `root`; members that decompile or convert nodes (which caches the Java node in
/// `ClassNode.javaNode`) take `&mut RootNode`.
///
/// `decompiler`: OWNERSHIP.tsv says `Option<JadxDecompiler>` by value, but the decompiler owns
/// the root, which owns `ClassNode.javaNode` (this object): a back-reference to the owner, so it
/// is a `WeakShared<JadxDecompiler>` upgraded on use (rule 13a/b; `overrides.tsv` row pending,
/// see guide gaps). `parent` is boxed (recursive type).
///
/// `equals` / `hashCode` / `toString` read the root: `java_equals`, `java_hash`, `to_jstring`.
/// Collections keyed by `JavaClass.equals` / `hashCode` (`DecompilerScheduler.added`) key on
/// `ClassNodeKey::of(root, jc.get_class_node())`: Java's `this == o || cls.equals(o.cls)` is
/// exactly `ClassNode.equals` of the two `cls` (identical handles share `cls`).
#[derive(Clone)]
pub struct JavaClass {
	decompiler: Option<WeakShared<JadxDecompiler>>,
	cls: ClassId,
	parent: Option<Box<JavaClass>>,
	state: Shared<JavaClassState>,
}

/// Not Java: `DecompilerScheduler.DepInfo` derives `Debug` and holds a `JavaClass`. Never used to
/// build output text.
impl std::fmt::Debug for JavaClass {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("JavaClass").field("cls", &self.cls).finish()
	}
}

fn new_state() -> Shared<JavaClassState> {
	Shared::new(JavaClassState {
		inner_classes: Shared::new(JList::empty_list()),
		inlined_classes: Shared::new(JList::empty_list()),
		fields: Shared::new(JList::empty_list()),
		methods: Shared::new(JList::empty_list()),
		lists_loaded: false,
	})
}

impl JavaClass {
	/// Java `JavaClass(ClassNode classNode, @NotNull JadxDecompiler decompiler)` (package-private).
	pub(crate) fn new_class_node_jadx_decompiler(class_node: ClassId, decompiler: Shared<JadxDecompiler>) -> JavaClass {
		JavaClass { decompiler: Some(decompiler.downgrade()), cls: class_node, parent: None, state: new_state() }
	}

	/// Inner classes constructor.
	/// Java `JavaClass(ClassNode classNode, @NotNull JavaClass parent)` (package-private).
	pub(crate) fn new_class_node_java_class(class_node: ClassId, parent: JavaClass) -> JavaClass {
		JavaClass { decompiler: None, cls: class_node, parent: Some(Box::new(parent)), state: new_state() }
	}

	/// Java `String getCode()`.
	pub fn get_code(&self, root: &mut RootNode) -> JStr {
		self.get_code_info(root).get_ref().get_code_str()
	}

	/// Java `@NotNull ICodeInfo getCodeInfo()`.
	pub fn get_code_info(&self, root: &mut RootNode) -> Shared<dyn ICodeInfo> {
		let code = self.load(root);
		if let Some(code) = code {
			return code;
		}
		with_class_unit(root, self.cls, |cx| ClassNode::decompile(cx, self.cls))
	}

	/// Java `void decompile()`.
	pub fn decompile(&self, root: &mut RootNode) {
		self.load(root);
	}

	/// Detect if calling load() would trigger a potentially expensive decompilation operation.
	/// Java `boolean loadingWouldRequireDecompilation()`.
	pub fn loading_would_require_decompilation(&self, root: &RootNode) -> bool {
		if self.state.get_ref().lists_loaded {
			// lists are already populated, so it's safe regardless of the state of the class itself
			return false;
		}
		if ClassNode::get_state(root, self.cls).is_process_complete() {
			// decompilation has already finished
			return false;
		}
		true
	}

	/// Java `synchronized ICodeInfo reload()`.
	pub fn reload(&self, root: &mut RootNode) -> Shared<dyn ICodeInfo> {
		// JAVA: synchronized(this)
		self.state.get().lists_loaded = false;
		with_class_unit(root, self.cls, |cx| ClassNode::reload_code(cx, self.cls))
	}

	/// Java `void unload()`.
	pub fn unload(&self, root: &mut RootNode) {
		self.state.get().lists_loaded = false;
		with_class_unit(root, self.cls, |cx| ClassNode::unload_code(cx, self.cls));
	}

	/// Java `boolean isNoCode()`.
	pub fn is_no_code(&self, root: &RootNode) -> bool {
		root.arenas.classes[self.cls].contains_a_flag(AFlag::DONT_GENERATE)
	}

	/// Java `boolean isInner()`.
	pub fn is_inner(&self, root: &RootNode) -> bool {
		ClassNode::is_inner(root, self.cls)
	}

	/// Java `synchronized String getSmali()`.
	pub fn get_smali(&self, root: &mut RootNode) -> JStr {
		// JAVA: synchronized(this)
		ClassNode::get_disassembled_code(root, self.cls)
	}

	// isOwnCodeAnnotation / getCodeNodeRef: see `impl JavaNode for JavaClass` below.

	/// Internal API. Not Stable!
	/// Java `@ApiStatus.Internal ClassNode getClassNode()`.
	pub fn get_class_node(&self) -> ClassId {
		self.cls
	}

	/// Decompile class and loads internal lists of fields, methods, etc.
	/// Do nothing if already loaded.
	///
	/// Java `private synchronized @Nullable ICodeInfo load()`: code info if decompilation was
	/// executed, null otherwise.
	fn load(&self, root: &mut RootNode) -> Option<Shared<dyn ICodeInfo>> {
		// JAVA: synchronized(this)
		if self.state.get_ref().lists_loaded {
			return None;
		}
		let code: Option<Shared<dyn ICodeInfo>>;
		if ClassNode::get_state(root, self.cls).is_process_complete() {
			// already decompiled -> class internals loaded
			code = None;
		} else {
			code = Some(with_class_unit(root, self.cls, |cx| ClassNode::decompile(cx, self.cls)));
		}
		self.load_lists(root);
		code
	}

	/// Java `private void loadLists()`.
	fn load_lists(&self, root: &mut RootNode) {
		self.state.get().lists_loaded = true;
		let root_decompiler: Shared<JadxDecompiler> = self.get_root_decompiler();
		// Copy the IDs out: the conversions below need `&mut RootNode`.
		let inner_classes: Vec<ClassId> = ClassNode::get_inner_classes(root, self.cls).to_vec();
		let in_cls_count = inner_classes.len();
		if in_cls_count != 0 {
			let mut list: Vec<JavaClass> = Vec::with_capacity(in_cls_count);
			for inner in inner_classes {
				if !root.arenas.classes[inner].contains_a_flag(AFlag::DONT_GENERATE) {
					let java_class: JavaClass = jadx_decompiler::convert_class_node_with(&root_decompiler, root, inner);
					java_class.load_lists(root);
					list.push(java_class);
				}
			}
			self.state.get().inner_classes = Shared::new(JList::unmodifiable(list));
		}
		let inlined_classes: Vec<ClassId> = ClassNode::get_inlined_classes(root, self.cls).to_vec();
		let inlined_cls_count = inlined_classes.len();
		if inlined_cls_count != 0 {
			let mut list: Vec<JavaClass> = Vec::with_capacity(inlined_cls_count);
			for inner in inlined_classes {
				let java_class: JavaClass = jadx_decompiler::convert_class_node_with(&root_decompiler, root, inner);
				java_class.load_lists(root);
				list.push(java_class);
			}
			self.state.get().inlined_classes = Shared::new(JList::unmodifiable(list));
		}

		let cls_fields: Vec<FieldId> = ClassNode::get_fields(root, self.cls).to_vec();
		let fields_count = cls_fields.len();
		if fields_count != 0 {
			let mut flds: Vec<JavaField> = Vec::with_capacity(fields_count);
			for f in cls_fields {
				if !root.arenas.fields[f].contains_a_flag(AFlag::DONT_GENERATE) {
					flds.push(jadx_decompiler::convert_field_node_with(&root_decompiler, root, f));
				}
			}
			self.state.get().fields = Shared::new(JList::unmodifiable(flds));
		}

		let cls_methods: Vec<MethodId> = ClassNode::get_methods(root, self.cls).to_vec();
		let methods_count = cls_methods.len();
		if methods_count != 0 {
			let mut mths: Vec<JavaMethod> = Vec::with_capacity(methods_count);
			for m in cls_methods {
				if !root.arenas.methods[m].contains_a_flag(AFlag::DONT_GENERATE) {
					mths.push(jadx_decompiler::convert_method_node_with(&root_decompiler, root, m));
				}
			}
			{
				let root_ref: &RootNode = root;
				// mths.sort(Comparator.comparing(JavaMethod::getName)): stable, String.compareTo
				mths.sort_by(|a, b| {
					let a_name = a.get_name(root_ref).expect("NPE: JavaMethod.getName");
					let b_name = b.get_name(root_ref).expect("NPE: JavaMethod.getName");
					a_name.java_cmp(&b_name)
				});
			}
			self.state.get().methods = Shared::new(JList::unmodifiable(mths));
		}
	}

	/// Java package-private `JadxDecompiler getRootDecompiler()`. Returns a clone of the handle.
	pub(crate) fn get_root_decompiler(&self) -> Shared<JadxDecompiler> {
		if let Some(parent) = &self.parent {
			return parent.get_root_decompiler();
		}
		// Objects.requireNonNull(decompiler)
		self.decompiler.as_ref().expect("NPE: Objects.requireNonNull(decompiler)").upgrade()
	}

	/// Java `@Nullable ICodeAnnotation getAnnotationAt(int pos)`.
	pub fn get_annotation_at(&self, root: &mut RootNode, pos: i32) -> Option<Shared<dyn ICodeAnnotation>> {
		let code_info = self.get_code_info(root);
		let metadata = code_info.get_ref().get_code_metadata();
		let ann = metadata.get_ref().get_at(pos);
		ann
	}

	/// Java `Map<Integer, JavaNode> getUsageMap()`.
	///
	/// The values are fresh Java node objects from `JadxDecompiler.getJavaNodeByRef` (owned boxes;
	/// conversion caches into the nodes, so `root` stays `&mut`).
	pub fn get_usage_map(&self, root: &mut RootNode) -> HashMap<i32, Box<dyn JavaNode>> {
		let code_info = self.get_code_info(root);
		let metadata = code_info.get_ref().get_code_metadata();
		// Copy the entries out: the conversions below need `&mut RootNode` and must not run under
		// the metadata guard. Java's map is `CodeMetadataStorage.navMap` with the reversed
		// comparator, so its entrySet order is descending keys.
		let entries: Vec<(i32, Shared<dyn ICodeAnnotation>)> = {
			let metadata_guard = metadata.get_ref();
			let map = metadata_guard.get_as_map();
			if map.is_empty() || self.decompiler.is_none() {
				// JAVA: Collections.emptyMap() (immutable; no caller mutates it)
				return HashMap::new();
			}
			map.iter().rev().map(|(k, v)| (*k, v.clone())).collect()
		};
		let mut result_map: HashMap<i32, Box<dyn JavaNode>> = HashMap::with_capacity(entries.len());
		for (key, value) in entries {
			let code_position: i32 = key;
			let obj: Shared<dyn ICodeAnnotation> = value;
			// obj instanceof ICodeNodeRef
			if let Some(node_ref) = obj.downcast::<CodeNodeRef>(|a| a as &dyn std::any::Any) {
				let node_ref: CodeNodeRef = node_ref.get_ref().clone();
				// GUIDE GAP: JadxDecompiler has no lock-free `get_java_node_by_ref_with`; `get_ref`
				// panics if the caller holds the decompiler's exclusive guard.
				let node: Option<Box<dyn JavaNode>> = self.get_root_decompiler().get_ref().get_java_node_by_ref(root, &node_ref);
				if let Some(node) = node {
					result_map.insert(code_position, node);
				}
			}
		}
		result_map
	}

	/// Java `List<Integer> getUsePlacesFor(ICodeInfo codeInfo, JavaNode javaNode)`.
	pub fn get_use_places_for(&self, root: &RootNode, code_info: &Shared<dyn ICodeInfo>, java_node: &dyn JavaNode) -> JList<i32> {
		if !code_info.get_ref().has_metadata() {
			return JList::empty_list();
		}
		let mut result: JList<i32> = JList::new();
		let metadata: Shared<dyn ICodeMetadata> = code_info.get_ref().get_code_metadata();
		// `searchDown` is generic (`where Self: Sized`); CodeMetadataStorage is the only
		// ICodeMetadata implementor, so dispatch statically on it.
		let storage: Shared<CodeMetadataStorage> = metadata
			.downcast::<CodeMetadataStorage>(metadata_as_any)
			.expect("ClassCastException: ICodeMetadata is not a CodeMetadataStorage");
		storage.get_ref().search_down(0, |pos: i32, ann: Shared<dyn ICodeAnnotation>| {
			if java_node.is_own_code_annotation(root, &ann) {
				result.add(pos);
			}
			None::<()>
		});
		result
	}

	// getUseIn: see `impl JavaNode for JavaClass` below.

	/// Java `Integer getSourceLine(int decompiledLine)`. `Map.get` may return null.
	pub fn get_source_line(&self, root: &mut RootNode, decompiled_line: i32) -> Option<i32> {
		let code_info = self.get_code_info(root);
		let metadata = code_info.get_ref().get_code_metadata();
		let line = metadata.get_ref().get_line_mapping().get(&decompiled_line).copied();
		line
	}

	// getName / getFullName: see `impl JavaNode for JavaClass` below.

	/// Java `String getRawName()`.
	pub fn get_raw_name(&self, root: &RootNode) -> JStr {
		ClassNode::get_raw_name(root, self.cls)
	}

	/// Java `String getPackage()`. `ClassNode.getPackage()` may return null (rule 14c), passed on.
	pub fn get_package(&self, root: &RootNode) -> Option<JStr> {
		ClassNode::get_package(root, self.cls)
	}

	/// Java `JavaPackage getJavaPackage()`: `cls.getPackageNode().getJavaNode()`, which returns
	/// the lazily set (possibly null) `PackageNode.javaNode`.
	pub fn get_java_package<'a>(&self, root: &'a RootNode) -> Option<&'a JavaPackage> {
		let pkg = ClassNode::get_package_node(root, self.cls);
		root.arenas.packages[pkg].get_java_node()
	}

	// getDeclaringClass: see `impl JavaNode for JavaClass` below.

	/// Java `JavaClass getOriginalTopParentClass()`.
	pub fn get_original_top_parent_class(&self) -> &JavaClass {
		match &self.parent {
			None => self,
			Some(parent) => parent.get_original_top_parent_class(),
		}
	}

	/// Return top parent class which contains code of this class.
	/// Code parent can be different from original parent after move or inline
	///
	/// Java `JavaClass getTopParentClass()`: this if already a top class. `getCodeParent()` may
	/// convert (and cache) a class node, so it takes `&mut RootNode` and returns a handle clone
	/// (same Java object: `state` is shared). This is the one body; the `JavaNode` trait method
	/// should delegate here once the trait signature allows it (guide gap).
	pub fn get_top_parent_class(&self, root: &mut RootNode) -> JavaClass {
		let code_parent: Option<JavaClass> = self.get_code_parent(root);
		match code_parent {
			None => self.clone(),
			Some(code_parent) => code_parent.get_top_parent_class(root),
		}
	}

	/// Return parent class which contains code of this class.
	/// Code parent can be different for original parent after move or inline
	///
	/// Java `@Nullable JavaClass getCodeParent()`.
	pub fn get_code_parent(&self, root: &mut RootNode) -> Option<JavaClass> {
		let anonymous_cls_attr: Option<AttrRef<AnonymousClassAttr>> =
			root.arenas.classes[self.cls].get::<AnonymousClassAttr>(&a_type::ANONYMOUS_CLASS);
		if let Some(anonymous_cls_attr) = anonymous_cls_attr {
			// moved to usage class
			let outer_cls: ClassId = anonymous_cls_attr.get_ref().get_outer_cls();
			return Some(jadx_decompiler::convert_class_node_with(&self.get_root_decompiler(), root, outer_cls));
		}
		let inlined_attr: Option<AttrRef<InlinedAttr>> = root.arenas.classes[self.cls].get::<InlinedAttr>(&a_type::INLINED);
		if let Some(inlined_attr) = inlined_attr {
			let inline_cls: ClassId = inlined_attr.get_ref().get_inline_cls();
			return Some(jadx_decompiler::convert_class_node_with(&self.get_root_decompiler(), root, inline_cls));
		}
		self.parent.as_deref().cloned()
	}

	/// Java `AccessInfo getAccessInfo()`.
	pub fn get_access_info(&self, root: &RootNode) -> AccessInfo {
		ClassNode::get_access_flags(root, self.cls)
	}

	/// Java `List<JavaClass> getInnerClasses()`. Returns the handle of the current list object.
	pub fn get_inner_classes(&self, root: &mut RootNode) -> Shared<JList<JavaClass>> {
		self.load(root);
		self.state.get_ref().inner_classes.clone()
	}

	/// Java `List<JavaClass> getInlinedClasses()`. Returns the handle of the current list object.
	pub fn get_inlined_classes(&self, root: &mut RootNode) -> Shared<JList<JavaClass>> {
		self.load(root);
		self.state.get_ref().inlined_classes.clone()
	}

	/// Java `List<JavaField> getFields()`. Returns the handle of the current list object.
	pub fn get_fields(&self, root: &mut RootNode) -> Shared<JList<JavaField>> {
		self.load(root);
		self.state.get_ref().fields.clone()
	}

	/// Java `List<JavaMethod> getMethods()`. Returns the handle of the current list object.
	pub fn get_methods(&self, root: &mut RootNode) -> Shared<JList<JavaMethod>> {
		self.load(root);
		self.state.get_ref().methods.clone()
	}

	/// Java `@Nullable JavaMethod searchMethodByShortId(String shortId)`.
	pub fn search_method_by_short_id(&self, root: &mut RootNode, short_id: &JStr) -> Option<JavaMethod> {
		let method_node: Option<MethodId> = ClassNode::search_method_by_short_id(root, self.cls, short_id);
		let method_node = match method_node {
			None => return None,
			Some(m) => m,
		};
		Some(jadx_decompiler::convert_method_node_with(&self.get_root_decompiler(), root, method_node))
	}

	/// Java `List<JavaClass> getDependencies()`.
	pub fn get_dependencies(&self, root: &mut RootNode) -> JList<JavaClass> {
		let d: Shared<JadxDecompiler> = self.get_root_decompiler();
		// Copy the IDs out: the conversion needs `&mut RootNode`.
		let deps: Vec<ClassId> = ClassNode::get_dependencies(root, self.cls).to_vec();
		list_utils::map(&deps, |c: &ClassId| jadx_decompiler::convert_class_node_with(&d, root, *c))
	}

	/// Java `int getTotalDepsCount()`.
	pub fn get_total_deps_count(&self, root: &RootNode) -> i32 {
		ClassNode::get_total_deps_count(root, self.cls)
	}

	// removeAlias / getDefPos: see `impl JavaNode for JavaClass` below.

	/// Java `boolean equals(Object o)`. `this == o` is identity of the shared Java object; no Java
	/// caller passes null or another type.
	pub fn java_equals(&self, root: &RootNode, o: &JavaClass) -> bool {
		self.state.ptr_eq(&o.state) || ClassNode::java_equals(root, self.cls, o.cls)
	}

	/// Java `int hashCode()`.
	pub fn java_hash(&self, root: &RootNode) -> i32 {
		ClassNode::java_hash(root, self.cls)
	}

	/// Java `String toString()`.
	pub fn to_jstring(&self, root: &RootNode) -> JStr {
		self.get_full_name(root)
	}
}

crate::java_to_string_root!(JavaClass);

/// `Shared::downcast` never calls its `as_any` argument (the type is recorded at `new`);
/// `ICodeMetadata` has no `Any` supertrait to coerce through.
fn metadata_as_any(_: &dyn ICodeMetadata) -> &dyn std::any::Any {
	unreachable!("Shared::downcast never calls as_any")
}

/// Not a Java member: Java calls `cls.decompile()` / `cls.reloadCode()` / `cls.unloadCode()`
/// directly on the `ClassNode`; their ports take `cx`, so the unit holding `cls` is checked out of
/// `root` for the call (as `Ctx::with_unit` does) and put back even when the call throws.
fn with_class_unit<R>(root: &mut RootNode, cls: ClassId, f: impl FnOnce(&mut Ctx<'_>) -> R) -> R {
	let _ = cls;
	let unit_id: UnitId = todo!(
		"JavaClass.java:62: class -> UnitId lookup is not specified by ir/context.rs (RootNode.take_unit takes a UnitId; Unit.top is the top-level ClassId)"
	);
	#[allow(unreachable_code)]
	{
		let mut unit: Unit = root.take_unit(unit_id);
		let r = java_try(|| Ok(f(&mut Ctx { root: &mut *root, unit: &mut unit, mth: None })));
		root.put_unit(unit);
		match r {
			Ok(v) => v,
			Err(e) => throw(e),
		}
	}
}

impl JavaNode for JavaClass {
	/// Java `ICodeNodeRef getCodeNodeRef()`.
	fn get_code_node_ref(&self) -> CodeNodeRef {
		CodeNodeRef::Class(self.cls)
	}

	/// Java `String getName()`. Never null for a class.
	fn get_name(&self, root: &RootNode) -> Option<JStr> {
		Some(ClassNode::get_short_name(root, self.cls))
	}

	/// Java `String getFullName()`.
	fn get_full_name(&self, root: &RootNode) -> JStr {
		ClassNode::get_full_name(root, self.cls)
	}

	/// Java `@Nullable JavaClass getDeclaringClass()`.
	fn get_declaring_class(&self) -> Option<&JavaClass> {
		self.parent.as_deref()
	}

	/// Java `JavaClass getTopParentClass()` through the `JavaNode` trait. The inherent
	/// `JavaClass::get_top_parent_class(&mut RootNode) -> JavaClass` is the port of the body;
	/// once the trait method is `(&self, &mut RootNode) -> Option<JavaClass>` this delegates to it
	/// as `Some(JavaClass::get_top_parent_class(self, root))` (guide gap).
	fn get_top_parent_class<'a>(&'a self, root: &'a RootNode) -> Option<&'a JavaClass> {
		let _ = root;
		todo!(
			"JavaClass.java:289: getTopParentClass via getCodeParent calls JadxDecompiler.convertClassNode, which caches into ClassNode.javaNode and needs &mut RootNode; the JavaNode trait signature gives &RootNode and a borrowed result"
		)
	}

	/// Java `int getDefPos()`.
	fn get_def_pos(&self, root: &RootNode) -> i32 {
		root.arenas.classes[self.cls].get_def_position()
	}

	/// Java `List<JavaNode> getUseIn()`.
	///
	/// Body once the trait is `(&self, root: &mut RootNode) -> JList<Box<dyn JavaNode>>` (guide gap):
	/// `ClassNode::get_use_in(root, self.cls)` mapped to `CodeNodeRef::Class` (Java passes
	/// `List<ClassNode>` as `Collection<? extends ICodeNodeRef>`), then
	/// `getRootDecompiler().convertNodes(..)`.
	fn get_use_in<'a>(&'a self, root: &'a RootNode) -> JList<&'a dyn JavaNode> {
		let _ = root;
		todo!(
			"JavaClass.java:244: getRootDecompiler().convertNodes(cls.getUseIn()): JadxDecompiler.convert_nodes takes &mut RootNode and returns JList<Box<dyn JavaNode>>; the JavaNode trait gives &RootNode and JList<&dyn JavaNode>"
		)
	}

	/// Java `void removeAlias()`.
	fn remove_alias(&self, root: &mut RootNode) {
		ClassNode::remove_alias(root, self.cls);
	}

	/// Java `boolean isOwnCodeAnnotation(ICodeAnnotation ann)`.
	fn is_own_code_annotation(&self, root: &RootNode, ann: &Shared<dyn ICodeAnnotation>) -> bool {
		let ann_type = ann.get_ref().get_ann_type();
		if ann_type == AnnType::CLASS {
			// ann.equals(cls): an annotation of type CLASS is an ICodeNodeRef (ClassNode).
			return match ann.downcast::<CodeNodeRef>(|a| a as &dyn std::any::Any) {
				Some(node_ref) => {
					let node_ref = node_ref.get_ref().clone();
					node_ref.java_equals(root, &CodeNodeRef::Class(self.cls))
				}
				// JAVA: a non-ClassNode annotation's equals(cls) is false
				None => false,
			};
		}
		false
	}
}
