// Hand-written shared code for jadx-kotlin-metadata: JvmMethodSignature, JvmFieldSignature, JvmMetadataVersion
//
// kotlin.metadata.jvm `JvmMethodSignature` / `JvmFieldSignature` / `JvmMetadataVersion`, and
// `JvmProtoBufUtil` (`read*DataFrom`, `getJvmMethodSignature`, `getJvmConstructorSignature`,
// `getJvmFieldSignature`) with `ClassMapperLite` (Kotlin v2.3.10).

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::LazyLock;

use jadx_java::java::exceptions::{JavaThrowable, ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION, ILLEGAL_ARGUMENT_EXCEPTION, NULL_POINTER_EXCEPTION};
use jadx_java::java::{JResult, JStr, JStrBuilder};

use super::bit_encoding;
use super::jvm_name_resolver::JvmNameResolver;
use super::km::{function_receiver_type, function_return_type, property_return_type, value_parameter_type, TypeTable};
use super::proto::{self, constructor, function, jvm_member_signature as sig, jvm_property_signature, property, type_};
use super::protobuf::{self, Msg, MsgDef};

/// kotlin.metadata.jvm `JvmMethodSignature`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JvmMethodSignature {
	pub name: JStr,
	pub descriptor: JStr,
}

impl JvmMethodSignature {
	pub fn new(name: JStr, descriptor: JStr) -> JvmMethodSignature {
		JvmMethodSignature { name, descriptor }
	}

	pub fn get_name(&self) -> &JStr {
		&self.name
	}

	pub fn get_descriptor(&self) -> &JStr {
		&self.descriptor
	}

	/// `toString()`: `name + descriptor`.
	pub fn to_jstring(&self) -> JStr {
		self.name.concat(&self.descriptor)
	}
}

/// kotlin.metadata.jvm `JvmFieldSignature`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JvmFieldSignature {
	pub name: JStr,
	pub descriptor: JStr,
}

impl JvmFieldSignature {
	pub fn new(name: JStr, descriptor: JStr) -> JvmFieldSignature {
		JvmFieldSignature { name, descriptor }
	}

	pub fn get_name(&self) -> &JStr {
		&self.name
	}

	pub fn get_descriptor(&self) -> &JStr {
		&self.descriptor
	}

	/// `toString()`: `"$name:$descriptor"`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&self.name).append_str(":").append(&self.descriptor);
		sb.build()
	}
}

/// kotlin.metadata.jvm `JvmMetadataVersion`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct JvmMetadataVersion {
	pub major: i32,
	pub minor: i32,
	pub patch: i32,
}

impl JvmMetadataVersion {
	/// `JvmMetadataVersion(major, minor, patch)`: negative components throw
	/// `IllegalArgumentException`.
	pub fn new(major: i32, minor: i32, patch: i32) -> JResult<JvmMetadataVersion> {
		let iae = |m: &str| Err(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, m));
		if major < 0 {
			return iae("Major version should be not less than 0");
		}
		if minor < 0 {
			return iae("Minor version should be not less than 0");
		}
		if patch < 0 {
			return iae("Patch version should be not less than 0");
		}
		Ok(JvmMetadataVersion { major, minor, patch })
	}

	/// `JvmMetadataVersion(intArray)`: `intArray[0], intArray[1], intArray[2]`.
	pub fn from_int_array(a: &[i32]) -> JResult<JvmMetadataVersion> {
		let at = |i: usize| {
			a.get(i).copied().ok_or_else(|| {
				JavaThrowable::new(&ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION, format!("Index {} out of bounds for length {}", i, a.len()))
			})
		};
		JvmMetadataVersion::new(at(0)?, at(1)?, at(2)?)
	}

	/// `toString()`.
	pub fn to_jstring(&self) -> JStr {
		JStr::from(format!("{}.{}.{}", self.major, self.minor, self.patch))
	}
}

impl PartialOrd for JvmMetadataVersion {
	fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
		Some(self.cmp(other))
	}
}

impl Ord for JvmMetadataVersion {
	/// `compareTo`: major, then minor, then patch.
	fn cmp(&self, other: &Self) -> Ordering {
		self.major.cmp(&other.major).then(self.minor.cmp(&other.minor)).then(self.patch.cmp(&other.patch))
	}
}

// ---------------------------------------------------------------------------------------------
// ClassMapperLite

static CLASS_MAPPER_LITE: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
	let mut map = HashMap::new();
	let primitives = [
		("Boolean", "Z"),
		("Char", "C"),
		("Byte", "B"),
		("Short", "S"),
		("Int", "I"),
		("Float", "F"),
		("Long", "J"),
		("Double", "D"),
	];
	for (k, v) in primitives {
		map.insert(format!("kotlin/{}", k), v.to_string());
		map.insert(format!("kotlin/{}Array", k), format!("[{}", v));
	}
	map.insert("kotlin/Unit".to_string(), "V".to_string());
	let mut add = |kotlin_simple_name: &str, java_internal_name: &str| {
		map.insert(format!("kotlin/{}", kotlin_simple_name), format!("L{};", java_internal_name));
	};
	add("Any", "java/lang/Object");
	add("Nothing", "java/lang/Void");
	add("Annotation", "java/lang/annotation/Annotation");
	for klass in ["String", "CharSequence", "Throwable", "Cloneable", "Number", "Comparable", "Enum"] {
		add(klass, &format!("java/lang/{}", klass));
	}
	for klass in ["Iterator", "Collection", "List", "Set", "Map", "ListIterator"] {
		add(&format!("collections/{}", klass), &format!("java/util/{}", klass));
		add(&format!("collections/Mutable{}", klass), &format!("java/util/{}", klass));
	}
	add("collections/Iterable", "java/lang/Iterable");
	add("collections/MutableIterable", "java/lang/Iterable");
	add("collections/Map.Entry", "java/util/Map$Entry");
	add("collections/MutableMap.MutableEntry", "java/util/Map$Entry");
	for i in 0..=22 {
		add(&format!("Function{}", i), &format!("kotlin/jvm/functions/Function{}", i));
		add(&format!("reflect/KFunction{}", i), "kotlin/reflect/KFunction");
	}
	for klass in ["Char", "Byte", "Short", "Int", "Float", "Long", "Double", "String", "Enum"] {
		add(&format!("{}.Companion", klass), &format!("kotlin/jvm/internal/{}CompanionObject", klass));
	}
	map
});

/// `ClassMapperLite.mapClass(classId)`.
pub fn map_class(class_id: &JStr) -> JStr {
	if let Ok(key) = String::from_utf16(&class_id.as_utf16()) {
		if let Some(v) = CLASS_MAPPER_LITE.get(&key) {
			return JStr::from(v.as_str());
		}
	}
	let mut sb = JStrBuilder::new();
	sb.append_str("L").append(&class_id.replace(&JStr::from("."), &JStr::from("$"))).append_str(";");
	sb.build()
}

/// `JvmProtoBufUtil.mapTypeDefault(type, nameResolver)`.
fn map_type_default(ty: &Msg, name_resolver: &JvmNameResolver) -> JResult<Option<JStr>> {
	match ty.int32(type_::CLASS_NAME) {
		Some(n) => Ok(Some(map_class(&name_resolver.get_qualified_class_name(n)?))),
		None => Ok(None),
	}
}

// ---------------------------------------------------------------------------------------------
// JvmProtoBufUtil

/// `readClassDataFrom` / `readPackageDataFrom` / `readFunctionDataFrom`: decode `data`, read the
/// `StringTableTypes` (`parseDelimitedFrom`), then parse `def` from the rest of the stream.
pub fn read_data_from(data: &[JStr], strings: &[JStr], def: &'static MsgDef) -> JResult<(JvmNameResolver, Msg)> {
	let bytes = bit_encoding::decode_bytes(data)?;
	let Some((types, used)) = protobuf::parse_delimited_from(&bytes, &proto::STRING_TABLE_TYPES)? else {
		// `readNameResolver`: Kotlin's null check of the platform-typed `parseDelimitedFrom(..)` result
		return Err(JavaThrowable::new(&NULL_POINTER_EXCEPTION, "parseDelimitedFrom(...) must not be null"));
	};
	let resolver = JvmNameResolver::new(&types, strings.to_vec());
	let proto = protobuf::parse_from(&bytes[used..], def)?;
	Ok((resolver, proto))
}

/// `JvmProtoBufUtil.getJvmMethodSignature(proto, nameResolver, typeTable)`.
pub fn get_jvm_method_signature(
	proto: &Msg,
	name_resolver: &JvmNameResolver,
	type_table: &TypeTable,
) -> JResult<Option<JvmMethodSignature>> {
	let signature = proto.msg(function::EXT_METHOD_SIGNATURE);
	let name = match signature.as_ref().and_then(|s| s.int32(sig::NAME)) {
		Some(n) => n,
		None => proto.int32_or(function::NAME, 0),
	};
	let desc = match signature.as_ref().and_then(|s| s.int32(sig::DESC)) {
		Some(d) => name_resolver.get_string(d)?,
		None => {
			let mut parameter_types = Vec::new();
			if let Some(t) = function_receiver_type(proto, type_table)? {
				parameter_types.push(t);
			}
			for vp in proto.msg_list(function::VALUE_PARAMETER) {
				parameter_types.push(value_parameter_type(vp, type_table)?);
			}
			let mut sb = JStrBuilder::new();
			sb.append_str("(");
			for t in &parameter_types {
				let Some(d) = map_type_default(t, name_resolver)? else {
					return Ok(None);
				};
				sb.append(&d);
			}
			let Some(return_type_desc) = map_type_default(&function_return_type(proto, type_table)?, name_resolver)? else {
				return Ok(None);
			};
			sb.append_str(")").append(&return_type_desc);
			sb.build()
		}
	};
	Ok(Some(JvmMethodSignature::new(name_resolver.get_string(name)?, desc)))
}

/// `JvmProtoBufUtil.getJvmConstructorSignature(proto, nameResolver, typeTable)`.
pub fn get_jvm_constructor_signature(
	proto: &Msg,
	name_resolver: &JvmNameResolver,
	type_table: &TypeTable,
) -> JResult<Option<JvmMethodSignature>> {
	let signature = proto.msg(constructor::EXT_CONSTRUCTOR_SIGNATURE);
	let name = match signature.as_ref().and_then(|s| s.int32(sig::NAME)) {
		Some(n) => name_resolver.get_string(n)?,
		None => JStr::from("<init>"),
	};
	let desc = match signature.as_ref().and_then(|s| s.int32(sig::DESC)) {
		Some(d) => name_resolver.get_string(d)?,
		None => {
			let mut sb = JStrBuilder::new();
			sb.append_str("(");
			for vp in proto.msg_list(constructor::VALUE_PARAMETER) {
				let Some(d) = map_type_default(&value_parameter_type(vp, type_table)?, name_resolver)? else {
					return Ok(None);
				};
				sb.append(&d);
			}
			sb.append_str(")V");
			sb.build()
		}
	};
	Ok(Some(JvmMethodSignature::new(name, desc)))
}

/// `JvmProtoBufUtil.getJvmFieldSignature(proto, nameResolver, typeTable)` (with
/// `requireHasFieldFlag = true`).
pub fn get_jvm_field_signature(
	proto: &Msg,
	name_resolver: &JvmNameResolver,
	type_table: &TypeTable,
) -> JResult<Option<JvmFieldSignature>> {
	let Some(signature) = proto.msg(property::EXT_PROPERTY_SIGNATURE) else {
		return Ok(None);
	};
	let Some(field) = signature.msg(jvm_property_signature::FIELD) else {
		return Ok(None);
	};
	let name = field.int32(sig::NAME).unwrap_or_else(|| proto.int32_or(property::NAME, 0));
	let desc = match field.int32(sig::DESC) {
		Some(d) => name_resolver.get_string(d)?,
		None => match map_type_default(&property_return_type(proto, type_table)?, name_resolver)? {
			Some(d) => d,
			None => return Ok(None),
		},
	};
	Ok(Some(JvmFieldSignature::new(name_resolver.get_string(name)?, desc)))
}
