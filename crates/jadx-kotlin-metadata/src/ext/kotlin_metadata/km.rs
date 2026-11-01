// Hand-written shared code for jadx-kotlin-metadata: KmClass, KmFunction, KmProperty, KmValueParameter
//
// The Km nodes jadx-kotlin-metadata reads, and the readers that build them
// (kotlin.metadata.internal `Readers.kt` + `JvmMetadataExtensions.read*Extensions`, Kotlin
// v2.3.10). The readers walk the whole proto exactly like Kotlin's (same lookups, same order, same
// exceptions) so malformed metadata fails the same way; only the parts the plugin uses are kept.
// Also `TypeTable`, `protoTypeTableUtil.kt` and `VersionRequirementTable`.

use std::collections::HashMap;

use jadx_java::java::exceptions::{JavaThrowable, ILLEGAL_STATE_EXCEPTION, INDEX_OUT_OF_BOUNDS_EXCEPTION};
use jadx_java::java::{JResult, JStr};

use super::flags;
use super::jvm::{self, JvmFieldSignature, JvmMethodSignature};
use super::jvm_name_resolver::JvmNameResolver;
use super::kotlin_class_metadata::inconsistent;
use super::proto::{self, annotation, class, constructor, contract, enum_entry, function, package, property, type_, type_alias, type_parameter, type_table, value_parameter, version_requirement};
use super::protobuf::Msg;

/// `kotlin.metadata.KmClass` (only what the plugin reads; lists in proto order).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KmClass {
	pub flags: i32,
	pub name: JStr,
	pub companion_object: Option<JStr>,
	pub functions: Vec<KmFunction>,
	pub properties: Vec<KmProperty>,
}

impl KmClass {
	/// `KmClass.isData`.
	pub fn is_data(&self) -> bool {
		flags::IS_DATA.get(self.flags)
	}

	pub fn get_name(&self) -> &JStr {
		&self.name
	}

	pub fn get_companion_object(&self) -> Option<&JStr> {
		self.companion_object.as_ref()
	}

	pub fn get_functions(&self) -> &[KmFunction] {
		&self.functions
	}

	pub fn get_properties(&self) -> &[KmProperty] {
		&self.properties
	}
}

/// `kotlin.metadata.KmFunction` + its JVM `signature`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KmFunction {
	pub flags: i32,
	pub name: JStr,
	pub value_parameters: Vec<KmValueParameter>,
	pub signature: Option<JvmMethodSignature>,
}

impl KmFunction {
	pub fn get_name(&self) -> &JStr {
		&self.name
	}

	pub fn get_value_parameters(&self) -> &[KmValueParameter] {
		&self.value_parameters
	}

	/// kotlin.metadata.jvm `KmFunction.signature`.
	pub fn get_signature(&self) -> Option<&JvmMethodSignature> {
		self.signature.as_ref()
	}
}

/// `kotlin.metadata.KmProperty` + its JVM `fieldSignature`. `flags` is the proto flags with
/// `HAS_GETTER` set (the `KmProperty` constructor sets it when it creates `getter`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KmProperty {
	pub flags: i32,
	pub name: JStr,
	pub field_signature: Option<JvmFieldSignature>,
}

impl KmProperty {
	pub fn get_name(&self) -> &JStr {
		&self.name
	}

	/// kotlin.metadata.jvm `KmProperty.fieldSignature`.
	pub fn get_field_signature(&self) -> Option<&JvmFieldSignature> {
		self.field_signature.as_ref()
	}
}

/// `kotlin.metadata.KmValueParameter`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KmValueParameter {
	pub flags: i32,
	pub name: JStr,
}

impl KmValueParameter {
	pub fn get_name(&self) -> &JStr {
		&self.name
	}
}

// ---------------------------------------------------------------------------------------------
// TypeTable / protoTypeTableUtil.kt

/// `org.jetbrains.kotlin.metadata.deserialization.TypeTable`. (`first_nullable` only changes the
/// `nullable` bit of the listed types, which nothing here reads.)
pub struct TypeTable {
	types: Vec<Msg>,
	/// The list is the proto's `Collections.emptyList()` (its `get` message is `Index: i`).
	is_empty_list: bool,
}

impl TypeTable {
	pub fn new(type_table: &Msg) -> TypeTable {
		let types: Vec<Msg> = type_table.msg_list(type_table::TYPE).into_iter().cloned().collect();
		let is_empty_list = types.is_empty() && !type_table.has(type_table::FIRST_NULLABLE);
		TypeTable { types, is_empty_list }
	}

	/// `get(index)` (`types[index]`).
	pub fn get(&self, index: i32) -> JResult<Msg> {
		if let Some(t) = usize::try_from(index).ok().and_then(|i| self.types.get(i)) {
			return Ok(t.clone());
		}
		let msg = if self.is_empty_list {
			format!("Index: {}", index)
		} else {
			format!("Index {} out of bounds for length {}", index, self.types.len())
		};
		Err(JavaThrowable::new(&INDEX_OUT_OF_BOUNDS_EXCEPTION, msg))
	}
}

fn error(msg: &str) -> JavaThrowable {
	JavaThrowable::new(&ILLEGAL_STATE_EXCEPTION, msg)
}

/// `when { hasX() -> x; hasXId() -> typeTable[xId]; else -> null }`.
fn opt_type(proto: &Msg, field: u32, id_field: u32, types: &TypeTable) -> JResult<Option<Msg>> {
	if let Some(t) = proto.msg(field) {
		return Ok(Some(t));
	}
	match proto.int32(id_field) {
		Some(id) => Ok(Some(types.get(id)?)),
		None => Ok(None),
	}
}

/// `xList.takeIf(Collection::isNotEmpty) ?: xIdList.map { typeTable[it] }`.
fn type_list(proto: &Msg, field: u32, id_field: u32, types: &TypeTable) -> JResult<Vec<Msg>> {
	let list: Vec<Msg> = proto.msg_list(field).into_iter().cloned().collect();
	if !list.is_empty() {
		return Ok(list);
	}
	proto.int32_list(id_field).into_iter().map(|id| types.get(id)).collect()
}

/// `ProtoBuf.Function.returnType(typeTable)`.
pub fn function_return_type(proto: &Msg, types: &TypeTable) -> JResult<Msg> {
	opt_type(proto, function::RETURN_TYPE, function::RETURN_TYPE_ID, types)?
		.ok_or_else(|| error("No returnType in ProtoBuf.Function"))
}

/// `ProtoBuf.Function.receiverType(typeTable)`.
pub fn function_receiver_type(proto: &Msg, types: &TypeTable) -> JResult<Option<Msg>> {
	opt_type(proto, function::RECEIVER_TYPE, function::RECEIVER_TYPE_ID, types)
}

/// `ProtoBuf.Property.returnType(typeTable)`.
pub fn property_return_type(proto: &Msg, types: &TypeTable) -> JResult<Msg> {
	opt_type(proto, property::RETURN_TYPE, property::RETURN_TYPE_ID, types)?
		.ok_or_else(|| error("No returnType in ProtoBuf.Property"))
}

/// `ProtoBuf.Property.receiverType(typeTable)`.
pub fn property_receiver_type(proto: &Msg, types: &TypeTable) -> JResult<Option<Msg>> {
	opt_type(proto, property::RECEIVER_TYPE, property::RECEIVER_TYPE_ID, types)
}

/// `ProtoBuf.ValueParameter.type(typeTable)`.
pub fn value_parameter_type(proto: &Msg, types: &TypeTable) -> JResult<Msg> {
	opt_type(proto, value_parameter::TYPE, value_parameter::TYPE_ID, types)?
		.ok_or_else(|| error("No type in ProtoBuf.ValueParameter"))
}

// ---------------------------------------------------------------------------------------------
// ReadContext

/// kotlin.metadata.internal `ReadContext`; `type_parameter_scopes` stands for the
/// `withTypeParameters` parent chain (innermost last).
pub struct ReadContext<'a> {
	pub strings: &'a JvmNameResolver,
	pub types: TypeTable,
	version_requirements: Vec<Msg>,
	ignore_unknown_version_requirements: bool,
	type_parameter_scopes: Vec<HashMap<i32, i32>>,
}

impl<'a> ReadContext<'a> {
	fn new(
		strings: &'a JvmNameResolver,
		types: TypeTable,
		version_requirements: Vec<Msg>,
		ignore_unknown_version_requirements: bool,
	) -> ReadContext<'a> {
		ReadContext { strings, types, version_requirements, ignore_unknown_version_requirements, type_parameter_scopes: Vec::new() }
	}

	/// `c[index]`.
	fn get(&self, index: i32) -> JResult<JStr> {
		self.strings.get_string(index)
	}

	/// `c.className(index)`.
	fn class_name(&self, index: i32) -> JResult<JStr> {
		self.strings.get_class_name(index)
	}

	fn get_type_parameter_id(&self, name: i32) -> Option<i32> {
		self.type_parameter_scopes.iter().rev().find_map(|m| m.get(&name).copied())
	}

	/// `withTypeParameters(typeParameters)` (paired with `pop_type_parameters`).
	fn push_type_parameters(&mut self, type_parameters: &[&Msg]) {
		let mut map = HashMap::new();
		for tp in type_parameters {
			map.insert(tp.int32_or(type_parameter::NAME, 0), tp.int32_or(type_parameter::ID, 0));
		}
		self.type_parameter_scopes.push(map);
	}

	fn pop_type_parameters(&mut self) {
		self.type_parameter_scopes.pop();
	}
}

/// `VersionRequirementTable.create(table)` contents.
fn version_requirement_table(table: Option<Msg>) -> Vec<Msg> {
	table
		.map(|t| t.msg_list(version_requirement::version_requirement_table::REQUIREMENT).into_iter().cloned().collect())
		.unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------
// Readers.kt

/// `ProtoBuf.Class.toKmClass(strings, ignoreUnknownVersionRequirements)`.
pub fn to_km_class(proto: &Msg, strings: &JvmNameResolver, ignore_unknown_version_requirements: bool) -> JResult<KmClass> {
	let mut c = ReadContext::new(
		strings,
		TypeTable::new(&proto.msg_or_default(class::TYPE_TABLE, &proto::TYPE_TABLE)),
		version_requirement_table(proto.msg(class::VERSION_REQUIREMENT_TABLE)),
		ignore_unknown_version_requirements,
	);
	let type_parameters = proto.msg_list(class::TYPE_PARAMETER);
	c.push_type_parameters(&type_parameters);

	let flags = proto.int32_or(class::FLAGS, class::FLAGS_DEFAULT);
	let name = c.class_name(proto.int32_or(class::FQ_NAME, 0))?;

	for tp in &type_parameters {
		to_km_type_parameter(tp, &mut c)?;
	}
	for t in type_list(proto, class::SUPERTYPE, class::SUPERTYPE_ID, &c.types)? {
		to_km_type(&t, &mut c)?;
	}
	for ctor in proto.msg_list(class::CONSTRUCTOR) {
		to_km_constructor(ctor, &mut c)?;
	}
	let (functions, properties) = visit_declarations(
		&proto.msg_list(class::FUNCTION),
		&proto.msg_list(class::PROPERTY),
		&proto.msg_list(class::TYPE_ALIAS),
		&mut c,
	)?;
	let mut companion_object = None;
	if let Some(n) = proto.int32(class::COMPANION_OBJECT_NAME) {
		companion_object = Some(c.get(n)?);
	}
	for n in proto.int32_list(class::NESTED_CLASS_NAME) {
		c.get(n)?;
	}
	for entry in proto.msg_list(class::ENUM_ENTRY) {
		let Some(n) = entry.int32(enum_entry::NAME) else {
			return Err(inconsistent("No name for EnumEntry"));
		};
		c.get(n)?;
		// toKmEnumEntry
		c.get(n)?;
		for a in entry.msg_list(enum_entry::ANNOTATION) {
			read_annotation(a, c.strings)?;
		}
	}
	for n in proto.int32_list(class::SEALED_SUBCLASS_FQ_NAME) {
		c.class_name(n)?;
	}
	if let Some(n) = proto.int32(class::INLINE_CLASS_UNDERLYING_PROPERTY_NAME) {
		c.get(n)?;
	}
	if let Some(t) = load_inline_class_underlying_type(proto, &c)? {
		to_km_type(&t, &mut c)?;
	}
	for t in type_list(proto, class::CONTEXT_RECEIVER_TYPE, class::CONTEXT_RECEIVER_TYPE_ID, &c.types)? {
		to_km_type(&t, &mut c)?;
	}
	for id in proto.int32_list(class::VERSION_REQUIREMENT) {
		read_version_requirement(id, &c)?;
	}

	// JvmMetadataExtensions.readClassExtensions
	for a in proto.msg_list(class::ANNOTATION) {
		read_annotation(a, c.strings)?;
	}
	if let Some(n) = proto.int32(class::EXT_ANONYMOUS_OBJECT_ORIGIN_NAME) {
		c.get(n)?;
	}
	for p in proto.msg_list(class::EXT_CLASS_LOCAL_VARIABLE) {
		to_km_property(p, &mut c)?;
	}
	if let Some(n) = proto.int32(class::EXT_CLASS_MODULE_NAME) {
		c.get(n)?;
	}

	Ok(KmClass { flags, name, companion_object, functions, properties })
}

/// `ProtoBuf.Class.loadInlineClassUnderlyingType(c)`.
fn load_inline_class_underlying_type(proto: &Msg, c: &ReadContext<'_>) -> JResult<Option<Msg>> {
	let ty = opt_type(proto, class::INLINE_CLASS_UNDERLYING_TYPE, class::INLINE_CLASS_UNDERLYING_TYPE_ID, &c.types)?;
	if ty.is_some() {
		return Ok(ty);
	}
	let Some(underlying_name) = proto.int32(class::INLINE_CLASS_UNDERLYING_PROPERTY_NAME) else {
		return Ok(None);
	};
	// Kotlin compiler doesn't write underlying type to metadata in case it can be loaded from the
	// underlying property. `singleOrNull { .. }`: a second match ends the search with null.
	let mut single: Option<&Msg> = None;
	for p in proto.msg_list(class::PROPERTY) {
		let matches = property_receiver_type(p, &c.types)?.is_none()
			&& c.get(p.int32_or(property::NAME, 0))? == c.get(underlying_name)?;
		if matches {
			if single.is_some() {
				return Ok(None);
			}
			single = Some(p);
		}
	}
	match single {
		Some(p) => Ok(Some(property_return_type(p, &c.types)?)),
		None => Ok(None),
	}
}

/// `ProtoBuf.Package.toKmPackage(strings, ignoreUnknownVersionRequirements)`; the package itself
/// is not kept.
pub fn to_km_package(proto: &Msg, strings: &JvmNameResolver, ignore_unknown_version_requirements: bool) -> JResult<()> {
	let mut c = ReadContext::new(
		strings,
		TypeTable::new(&proto.msg_or_default(package::TYPE_TABLE, &proto::TYPE_TABLE)),
		version_requirement_table(proto.msg(package::VERSION_REQUIREMENT_TABLE)),
		ignore_unknown_version_requirements,
	);
	visit_declarations(
		&proto.msg_list(package::FUNCTION),
		&proto.msg_list(package::PROPERTY),
		&proto.msg_list(package::TYPE_ALIAS),
		&mut c,
	)?;
	// JvmMetadataExtensions.readPackageExtensions
	for p in proto.msg_list(package::EXT_PACKAGE_LOCAL_VARIABLE) {
		to_km_property(p, &mut c)?;
	}
	if let Some(n) = proto.int32(package::EXT_PACKAGE_MODULE_NAME) {
		c.get(n)?;
	}
	Ok(())
}

/// `ProtoBuf.Function.toKmLambda(strings, ignoreUnknownVersionRequirements)`; the lambda itself is
/// not kept.
pub fn to_km_lambda(proto: &Msg, strings: &JvmNameResolver, ignore_unknown_version_requirements: bool) -> JResult<()> {
	let mut c = ReadContext::new(
		strings,
		TypeTable::new(&proto.msg_or_default(function::TYPE_TABLE, &proto::TYPE_TABLE)),
		Vec::new(),
		ignore_unknown_version_requirements,
	);
	to_km_function(proto, &mut c)?;
	Ok(())
}

fn visit_declarations(
	functions: &[&Msg],
	properties: &[&Msg],
	type_aliases: &[&Msg],
	c: &mut ReadContext<'_>,
) -> JResult<(Vec<KmFunction>, Vec<KmProperty>)> {
	let mut fs = Vec::with_capacity(functions.len());
	for f in functions {
		fs.push(to_km_function(f, c)?);
	}
	let mut ps = Vec::with_capacity(properties.len());
	for p in properties {
		ps.push(to_km_property(p, c)?);
	}
	for ta in type_aliases {
		to_km_type_alias(ta, c)?;
	}
	Ok((fs, ps))
}

fn to_km_constructor(proto: &Msg, c: &mut ReadContext<'_>) -> JResult<()> {
	for vp in proto.msg_list(constructor::VALUE_PARAMETER) {
		to_km_value_parameter(vp, c)?;
	}
	for id in proto.int32_list(constructor::VERSION_REQUIREMENT) {
		read_version_requirement(id, c)?;
	}
	// JvmMetadataExtensions.readConstructorExtensions
	for a in proto.msg_list(constructor::ANNOTATION) {
		read_annotation(a, c.strings)?;
	}
	jvm::get_jvm_constructor_signature(proto, c.strings, &c.types)?;
	Ok(())
}

fn to_km_function(proto: &Msg, c: &mut ReadContext<'_>) -> JResult<KmFunction> {
	let flags = proto.int32_or(function::FLAGS, function::FLAGS_DEFAULT);
	let name = c.get(proto.int32_or(function::NAME, 0))?;
	let type_parameters = proto.msg_list(function::TYPE_PARAMETER);
	c.push_type_parameters(&type_parameters);

	for tp in &type_parameters {
		to_km_type_parameter(tp, c)?;
	}
	if let Some(t) = function_receiver_type(proto, &c.types)? {
		to_km_type(&t, c)?;
	}
	let context_parameters = proto.msg_list(function::CONTEXT_PARAMETER);
	for vp in &context_parameters {
		to_km_value_parameter(vp, c)?;
	}
	let context_receiver_types = proto.msg_list(function::CONTEXT_RECEIVER_TYPE);
	if context_parameters.is_empty() && !context_receiver_types.is_empty() {
		// contextReceiverTypes(c.types) is the non-empty context_receiver_type list
		for t in &context_receiver_types {
			to_km_type(t, c)?;
		}
	}
	let mut value_parameters = Vec::new();
	for vp in proto.msg_list(function::VALUE_PARAMETER) {
		value_parameters.push(to_km_value_parameter(vp, c)?);
	}
	let return_type = function_return_type(proto, &c.types)?;
	to_km_type(&return_type, c)?;
	if let Some(contract) = proto.msg(function::CONTRACT) {
		to_km_contract(&contract, c)?;
	}
	for id in proto.int32_list(function::VERSION_REQUIREMENT) {
		read_version_requirement(id, c)?;
	}

	// JvmMetadataExtensions.readFunctionExtensions
	for a in proto.msg_list(function::ANNOTATION) {
		read_annotation(a, c.strings)?;
	}
	for a in proto.msg_list(function::EXTENSION_RECEIVER_ANNOTATION) {
		read_annotation(a, c.strings)?;
	}
	let signature = jvm::get_jvm_method_signature(proto, c.strings, &c.types)?;
	if let Some(n) = proto.int32(function::EXT_LAMBDA_CLASS_ORIGIN_NAME) {
		c.get(n)?;
	}

	c.pop_type_parameters();
	Ok(KmFunction { flags, name, value_parameters, signature })
}

/// `ProtoBuf.Property.toKmProperty(outer)`.
fn to_km_property(proto: &Msg, c: &mut ReadContext<'_>) -> JResult<KmProperty> {
	let proto_flags = proto.int32_or(property::FLAGS, property::FLAGS_DEFAULT);
	let name = c.get(proto.int32_or(property::NAME, 0))?;
	// `KmProperty(..)`: `getter = KmPropertyAccessorAttributes(..).also { _hasGetter = true }`
	let flags = proto_flags | flags::HAS_GETTER.mask();
	let has_setter = flags::HAS_SETTER.get(proto_flags);
	let type_parameters = proto.msg_list(property::TYPE_PARAMETER);
	c.push_type_parameters(&type_parameters);

	for tp in &type_parameters {
		to_km_type_parameter(tp, c)?;
	}
	if let Some(t) = property_receiver_type(proto, &c.types)? {
		to_km_type(&t, c)?;
	}
	let context_parameters = proto.msg_list(property::CONTEXT_PARAMETER);
	for vp in &context_parameters {
		to_km_value_parameter(vp, c)?;
	}
	let context_receiver_types = proto.msg_list(property::CONTEXT_RECEIVER_TYPE);
	if context_parameters.is_empty() && !context_receiver_types.is_empty() {
		for t in &context_receiver_types {
			to_km_type(t, c)?;
		}
	}
	if let Some(vp) = proto.msg(property::SETTER_VALUE_PARAMETER) {
		to_km_value_parameter(&vp, c)?;
	}
	let return_type = property_return_type(proto, &c.types)?;
	to_km_type(&return_type, c)?;
	for id in proto.int32_list(property::VERSION_REQUIREMENT) {
		read_version_requirement(id, c)?;
	}

	// JvmMetadataExtensions.readPropertyExtensions
	for a in proto.msg_list(property::ANNOTATION) {
		read_annotation(a, c.strings)?;
	}
	for a in proto.msg_list(property::GETTER_ANNOTATION) {
		read_annotation(a, c.strings)?;
	}
	if has_setter {
		for a in proto.msg_list(property::SETTER_ANNOTATION) {
			read_annotation(a, c.strings)?;
		}
	}
	for a in proto.msg_list(property::EXTENSION_RECEIVER_ANNOTATION) {
		read_annotation(a, c.strings)?;
	}
	for a in proto.msg_list(property::BACKING_FIELD_ANNOTATION) {
		read_annotation(a, c.strings)?;
	}
	for a in proto.msg_list(property::DELEGATE_FIELD_ANNOTATION) {
		read_annotation(a, c.strings)?;
	}
	let field_signature = jvm::get_jvm_field_signature(proto, c.strings, &c.types)?;
	if let Some(ps) = proto.msg(property::EXT_PROPERTY_SIGNATURE) {
		use proto::jvm_property_signature as jps;
		// getter, setter, synthetic method, delegate method: JvmMethodSignature(c[name], c[desc])
		for field in [jps::GETTER, jps::SETTER, jps::SYNTHETIC_METHOD, jps::DELEGATE_METHOD] {
			if let Some(sig) = ps.msg(field) {
				c.get(sig.int32_or(proto::jvm_member_signature::NAME, 0))?;
				c.get(sig.int32_or(proto::jvm_member_signature::DESC, 0))?;
			}
		}
	}

	c.pop_type_parameters();
	Ok(KmProperty { flags, name, field_signature })
}

fn to_km_type_alias(proto: &Msg, c: &mut ReadContext<'_>) -> JResult<()> {
	c.get(proto.int32_or(type_alias::NAME, 0))?;
	let type_parameters = proto.msg_list(type_alias::TYPE_PARAMETER);
	c.push_type_parameters(&type_parameters);
	for tp in &type_parameters {
		to_km_type_parameter(tp, c)?;
	}
	let underlying = opt_type(proto, type_alias::UNDERLYING_TYPE, type_alias::UNDERLYING_TYPE_ID, &c.types)?
		.ok_or_else(|| error("No underlyingType in ProtoBuf.TypeAlias"))?;
	to_km_type(&underlying, c)?;
	let expanded = opt_type(proto, type_alias::EXPANDED_TYPE, type_alias::EXPANDED_TYPE_ID, &c.types)?
		.ok_or_else(|| error("No expandedType in ProtoBuf.TypeAlias"))?;
	to_km_type(&expanded, c)?;
	for a in proto.msg_list(type_alias::ANNOTATION) {
		read_annotation(a, c.strings)?;
	}
	for id in proto.int32_list(type_alias::VERSION_REQUIREMENT) {
		read_version_requirement(id, c)?;
	}
	c.pop_type_parameters();
	Ok(())
}

fn to_km_value_parameter(proto: &Msg, c: &mut ReadContext<'_>) -> JResult<KmValueParameter> {
	let flags = proto.int32_or(value_parameter::FLAGS, value_parameter::FLAGS_DEFAULT);
	let name = c.get(proto.int32_or(value_parameter::NAME, 0))?;
	let ty = value_parameter_type(proto, &c.types)?;
	to_km_type(&ty, c)?;
	if let Some(t) = opt_type(proto, value_parameter::VARARG_ELEMENT_TYPE, value_parameter::VARARG_ELEMENT_TYPE_ID, &c.types)? {
		to_km_type(&t, c)?;
	}
	if let Some(v) = proto.msg(value_parameter::ANNOTATION_PARAMETER_DEFAULT_VALUE) {
		read_annotation_argument(&v, c.strings)?;
	}
	// JvmMetadataExtensions.readValueParameterExtensions
	for a in proto.msg_list(value_parameter::ANNOTATION) {
		read_annotation(a, c.strings)?;
	}
	Ok(KmValueParameter { flags, name })
}

fn to_km_type_parameter(proto: &Msg, c: &mut ReadContext<'_>) -> JResult<()> {
	c.get(proto.int32_or(type_parameter::NAME, 0))?;
	for t in type_list(proto, type_parameter::UPPER_BOUND, type_parameter::UPPER_BOUND_ID, &c.types)? {
		to_km_type(&t, c)?;
	}
	// JvmMetadataExtensions.readTypeParameterExtensions
	for a in proto.msg_list(type_parameter::ANNOTATION) {
		read_annotation(a, c.strings)?;
	}
	Ok(())
}

fn to_km_type(proto: &Msg, c: &mut ReadContext<'_>) -> JResult<()> {
	if let Some(n) = proto.int32(type_::CLASS_NAME) {
		c.class_name(n)?;
	} else if let Some(n) = proto.int32(type_::TYPE_ALIAS_NAME) {
		c.class_name(n)?;
	} else if proto.has(type_::TYPE_PARAMETER) {
		// KmClassifier.TypeParameter(typeParameter)
	} else if let Some(n) = proto.int32(type_::TYPE_PARAMETER_NAME) {
		if c.get_type_parameter_id(n).is_none() {
			let name = c.get(n)?;
			return Err(inconsistent(&format!("No type parameter id for {}", name)));
		}
	} else {
		return Err(inconsistent("No classifier (class, type alias or type parameter) recorded for Type"));
	}

	for argument in proto.msg_list(type_::ARGUMENT) {
		let projection = argument.int32_or(type_::argument::PROJECTION, type_::argument::PROJECTION_DEFAULT);
		if projection != type_::argument::PROJECTION_STAR {
			let Some(t) = opt_type(argument, type_::argument::TYPE, type_::argument::TYPE_ID, &c.types)? else {
				return Err(inconsistent("No type argument for non-STAR projection in Type"));
			};
			to_km_type(&t, c)?;
		}
	}

	if let Some(t) = opt_type(proto, type_::ABBREVIATED_TYPE, type_::ABBREVIATED_TYPE_ID, &c.types)? {
		to_km_type(&t, c)?;
	}
	if let Some(t) = opt_type(proto, type_::OUTER_TYPE, type_::OUTER_TYPE_ID, &c.types)? {
		to_km_type(&t, c)?;
	}
	if let Some(t) = opt_type(proto, type_::FLEXIBLE_UPPER_BOUND, type_::FLEXIBLE_UPPER_BOUND_ID, &c.types)? {
		to_km_type(&t, c)?;
		if let Some(n) = proto.int32(type_::FLEXIBLE_TYPE_CAPABILITIES_ID) {
			c.get(n)?;
		}
	}

	// JvmMetadataExtensions.readTypeExtensions
	for a in proto.msg_list(type_::ANNOTATION) {
		read_annotation(a, c.strings)?;
	}
	Ok(())
}

/// `readVersionRequirement(id, c)` (only the failures matter here).
fn read_version_requirement(id: i32, c: &ReadContext<'_>) -> JResult<()> {
	// VersionRequirement.create: `table[id]` is `getOrNull`
	let info = usize::try_from(id).ok().and_then(|i| c.version_requirements.get(i));
	match info {
		Some(info) => {
			if let Some(m) = info.int32(version_requirement::MESSAGE) {
				c.get(m)?;
			}
		}
		None => {
			if !c.ignore_unknown_version_requirements {
				return Err(inconsistent("No VersionRequirement with the given id in the table"));
			}
		}
	}
	Ok(())
}

fn to_km_contract(proto: &Msg, c: &mut ReadContext<'_>) -> JResult<()> {
	use contract::effect;
	for e in proto.msg_list(contract::EFFECT) {
		if !e.has(effect::EFFECT_TYPE) {
			continue;
		}
		// toKmEffect
		for x in e.msg_list(effect::EFFECT_CONSTRUCTOR_ARGUMENT) {
			to_km_effect_expression(x, c)?;
		}
		if let Some(x) = e.msg(effect::CONCLUSION_OF_CONDITIONAL_EFFECT) {
			to_km_effect_expression(&x, c)?;
		}
	}
	Ok(())
}

fn to_km_effect_expression(proto: &Msg, c: &mut ReadContext<'_>) -> JResult<()> {
	use contract::expression as ex;
	if let Some(t) = opt_type(proto, ex::IS_INSTANCE_TYPE, ex::IS_INSTANCE_TYPE_ID, &c.types)? {
		to_km_type(&t, c)?;
	}
	for x in proto.msg_list(ex::AND_ARGUMENT) {
		to_km_effect_expression(x, c)?;
	}
	for x in proto.msg_list(ex::OR_ARGUMENT) {
		to_km_effect_expression(x, c)?;
	}
	Ok(())
}

/// kotlin.metadata.internal `ProtoBuf.Annotation.readAnnotation(strings)`.
fn read_annotation(proto: &Msg, strings: &JvmNameResolver) -> JResult<()> {
	strings.get_class_name(proto.int32_or(annotation::ID, 0))?;
	for argument in proto.msg_list(annotation::ARGUMENT) {
		let value = argument.msg_or_default(annotation::argument::VALUE, &proto::ANNOTATION_ARGUMENT_VALUE);
		if read_annotation_argument(&value, strings)? {
			strings.get_string(argument.int32_or(annotation::argument::NAME_ID, 0))?;
		}
	}
	Ok(())
}

/// `ProtoBuf.Annotation.Argument.Value.readAnnotationArgument(strings)`; `true` when it yields a
/// value (it always does: `type` is never null in Java).
fn read_annotation_argument(proto: &Msg, strings: &JvmNameResolver) -> JResult<bool> {
	use annotation::argument::value as v;
	let ty = proto.int32_or(v::TYPE, v::TYPE_BYTE);
	if flags::IS_UNSIGNED.get(proto.int32_or(v::FLAGS, 0)) {
		return match ty {
			v::TYPE_BYTE | v::TYPE_SHORT | v::TYPE_INT | v::TYPE_LONG => Ok(true),
			_ => Err(error(&format!("Cannot read value of unsigned type: {}", v::TYPE_NAMES[ty as usize]))),
		};
	}
	match ty {
		v::TYPE_STRING => {
			strings.get_string(proto.int32_or(v::STRING_VALUE, 0))?;
		}
		v::TYPE_CLASS => {
			strings.get_class_name(proto.int32_or(v::CLASS_ID, 0))?;
		}
		v::TYPE_ENUM => {
			strings.get_class_name(proto.int32_or(v::CLASS_ID, 0))?;
			strings.get_string(proto.int32_or(v::ENUM_VALUE_ID, 0))?;
		}
		v::TYPE_ANNOTATION => {
			read_annotation(&proto.msg_or_default(v::ANNOTATION, &proto::ANNOTATION), strings)?;
		}
		v::TYPE_ARRAY => {
			for e in proto.msg_list(v::ARRAY_ELEMENT) {
				read_annotation_argument(e, strings)?;
			}
		}
		_ => {}
	}
	Ok(true)
}
