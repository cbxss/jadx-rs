// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/FeatureSet.java (+ FeatureSetBuilder, FeatureSetImpl)
//! `FeatureSet` (interface) + `FeatureSetImpl` (its only implementation) + `FeatureSetBuilder`
//! (PORTING.md 19n). The package-private helper `FeatureSetUtil` (two static `isSupported`
//! overloads, used only by `FeatureSet`'s default methods) is folded in as private functions.
//!
//! Every interface of the jar (`FeatureSet`, `NameSupport`, `DescSupport`, `ClassSupport`,
//! `MemberSupport`, `LocalSupport`) has exactly one implementation (`FeatureSetImpl.*Impl`), so
//! each is rendered as a concrete immutable struct named after the interface; the `*Impl` names
//! are type aliases. `ClassSupportImpl extends NameSupportImpl` (and Member/Local likewise) is
//! composition: the struct holds a `NameSupport` and forwards `src_names` / `dst_names`.
//! The impls define no `equals`/`hashCode`/`toString`, so no `PartialEq`/`Hash` is derived.

use jadx_java::java::util::JavaEnum;

// ---------------------------------------------------------------------------------------------
// FeatureSet nested enums
// ---------------------------------------------------------------------------------------------

/// Java `enum FeatureSet.FeaturePresence { REQUIRED, OPTIONAL, ABSENT }`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum FeaturePresence {
	Required,
	Optional,
	Absent,
}

impl FeaturePresence {
	/// Java `Enum.name()` (also `toString()`).
	pub fn name(self) -> &'static str {
		match self {
			FeaturePresence::Required => "REQUIRED",
			FeaturePresence::Optional => "OPTIONAL",
			FeaturePresence::Absent => "ABSENT",
		}
	}
}

impl JavaEnum for FeaturePresence {
	const VALUES: &'static [Self] = &[FeaturePresence::Required, FeaturePresence::Optional, FeaturePresence::Absent];

	fn ordinal(self) -> usize {
		self as usize
	}
}

/// Java `enum FeatureSet.MetadataSupport { NONE, FIXED, ARBITRARY }`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum MetadataSupport {
	None,
	Fixed,
	Arbitrary,
}

impl MetadataSupport {
	/// Java `Enum.name()` (also `toString()`).
	pub fn name(self) -> &'static str {
		match self {
			MetadataSupport::None => "NONE",
			MetadataSupport::Fixed => "FIXED",
			MetadataSupport::Arbitrary => "ARBITRARY",
		}
	}
}

impl JavaEnum for MetadataSupport {
	const VALUES: &'static [Self] = &[MetadataSupport::None, MetadataSupport::Fixed, MetadataSupport::Arbitrary];

	fn ordinal(self) -> usize {
		self as usize
	}
}

/// Java `enum FeatureSet.ElementCommentSupport { NAMESPACED, SHARED, NONE }`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum ElementCommentSupport {
	Namespaced,
	Shared,
	None,
}

impl ElementCommentSupport {
	/// Java `Enum.name()` (also `toString()`).
	pub fn name(self) -> &'static str {
		match self {
			ElementCommentSupport::Namespaced => "NAMESPACED",
			ElementCommentSupport::Shared => "SHARED",
			ElementCommentSupport::None => "NONE",
		}
	}
}

impl JavaEnum for ElementCommentSupport {
	const VALUES: &'static [Self] =
		&[ElementCommentSupport::Namespaced, ElementCommentSupport::Shared, ElementCommentSupport::None];

	fn ordinal(self) -> usize {
		self as usize
	}
}

// ---------------------------------------------------------------------------------------------
// FeatureSet nested interfaces (= FeatureSetImpl nested classes)
// ---------------------------------------------------------------------------------------------

/// Java `interface FeatureSet.NameSupport`, implemented by `FeatureSetImpl.NameSupportImpl`.
#[derive(Clone, Copy, Debug)]
pub struct NameSupport {
	src_names: FeaturePresence,
	dst_names: FeaturePresence,
}

/// Java `FeatureSetImpl.NameSupportImpl`.
pub type NameSupportImpl = NameSupport;

impl NameSupport {
	/// Java `NameSupportImpl(FeaturePresence srcNames, FeaturePresence dstNames)`.
	pub(crate) fn new(src_names: FeaturePresence, dst_names: FeaturePresence) -> NameSupport {
		NameSupport { src_names, dst_names }
	}

	pub fn src_names(&self) -> FeaturePresence {
		self.src_names
	}

	pub fn dst_names(&self) -> FeaturePresence {
		self.dst_names
	}
}

/// Java `interface FeatureSet.DescSupport`, implemented by `FeatureSetImpl.DescSupportImpl`.
#[derive(Clone, Copy, Debug)]
pub struct DescSupport {
	src_descriptors: FeaturePresence,
	dst_descriptors: FeaturePresence,
}

/// Java `FeatureSetImpl.DescSupportImpl`.
pub type DescSupportImpl = DescSupport;

impl DescSupport {
	/// Java `DescSupportImpl(FeaturePresence srcDescriptors, FeaturePresence dstDescriptors)`.
	pub(crate) fn new(src_descriptors: FeaturePresence, dst_descriptors: FeaturePresence) -> DescSupport {
		DescSupport { src_descriptors, dst_descriptors }
	}

	pub fn src_descs(&self) -> FeaturePresence {
		self.src_descriptors
	}

	pub fn dst_descs(&self) -> FeaturePresence {
		self.dst_descriptors
	}
}

/// Java `interface FeatureSet.ClassSupport extends NameSupport`, implemented by
/// `FeatureSetImpl.ClassSupportImpl extends NameSupportImpl`.
#[derive(Clone, Copy, Debug)]
pub struct ClassSupport {
	names: NameSupport,
	has_repackaging: bool,
}

/// Java `FeatureSetImpl.ClassSupportImpl`.
pub type ClassSupportImpl = ClassSupport;

impl ClassSupport {
	/// Java `ClassSupportImpl(NameSupport names, boolean hasRepackaging)`
	/// (`super(names.srcNames(), names.dstNames())`).
	pub(crate) fn new(names: &NameSupport, has_repackaging: bool) -> ClassSupport {
		ClassSupport { names: NameSupport::new(names.src_names(), names.dst_names()), has_repackaging }
	}

	/// The `NameSupport` view of this object (Java upcast).
	pub fn as_name_support(&self) -> &NameSupport {
		&self.names
	}

	pub fn src_names(&self) -> FeaturePresence {
		self.names.src_names()
	}

	pub fn dst_names(&self) -> FeaturePresence {
		self.names.dst_names()
	}

	pub fn has_repackaging(&self) -> bool {
		self.has_repackaging
	}
}

/// Java `interface FeatureSet.MemberSupport extends NameSupport, DescSupport`, implemented by
/// `FeatureSetImpl.MemberSupportImpl extends NameSupportImpl`.
#[derive(Clone, Copy, Debug)]
pub struct MemberSupport {
	names: NameSupport,
	descriptors: DescSupport,
}

/// Java `FeatureSetImpl.MemberSupportImpl`.
pub type MemberSupportImpl = MemberSupport;

impl MemberSupport {
	/// Java `MemberSupportImpl(NameSupport names, DescSupport descriptors)`.
	pub(crate) fn new(names: &NameSupport, descriptors: DescSupport) -> MemberSupport {
		MemberSupport { names: NameSupport::new(names.src_names(), names.dst_names()), descriptors }
	}

	/// The `NameSupport` view of this object (Java upcast).
	pub fn as_name_support(&self) -> &NameSupport {
		&self.names
	}

	/// The `DescSupport` view of this object (Java upcast).
	pub fn as_desc_support(&self) -> &DescSupport {
		&self.descriptors
	}

	pub fn src_names(&self) -> FeaturePresence {
		self.names.src_names()
	}

	pub fn dst_names(&self) -> FeaturePresence {
		self.names.dst_names()
	}

	pub fn src_descs(&self) -> FeaturePresence {
		self.descriptors.src_descs()
	}

	pub fn dst_descs(&self) -> FeaturePresence {
		self.descriptors.dst_descs()
	}
}

/// Java `interface FeatureSet.LocalSupport extends NameSupport, DescSupport`, implemented by
/// `FeatureSetImpl.LocalSupportImpl extends NameSupportImpl`.
#[derive(Clone, Copy, Debug)]
pub struct LocalSupport {
	positions: FeaturePresence,
	lv_indices: FeaturePresence,
	lvt_row_indices: FeaturePresence,
	start_op_indices: FeaturePresence,
	end_op_indices: FeaturePresence,
	names: NameSupport,
	descriptors: DescSupport,
}

/// Java `FeatureSetImpl.LocalSupportImpl`.
pub type LocalSupportImpl = LocalSupport;

impl LocalSupport {
	/// Java `LocalSupportImpl(positions, lvIndices, lvtRowIndices, startOpIndices, endOpIndices,
	/// NameSupport names, DescSupport descriptors)`.
	#[allow(clippy::too_many_arguments)]
	pub(crate) fn new(
		positions: FeaturePresence,
		lv_indices: FeaturePresence,
		lvt_row_indices: FeaturePresence,
		start_op_indices: FeaturePresence,
		end_op_indices: FeaturePresence,
		names: &NameSupport,
		descriptors: DescSupport,
	) -> LocalSupport {
		LocalSupport {
			positions,
			lv_indices,
			lvt_row_indices,
			start_op_indices,
			end_op_indices,
			names: NameSupport::new(names.src_names(), names.dst_names()),
			descriptors,
		}
	}

	/// The `NameSupport` view of this object (Java upcast).
	pub fn as_name_support(&self) -> &NameSupport {
		&self.names
	}

	/// The `DescSupport` view of this object (Java upcast).
	pub fn as_desc_support(&self) -> &DescSupport {
		&self.descriptors
	}

	pub fn positions(&self) -> FeaturePresence {
		self.positions
	}

	pub fn lv_indices(&self) -> FeaturePresence {
		self.lv_indices
	}

	pub fn lvt_row_indices(&self) -> FeaturePresence {
		self.lvt_row_indices
	}

	pub fn start_op_indices(&self) -> FeaturePresence {
		self.start_op_indices
	}

	pub fn end_op_indices(&self) -> FeaturePresence {
		self.end_op_indices
	}

	pub fn src_names(&self) -> FeaturePresence {
		self.names.src_names()
	}

	pub fn dst_names(&self) -> FeaturePresence {
		self.names.dst_names()
	}

	pub fn src_descs(&self) -> FeaturePresence {
		self.descriptors.src_descs()
	}

	pub fn dst_descs(&self) -> FeaturePresence {
		self.descriptors.dst_descs()
	}
}

// ---------------------------------------------------------------------------------------------
// FeatureSet / FeatureSetImpl
// ---------------------------------------------------------------------------------------------

/// Java `interface FeatureSet`, implemented by `FeatureSetImpl` (the only implementation; built
/// by `FeatureSetBuilder.build()`).
#[derive(Clone, Debug)]
pub struct FeatureSet {
	has_namespaces: bool,
	file_metadata: MetadataSupport,
	element_metadata: MetadataSupport,
	packages: NameSupport,
	classes: ClassSupport,
	fields: MemberSupport,
	methods: MemberSupport,
	args: LocalSupport,
	vars: LocalSupport,
	element_comments: ElementCommentSupport,
	has_file_comments: bool,
}

/// Java `class FeatureSetImpl implements FeatureSet`.
pub type FeatureSetImpl = FeatureSet;

impl FeatureSet {
	/// Java `FeatureSetImpl(hasNamespaces, fileMetadata, elementMetadata, packages, classes,
	/// fields, methods, args, vars, elementComments, hasFileComments)`.
	#[allow(clippy::too_many_arguments)]
	pub(crate) fn new(
		has_namespaces: bool,
		file_metadata: MetadataSupport,
		element_metadata: MetadataSupport,
		packages: NameSupport,
		classes: ClassSupport,
		fields: MemberSupport,
		methods: MemberSupport,
		args: LocalSupport,
		vars: LocalSupport,
		element_comments: ElementCommentSupport,
		has_file_comments: bool,
	) -> FeatureSet {
		FeatureSet {
			has_namespaces,
			file_metadata,
			element_metadata,
			packages,
			classes,
			fields,
			methods,
			args,
			vars,
			element_comments,
			has_file_comments,
		}
	}

	pub fn has_namespaces(&self) -> bool {
		self.has_namespaces
	}

	pub fn file_metadata(&self) -> MetadataSupport {
		self.file_metadata
	}

	pub fn element_metadata(&self) -> MetadataSupport {
		self.element_metadata
	}

	pub fn packages(&self) -> &NameSupport {
		&self.packages
	}

	pub fn classes(&self) -> &ClassSupport {
		&self.classes
	}

	pub fn fields(&self) -> &MemberSupport {
		&self.fields
	}

	pub fn methods(&self) -> &MemberSupport {
		&self.methods
	}

	pub fn args(&self) -> &LocalSupport {
		&self.args
	}

	pub fn vars(&self) -> &LocalSupport {
		&self.vars
	}

	pub fn element_comments(&self) -> ElementCommentSupport {
		self.element_comments
	}

	pub fn has_file_comments(&self) -> bool {
		self.has_file_comments
	}

	/// Java `default boolean supportsPackages()`.
	pub fn supports_packages(&self) -> bool {
		self.packages().src_names() != FeaturePresence::Absent
			|| self.packages().dst_names() != FeaturePresence::Absent
	}

	/// Java `default boolean supportsClasses()`.
	pub fn supports_classes(&self) -> bool {
		self.classes().src_names() != FeaturePresence::Absent || self.classes().dst_names() != FeaturePresence::Absent
	}

	/// Java `default boolean supportsFields()` (`FeatureSetUtil.isSupported(fields())`).
	pub fn supports_fields(&self) -> bool {
		is_supported_member_support(self.fields())
	}

	/// Java `default boolean supportsMethods()`.
	pub fn supports_methods(&self) -> bool {
		is_supported_member_support(self.methods())
	}

	/// Java `default boolean supportsArgs()` (`FeatureSetUtil.isSupported(args())`).
	pub fn supports_args(&self) -> bool {
		is_supported_local_support(self.args())
	}

	/// Java `default boolean supportsVars()`.
	pub fn supports_vars(&self) -> bool {
		is_supported_local_support(self.vars())
	}
}

/// Java `FeatureSetUtil.isSupported(FeatureSet.MemberSupport members)`.
fn is_supported_member_support(members: &MemberSupport) -> bool {
	!(members.src_names() == FeaturePresence::Absent
		&& members.dst_names() == FeaturePresence::Absent
		&& members.src_descs() == FeaturePresence::Absent
		&& members.dst_descs() == FeaturePresence::Absent)
}

/// Java `FeatureSetUtil.isSupported(FeatureSet.LocalSupport locals)`.
fn is_supported_local_support(locals: &LocalSupport) -> bool {
	!(locals.positions() == FeaturePresence::Absent
		&& locals.lv_indices() == FeaturePresence::Absent
		&& locals.lvt_row_indices() == FeaturePresence::Absent
		&& locals.start_op_indices() == FeaturePresence::Absent
		&& locals.end_op_indices() == FeaturePresence::Absent
		&& locals.src_names() == FeaturePresence::Absent
		&& locals.dst_names() == FeaturePresence::Absent
		&& locals.src_descs() == FeaturePresence::Absent
		&& locals.dst_descs() == FeaturePresence::Absent)
}

// ---------------------------------------------------------------------------------------------
// FeatureSetBuilder
// ---------------------------------------------------------------------------------------------

/// `initWithFullSupport ? OPTIONAL : ABSENT`, repeated throughout the builders.
fn full_or_absent(init_with_full_support: bool) -> FeaturePresence {
	if init_with_full_support { FeaturePresence::Optional } else { FeaturePresence::Absent }
}

/// Java `@ApiStatus.Experimental public class FeatureSetBuilder`. The `with*` methods mutate and
/// return `this` (`&mut Self`); `Consumer<XBuilder>` parameters are `FnOnce(&mut XBuilder)`.
#[derive(Clone, Debug)]
pub struct FeatureSetBuilder {
	has_namespaces: bool,
	file_metadata: MetadataSupport,
	element_metadata: MetadataSupport,
	packages: NameFeatureBuilder,
	classes: ClassSupportBuilder,
	fields: MemberSupportBuilder,
	methods: MemberSupportBuilder,
	args: LocalSupportBuilder,
	vars: LocalSupportBuilder,
	element_comments: ElementCommentSupport,
	has_file_comments: bool,
}

impl FeatureSetBuilder {
	/// Java `public static FeatureSetBuilder create()` (`new FeatureSetBuilder(false)`).
	pub fn create() -> FeatureSetBuilder {
		FeatureSetBuilder::new(false)
	}

	/// Java `public static FeatureSetBuilder createFrom(FeatureSet featureSet)`.
	pub fn create_from(feature_set: &FeatureSet) -> FeatureSetBuilder {
		FeatureSetBuilder::new_all(
			feature_set.has_namespaces(),
			feature_set.file_metadata(),
			feature_set.element_metadata(),
			NameFeatureBuilder::from_name_support(feature_set.packages()),
			ClassSupportBuilder::from_class_support(feature_set.classes()),
			MemberSupportBuilder::from_member_support(feature_set.fields()),
			MemberSupportBuilder::from_member_support(feature_set.methods()),
			LocalSupportBuilder::from_local_support(feature_set.args()),
			LocalSupportBuilder::from_local_support(feature_set.vars()),
			feature_set.element_comments(),
			feature_set.has_file_comments(),
		)
	}

	/// Java `@ApiStatus.Internal public FeatureSetBuilder(boolean initWithFullSupport)`.
	pub fn new(init_with_full_support: bool) -> FeatureSetBuilder {
		let metadata =
			if init_with_full_support { MetadataSupport::Arbitrary } else { MetadataSupport::None };
		FeatureSetBuilder::new_all(
			init_with_full_support,
			metadata,
			metadata,
			NameFeatureBuilder::new_full(init_with_full_support),
			ClassSupportBuilder::new_full(init_with_full_support),
			MemberSupportBuilder::new_full(init_with_full_support),
			MemberSupportBuilder::new_full(init_with_full_support),
			LocalSupportBuilder::new_full(init_with_full_support),
			LocalSupportBuilder::new_full(init_with_full_support),
			if init_with_full_support { ElementCommentSupport::Namespaced } else { ElementCommentSupport::None },
			init_with_full_support,
		)
	}

	/// Java package-private all-fields constructor.
	#[allow(clippy::too_many_arguments)]
	pub(crate) fn new_all(
		has_namespaces: bool,
		file_metadata: MetadataSupport,
		element_metadata: MetadataSupport,
		packages: NameFeatureBuilder,
		classes: ClassSupportBuilder,
		fields: MemberSupportBuilder,
		methods: MemberSupportBuilder,
		args: LocalSupportBuilder,
		vars: LocalSupportBuilder,
		element_comments: ElementCommentSupport,
		has_file_comments: bool,
	) -> FeatureSetBuilder {
		FeatureSetBuilder {
			has_namespaces,
			file_metadata,
			element_metadata,
			packages,
			classes,
			fields,
			methods,
			args,
			vars,
			element_comments,
			has_file_comments,
		}
	}

	pub fn with_namespaces(&mut self, value: bool) -> &mut Self {
		self.has_namespaces = value;
		self
	}

	pub fn with_file_metadata(&mut self, feature_presence: MetadataSupport) -> &mut Self {
		self.file_metadata = feature_presence;
		self
	}

	pub fn with_element_metadata(&mut self, feature_presence: MetadataSupport) -> &mut Self {
		self.element_metadata = feature_presence;
		self
	}

	pub fn with_packages(&mut self, feature_applier: impl FnOnce(&mut NameFeatureBuilder)) -> &mut Self {
		feature_applier(&mut self.packages);
		self
	}

	pub fn with_classes(&mut self, feature_applier: impl FnOnce(&mut ClassSupportBuilder)) -> &mut Self {
		feature_applier(&mut self.classes);
		self
	}

	pub fn with_fields(&mut self, feature_applier: impl FnOnce(&mut MemberSupportBuilder)) -> &mut Self {
		feature_applier(&mut self.fields);
		self
	}

	pub fn with_methods(&mut self, feature_applier: impl FnOnce(&mut MemberSupportBuilder)) -> &mut Self {
		feature_applier(&mut self.methods);
		self
	}

	pub fn with_args(&mut self, feature_applier: impl FnOnce(&mut LocalSupportBuilder)) -> &mut Self {
		feature_applier(&mut self.args);
		self
	}

	pub fn with_vars(&mut self, feature_applier: impl FnOnce(&mut LocalSupportBuilder)) -> &mut Self {
		feature_applier(&mut self.vars);
		self
	}

	pub fn with_element_comments(&mut self, feature_presence: ElementCommentSupport) -> &mut Self {
		self.element_comments = feature_presence;
		self
	}

	pub fn with_file_comments(&mut self, value: bool) -> &mut Self {
		self.has_file_comments = value;
		self
	}

	/// Java `public FeatureSet build()`.
	pub fn build(&self) -> FeatureSet {
		FeatureSet::new(
			self.has_namespaces,
			self.file_metadata,
			self.element_metadata,
			self.packages.build(),
			self.classes.build(),
			self.fields.build(),
			self.methods.build(),
			self.args.build(),
			self.vars.build(),
			self.element_comments,
			self.has_file_comments,
		)
	}
}

/// Java `public static class FeatureSetBuilder.ClassSupportBuilder`.
#[derive(Clone, Debug)]
pub struct ClassSupportBuilder {
	names: NameFeatureBuilder,
	has_repackaging: bool,
}

impl ClassSupportBuilder {
	/// Java `ClassSupportBuilder()` (`this(false)`).
	pub(crate) fn new() -> ClassSupportBuilder {
		ClassSupportBuilder::new_full(false)
	}

	/// Java `ClassSupportBuilder(boolean initWithFullSupport)`.
	pub(crate) fn new_full(init_with_full_support: bool) -> ClassSupportBuilder {
		ClassSupportBuilder {
			names: NameFeatureBuilder::new_full(init_with_full_support),
			has_repackaging: init_with_full_support,
		}
	}

	/// Java `ClassSupportBuilder(FeatureSet.ClassSupport classFeature)`.
	pub(crate) fn from_class_support(class_feature: &ClassSupport) -> ClassSupportBuilder {
		ClassSupportBuilder {
			names: NameFeatureBuilder::from_name_support(class_feature.as_name_support()),
			has_repackaging: class_feature.has_repackaging(),
		}
	}

	pub fn with_src_names(&mut self, feature_presence: FeaturePresence) -> &mut Self {
		self.names.with_src_names(feature_presence);
		self
	}

	pub fn with_dst_names(&mut self, feature_presence: FeaturePresence) -> &mut Self {
		self.names.with_dst_names(feature_presence);
		self
	}

	pub fn with_repackaging(&mut self, value: bool) -> &mut Self {
		self.has_repackaging = value;
		self
	}

	pub fn build(&self) -> ClassSupport {
		ClassSupport::new(&self.names.build(), self.has_repackaging)
	}
}

/// Java `public static class FeatureSetBuilder.MemberSupportBuilder`.
#[derive(Clone, Debug)]
pub struct MemberSupportBuilder {
	names: NameFeatureBuilder,
	descriptors: DescFeatureBuilder,
}

impl MemberSupportBuilder {
	/// Java `MemberSupportBuilder()` (`this(false)`).
	pub(crate) fn new() -> MemberSupportBuilder {
		MemberSupportBuilder::new_full(false)
	}

	/// Java `MemberSupportBuilder(boolean initWithFullSupport)`.
	pub(crate) fn new_full(init_with_full_support: bool) -> MemberSupportBuilder {
		MemberSupportBuilder {
			names: NameFeatureBuilder::new_full(init_with_full_support),
			descriptors: DescFeatureBuilder::new_full(init_with_full_support),
		}
	}

	/// Java `MemberSupportBuilder(FeatureSet.MemberSupport memberSupport)`.
	pub(crate) fn from_member_support(member_support: &MemberSupport) -> MemberSupportBuilder {
		MemberSupportBuilder {
			names: NameFeatureBuilder::from_name_support(member_support.as_name_support()),
			descriptors: DescFeatureBuilder::from_desc_support(member_support.as_desc_support()),
		}
	}

	pub fn with_src_names(&mut self, feature_presence: FeaturePresence) -> &mut Self {
		self.names.with_src_names(feature_presence);
		self
	}

	pub fn with_dst_names(&mut self, feature_presence: FeaturePresence) -> &mut Self {
		self.names.with_dst_names(feature_presence);
		self
	}

	pub fn with_src_descs(&mut self, feature_presence: FeaturePresence) -> &mut Self {
		self.descriptors.with_src_descs(feature_presence);
		self
	}

	pub fn with_dst_descs(&mut self, feature_presence: FeaturePresence) -> &mut Self {
		self.descriptors.with_dst_descs(feature_presence);
		self
	}

	pub fn build(&self) -> MemberSupport {
		MemberSupport::new(&self.names.build(), self.descriptors.build())
	}
}

/// Java `public static class FeatureSetBuilder.LocalSupportBuilder`.
#[derive(Clone, Debug)]
pub struct LocalSupportBuilder {
	positions: FeaturePresence,
	lv_indices: FeaturePresence,
	lvt_row_indices: FeaturePresence,
	start_op_indices: FeaturePresence,
	end_op_indices: FeaturePresence,
	names: NameFeatureBuilder,
	descriptors: DescFeatureBuilder,
}

impl LocalSupportBuilder {
	/// Java `LocalSupportBuilder()` (`this(false)`).
	pub(crate) fn new() -> LocalSupportBuilder {
		LocalSupportBuilder::new_full(false)
	}

	/// Java `LocalSupportBuilder(boolean initWithFullSupport)`. As in 0.8.0, the names and
	/// descriptors builders are created with the no-arg constructors (`ABSENT`) even when
	/// `initWithFullSupport` is true.
	pub(crate) fn new_full(init_with_full_support: bool) -> LocalSupportBuilder {
		let p = full_or_absent(init_with_full_support);
		LocalSupportBuilder {
			positions: p,
			lv_indices: p,
			lvt_row_indices: p,
			start_op_indices: p,
			end_op_indices: p,
			names: NameFeatureBuilder::new(),
			descriptors: DescFeatureBuilder::new(),
		}
	}

	/// Java `LocalSupportBuilder(FeatureSet.LocalSupport localSupport)`.
	pub(crate) fn from_local_support(local_support: &LocalSupport) -> LocalSupportBuilder {
		LocalSupportBuilder {
			positions: local_support.positions(),
			lv_indices: local_support.lv_indices(),
			lvt_row_indices: local_support.lvt_row_indices(),
			start_op_indices: local_support.start_op_indices(),
			end_op_indices: local_support.end_op_indices(),
			names: NameFeatureBuilder::from_name_support(local_support.as_name_support()),
			descriptors: DescFeatureBuilder::from_desc_support(local_support.as_desc_support()),
		}
	}

	pub fn with_positions(&mut self, feature_presence: FeaturePresence) -> &mut Self {
		self.positions = feature_presence;
		self
	}

	pub fn with_lv_indices(&mut self, feature_presence: FeaturePresence) -> &mut Self {
		self.lv_indices = feature_presence;
		self
	}

	pub fn with_lvt_row_indices(&mut self, feature_presence: FeaturePresence) -> &mut Self {
		self.lvt_row_indices = feature_presence;
		self
	}

	pub fn with_start_op_indices(&mut self, feature_presence: FeaturePresence) -> &mut Self {
		self.start_op_indices = feature_presence;
		self
	}

	pub fn with_end_op_indices(&mut self, feature_presence: FeaturePresence) -> &mut Self {
		self.end_op_indices = feature_presence;
		self
	}

	pub fn with_src_names(&mut self, feature_presence: FeaturePresence) -> &mut Self {
		self.names.with_src_names(feature_presence);
		self
	}

	pub fn with_dst_names(&mut self, feature_presence: FeaturePresence) -> &mut Self {
		self.names.with_dst_names(feature_presence);
		self
	}

	pub fn with_src_descs(&mut self, feature_presence: FeaturePresence) -> &mut Self {
		self.descriptors.with_src_descs(feature_presence);
		self
	}

	pub fn with_dst_descs(&mut self, feature_presence: FeaturePresence) -> &mut Self {
		self.descriptors.with_dst_descs(feature_presence);
		self
	}

	pub fn build(&self) -> LocalSupport {
		LocalSupport::new(
			self.positions,
			self.lv_indices,
			self.lvt_row_indices,
			self.start_op_indices,
			self.end_op_indices,
			&self.names.build(),
			self.descriptors.build(),
		)
	}
}

/// Java `public static class FeatureSetBuilder.NameFeatureBuilder`.
#[derive(Clone, Debug)]
pub struct NameFeatureBuilder {
	src_names: FeaturePresence,
	dst_names: FeaturePresence,
}

impl NameFeatureBuilder {
	/// Java `NameFeatureBuilder()` (`this(false)`).
	pub(crate) fn new() -> NameFeatureBuilder {
		NameFeatureBuilder::new_full(false)
	}

	/// Java `NameFeatureBuilder(boolean initWithFullSupport)`.
	pub(crate) fn new_full(init_with_full_support: bool) -> NameFeatureBuilder {
		let p = full_or_absent(init_with_full_support);
		NameFeatureBuilder { src_names: p, dst_names: p }
	}

	/// Java `private NameFeatureBuilder(FeatureSet.NameSupport nameFeature)`.
	fn from_name_support(name_feature: &NameSupport) -> NameFeatureBuilder {
		NameFeatureBuilder { src_names: name_feature.src_names(), dst_names: name_feature.dst_names() }
	}

	pub fn with_src_names(&mut self, feature_presence: FeaturePresence) -> &mut Self {
		self.src_names = feature_presence;
		self
	}

	pub fn with_dst_names(&mut self, feature_presence: FeaturePresence) -> &mut Self {
		self.dst_names = feature_presence;
		self
	}

	pub fn build(&self) -> NameSupport {
		NameSupport::new(self.src_names, self.dst_names)
	}
}

/// Java `public static class FeatureSetBuilder.DescFeatureBuilder`.
#[derive(Clone, Debug)]
pub struct DescFeatureBuilder {
	src_descriptors: FeaturePresence,
	dst_descriptors: FeaturePresence,
}

impl DescFeatureBuilder {
	/// Java `DescFeatureBuilder()` (`this(false)`).
	pub(crate) fn new() -> DescFeatureBuilder {
		DescFeatureBuilder::new_full(false)
	}

	/// Java `DescFeatureBuilder(boolean initWithFullSupport)`.
	pub(crate) fn new_full(init_with_full_support: bool) -> DescFeatureBuilder {
		let p = full_or_absent(init_with_full_support);
		DescFeatureBuilder { src_descriptors: p, dst_descriptors: p }
	}

	/// Java `private DescFeatureBuilder(FeatureSet.DescSupport descFeature)`.
	fn from_desc_support(desc_feature: &DescSupport) -> DescFeatureBuilder {
		DescFeatureBuilder { src_descriptors: desc_feature.src_descs(), dst_descriptors: desc_feature.dst_descs() }
	}

	pub fn with_src_descs(&mut self, feature_presence: FeaturePresence) -> &mut Self {
		self.src_descriptors = feature_presence;
		self
	}

	pub fn with_dst_descs(&mut self, feature_presence: FeaturePresence) -> &mut Self {
		self.dst_descriptors = feature_presence;
		self
	}

	pub fn build(&self) -> DescSupport {
		DescSupport::new(self.src_descriptors, self.dst_descriptors)
	}
}

#[cfg(test)]
mod tests {
	use super::FeaturePresence::{Absent as A, Optional as O, Required as R};
	use super::*;

	/// Printed by jshell against mapping-io-0.8.0.jar (`testdata/FeatureSetDump.jsh`).
	const EXPECTED: &str = include_str!("testdata/feature_set_dump.txt");

	fn n(s: &NameSupport) -> String {
		format!("{}/{}", s.src_names().name(), s.dst_names().name())
	}

	fn d(s: &DescSupport) -> String {
		format!("{}/{}", s.src_descs().name(), s.dst_descs().name())
	}

	fn l(s: &LocalSupport) -> String {
		format!(
			"pos={} lv={} lvt={} start={} end={} names={} descs={}",
			s.positions().name(),
			s.lv_indices().name(),
			s.lvt_row_indices().name(),
			s.start_op_indices().name(),
			s.end_op_indices().name(),
			n(s.as_name_support()),
			d(s.as_desc_support())
		)
	}

	fn dump(f: &FeatureSet) -> String {
		format!(
			"ns={} fileMeta={} elemMeta={}\n packages={}\n classes={} repack={}\n fields={} descs={}\n methods={} descs={}\n args {}\n vars {}\n elemComments={} fileComments={}\n supports pkg={} cls={} fld={} mth={} arg={} var={}\n",
			f.has_namespaces(),
			f.file_metadata().name(),
			f.element_metadata().name(),
			n(f.packages()),
			n(f.classes().as_name_support()),
			f.classes().has_repackaging(),
			n(f.fields().as_name_support()),
			d(f.fields().as_desc_support()),
			n(f.methods().as_name_support()),
			d(f.methods().as_desc_support()),
			l(f.args()),
			l(f.vars()),
			f.element_comments().name(),
			f.has_file_comments(),
			f.supports_packages(),
			f.supports_classes(),
			f.supports_fields(),
			f.supports_methods(),
			f.supports_args(),
			f.supports_vars()
		)
	}

	/// The `MappingFormat` constructor's deprecated fields, computed from the feature set.
	fn deprecated(f: &FeatureSet) -> String {
		let has_field_descriptors = f.fields().src_descs() != A || f.fields().dst_descs() != A;
		format!(
			" deprecated {} {} {} {} {}\n",
			f.has_namespaces(),
			has_field_descriptors,
			f.element_comments() != ElementCommentSupport::None,
			f.supports_args(),
			f.supports_vars()
		)
	}

	/// The 14 `MappingFormat` feature builders, transcribed from the 0.8.0 enum initializers.
	fn mapping_format_features() -> Vec<(&'static str, FeatureSet)> {
		let tiny = FeatureSetBuilder::create()
			.with_namespaces(true)
			.with_file_metadata(MetadataSupport::Fixed)
			.with_classes(|c| {
				c.with_src_names(R).with_dst_names(O).with_repackaging(true);
			})
			.with_fields(|f| {
				f.with_src_names(R).with_dst_names(O).with_src_descs(R);
			})
			.with_methods(|m| {
				m.with_src_names(R).with_dst_names(O).with_src_descs(R);
			})
			.with_file_comments(true)
			.build();
		let tiny2 = FeatureSetBuilder::create()
			.with_namespaces(true)
			.with_file_metadata(MetadataSupport::Arbitrary)
			.with_classes(|c| {
				c.with_src_names(R).with_dst_names(O).with_repackaging(true);
			})
			.with_fields(|f| {
				f.with_src_names(R).with_dst_names(O).with_src_descs(R);
			})
			.with_methods(|m| {
				m.with_src_names(R).with_dst_names(O).with_src_descs(R);
			})
			.with_args(|a| {
				a.with_lv_indices(R).with_src_names(O).with_dst_names(O);
			})
			.with_vars(|v| {
				v.with_lv_indices(R).with_lvt_row_indices(O).with_start_op_indices(R).with_src_names(O).with_dst_names(O);
			})
			.with_element_comments(ElementCommentSupport::Shared)
			.with_file_comments(true)
			.build();
		let enigma = FeatureSetBuilder::create()
			.with_element_metadata(MetadataSupport::Fixed)
			.with_classes(|c| {
				c.with_src_names(R).with_dst_names(O).with_repackaging(true);
			})
			.with_fields(|f| {
				f.with_src_names(R).with_dst_names(O).with_src_descs(R);
			})
			.with_methods(|m| {
				m.with_src_names(R).with_dst_names(O).with_src_descs(R);
			})
			.with_args(|a| {
				a.with_lv_indices(R).with_dst_names(O);
			})
			.with_element_comments(ElementCommentSupport::Shared)
			.with_file_comments(true)
			.build();
		let enigma_dir = FeatureSetBuilder::create_from(&enigma).build();
		let proguard = FeatureSetBuilder::create()
			.with_element_metadata(MetadataSupport::Fixed)
			.with_classes(|c| {
				c.with_src_names(R).with_dst_names(R).with_repackaging(true);
			})
			.with_fields(|f| {
				f.with_src_names(R).with_dst_names(R).with_src_descs(R);
			})
			.with_methods(|m| {
				m.with_src_names(R).with_dst_names(R).with_src_descs(R);
			})
			.with_file_comments(true)
			.build();
		let srg = FeatureSetBuilder::create()
			.with_packages(|p| {
				p.with_src_names(R).with_dst_names(R);
			})
			.with_classes(|c| {
				c.with_src_names(R).with_dst_names(R).with_repackaging(true);
			})
			.with_fields(|f| {
				f.with_src_names(R).with_dst_names(R);
			})
			.with_methods(|m| {
				m.with_src_names(R).with_dst_names(R).with_src_descs(R).with_dst_descs(R);
			})
			.with_file_comments(true)
			.build();
		let xsrg = FeatureSetBuilder::create_from(&srg)
			.with_fields(|f| {
				f.with_src_descs(R).with_dst_descs(R);
			})
			.build();
		let jam = FeatureSetBuilder::create_from(&srg)
			.with_packages(|p| {
				p.with_src_names(A).with_dst_names(A);
			})
			.with_fields(|f| {
				f.with_src_descs(R);
			})
			.with_methods(|m| {
				m.with_dst_descs(A);
			})
			.with_args(|a| {
				a.with_positions(R).with_src_descs(O).with_dst_names(R);
			})
			.build();
		let csrg = FeatureSetBuilder::create_from(&srg)
			.with_methods(|m| {
				m.with_dst_descs(A);
			})
			.build();
		let tsrg = FeatureSetBuilder::create_from(&csrg).build();
		let tsrg2 = FeatureSetBuilder::create_from(&tsrg)
			.with_namespaces(true)
			.with_element_metadata(MetadataSupport::Fixed)
			.with_fields(|f| {
				f.with_src_descs(O);
			})
			.with_args(|a| {
				a.with_lv_indices(R).with_src_names(R).with_dst_names(R);
			})
			.build();
		let intellij = FeatureSetBuilder::create()
			.with_file_metadata(MetadataSupport::Fixed)
			.with_packages(|p| {
				p.with_src_names(R).with_dst_names(R);
			})
			.with_classes(|c| {
				c.with_src_names(R).with_dst_names(R).with_repackaging(true);
			})
			.with_file_comments(true)
			.build();
		let recaf = FeatureSetBuilder::create()
			.with_classes(|c| {
				c.with_src_names(R).with_dst_names(R).with_repackaging(true);
			})
			.with_fields(|f| {
				f.with_src_names(R).with_src_descs(O).with_dst_names(R);
			})
			.with_methods(|m| {
				m.with_src_names(R).with_dst_names(R).with_src_descs(R);
			})
			.with_file_comments(true)
			.build();
		let jobf = FeatureSetBuilder::create()
			.with_packages(|p| {
				p.with_src_names(R).with_dst_names(R);
			})
			.with_classes(|c| {
				c.with_src_names(R).with_dst_names(R);
			})
			.with_fields(|f| {
				f.with_src_names(R).with_dst_names(R).with_src_descs(R);
			})
			.with_methods(|m| {
				m.with_src_names(R).with_dst_names(R).with_src_descs(R);
			})
			.with_file_comments(true)
			.build();
		vec![
			("TINY_FILE", tiny),
			("TINY_2_FILE", tiny2),
			("ENIGMA_FILE", enigma),
			("ENIGMA_DIR", enigma_dir),
			("PROGUARD_FILE", proguard),
			("SRG_FILE", srg),
			("XSRG_FILE", xsrg),
			("JAM_FILE", jam),
			("CSRG_FILE", csrg),
			("TSRG_FILE", tsrg),
			("TSRG_2_FILE", tsrg2),
			("INTELLIJ_MIGRATION_MAP_FILE", intellij),
			("RECAF_SIMPLE_FILE", recaf),
			("JOBF_FILE", jobf),
		]
	}

	#[test]
	fn matches_real_library_dump() {
		let mut out = String::new();
		for (name, f) in mapping_format_features() {
			out.push_str(name);
			out.push_str("\n ");
			out.push_str(&dump(&f));
			out.push_str(&deprecated(&f));
		}
		out.push_str("CREATE\n ");
		out.push_str(&dump(&FeatureSetBuilder::create().build()));
		out.push_str("FULL\n ");
		out.push_str(&dump(&FeatureSetBuilder::new(true).build()));
		let tiny2 = &mapping_format_features()[1].1;
		out.push_str("FROM_TINY2\n ");
		out.push_str(&dump(&FeatureSetBuilder::create_from(tiny2).build()));
		for &e in FeaturePresence::VALUES {
			out.push_str(&format!("{} {}\n", e.ordinal(), e.name()));
		}
		for &e in MetadataSupport::VALUES {
			out.push_str(&format!("{} {}\n", e.ordinal(), e.name()));
		}
		for &e in ElementCommentSupport::VALUES {
			out.push_str(&format!("{} {}\n", e.ordinal(), e.name()));
		}
		assert_eq!(out, EXPECTED);
	}

	#[test]
	fn builder_is_reusable_and_build_snapshots() {
		// `build()` copies the builder state: later `with*` calls don't affect built sets.
		let mut b = FeatureSetBuilder::create();
		let first = b.build();
		b.with_classes(|c| {
			c.with_src_names(R);
		});
		let second = b.build();
		assert_eq!(first.classes().src_names(), A);
		assert_eq!(second.classes().src_names(), R);
		assert!(!first.supports_classes());
		assert!(second.supports_classes());
	}
}
