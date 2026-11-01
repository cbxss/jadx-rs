// Hand-written shared code for jadx-kotlin-metadata: subset of descriptors.proto / jvm_descriptors.proto messages (Class, Function, Property, ValueParameter, JvmMethodSignature, JvmPropertySignature, StringTableTypes)
//
// Schemas of the messages reachable from `ProtoBuf.Class` / `ProtoBuf.Package` /
// `ProtoBuf.Function` (Kotlin `core/metadata/src/metadata.proto` and
// `core/metadata.jvm/src/jvm_metadata.proto` at v2.3.10), plus the extensions registered in
// `JvmProtoBufUtil.EXTENSION_REGISTRY` (`JvmProtoBuf.registerAllExtensions` and
// `SerializationPluginMetadataExtensions.registerAllExtensions`). Every field is listed so the
// wire-format behavior (which length-delimited fields are parsed vs. skipped, required fields) is
// the generated parsers'. Field-number constants are named after the proto fields; proto2
// defaults are the `*_DEFAULT` constants.

use super::protobuf::{FieldDef, Kind, MsgDef};

const fn opt(number: u32, kind: Kind) -> FieldDef {
	FieldDef { number, kind, repeated: false, required: false }
}

const fn req(number: u32, kind: Kind) -> FieldDef {
	FieldDef { number, kind, repeated: false, required: true }
}

const fn rep(number: u32, kind: Kind) -> FieldDef {
	FieldDef { number, kind, repeated: true, required: false }
}

use Kind::{Bool, Bytes, Double, Float, Int32, SInt64};

const fn msg(def: &'static MsgDef) -> Kind {
	Kind::Message(def)
}

// ---- metadata.proto ----------------------------------------------------------------------

pub mod annotation {
	pub const ID: u32 = 1;
	pub const ARGUMENT: u32 = 2;
	pub mod argument {
		pub const NAME_ID: u32 = 1;
		pub const VALUE: u32 = 2;
		pub mod value {
			pub const TYPE: u32 = 1;
			pub const INT_VALUE: u32 = 2;
			pub const FLOAT_VALUE: u32 = 3;
			pub const DOUBLE_VALUE: u32 = 4;
			pub const STRING_VALUE: u32 = 5;
			pub const CLASS_ID: u32 = 6;
			pub const ENUM_VALUE_ID: u32 = 7;
			pub const ANNOTATION: u32 = 8;
			pub const ARRAY_ELEMENT: u32 = 9;
			pub const FLAGS: u32 = 10;
			pub const ARRAY_DIMENSION_COUNT: u32 = 11;
			/// `Annotation.Argument.Value.Type` names (`BYTE` = 0 is the default).
			pub const TYPE_NAMES: [&str; 13] = [
				"BYTE", "CHAR", "SHORT", "INT", "LONG", "FLOAT", "DOUBLE", "BOOLEAN", "STRING", "CLASS", "ENUM", "ANNOTATION", "ARRAY",
			];
			pub const TYPE_BYTE: i32 = 0;
			pub const TYPE_SHORT: i32 = 2;
			pub const TYPE_INT: i32 = 3;
			pub const TYPE_LONG: i32 = 4;
			pub const TYPE_STRING: i32 = 8;
			pub const TYPE_CLASS: i32 = 9;
			pub const TYPE_ENUM: i32 = 10;
			pub const TYPE_ANNOTATION: i32 = 11;
			pub const TYPE_ARRAY: i32 = 12;
		}
	}
}

pub static ANNOTATION: MsgDef = MsgDef {
	name: "Annotation",
	fields: &[req(1, Int32), rep(2, msg(&ANNOTATION_ARGUMENT))],
	extensions: &[],
};

pub static ANNOTATION_ARGUMENT: MsgDef = MsgDef {
	name: "Annotation.Argument",
	fields: &[req(1, Int32), req(2, msg(&ANNOTATION_ARGUMENT_VALUE))],
	extensions: &[],
};

pub static ANNOTATION_ARGUMENT_VALUE: MsgDef = MsgDef {
	name: "Annotation.Argument.Value",
	fields: &[
		opt(1, Kind::Enum(12)),
		opt(2, SInt64),
		opt(3, Float),
		opt(4, Double),
		opt(5, Int32),
		opt(6, Int32),
		opt(7, Int32),
		opt(8, msg(&ANNOTATION)),
		rep(9, msg(&ANNOTATION_ARGUMENT_VALUE)),
		opt(11, Int32),
		opt(10, Int32),
	],
	extensions: &[],
};

pub mod type_ {
	pub const FLAGS: u32 = 1;
	pub const ARGUMENT: u32 = 2;
	pub const NULLABLE: u32 = 3;
	pub const FLEXIBLE_TYPE_CAPABILITIES_ID: u32 = 4;
	pub const FLEXIBLE_UPPER_BOUND: u32 = 5;
	pub const CLASS_NAME: u32 = 6;
	pub const TYPE_PARAMETER: u32 = 7;
	pub const FLEXIBLE_UPPER_BOUND_ID: u32 = 8;
	pub const TYPE_PARAMETER_NAME: u32 = 9;
	pub const OUTER_TYPE: u32 = 10;
	pub const OUTER_TYPE_ID: u32 = 11;
	pub const TYPE_ALIAS_NAME: u32 = 12;
	pub const ABBREVIATED_TYPE: u32 = 13;
	pub const ABBREVIATED_TYPE_ID: u32 = 14;
	pub const ANNOTATION: u32 = 100;
	pub mod argument {
		pub const PROJECTION: u32 = 1;
		pub const TYPE: u32 = 2;
		pub const TYPE_ID: u32 = 3;
		/// `Projection.INV` (default).
		pub const PROJECTION_DEFAULT: i32 = 2;
		pub const PROJECTION_STAR: i32 = 3;
	}
}

pub static TYPE: MsgDef = MsgDef {
	name: "Type",
	fields: &[
		rep(2, msg(&TYPE_ARGUMENT)),
		opt(3, Bool),
		opt(4, Int32),
		opt(5, msg(&TYPE)),
		opt(8, Int32),
		opt(6, Int32),
		opt(7, Int32),
		opt(9, Int32),
		opt(12, Int32),
		opt(10, msg(&TYPE)),
		opt(11, Int32),
		opt(13, msg(&TYPE)),
		opt(14, Int32),
		opt(1, Int32),
		rep(100, msg(&ANNOTATION)),
	],
	// JvmProtoBuf.isRaw
	extensions: &[opt(101, Bool)],
};

pub static TYPE_ARGUMENT: MsgDef = MsgDef {
	name: "Type.Argument",
	fields: &[opt(1, Kind::Enum(3)), opt(2, msg(&TYPE)), opt(3, Int32)],
	extensions: &[],
};

pub mod type_parameter {
	pub const ID: u32 = 1;
	pub const NAME: u32 = 2;
	pub const REIFIED: u32 = 3;
	pub const VARIANCE: u32 = 4;
	pub const UPPER_BOUND: u32 = 5;
	pub const UPPER_BOUND_ID: u32 = 6;
	pub const ANNOTATION: u32 = 100;
}

pub static TYPE_PARAMETER: MsgDef = MsgDef {
	name: "TypeParameter",
	fields: &[
		req(1, Int32),
		req(2, Int32),
		opt(3, Bool),
		opt(4, Kind::Enum(2)),
		rep(5, msg(&TYPE)),
		rep(6, Int32),
		rep(100, msg(&ANNOTATION)),
	],
	extensions: &[],
};

pub mod class {
	pub const FLAGS: u32 = 1;
	pub const SUPERTYPE_ID: u32 = 2;
	pub const FQ_NAME: u32 = 3;
	pub const COMPANION_OBJECT_NAME: u32 = 4;
	pub const TYPE_PARAMETER: u32 = 5;
	pub const SUPERTYPE: u32 = 6;
	pub const NESTED_CLASS_NAME: u32 = 7;
	pub const CONSTRUCTOR: u32 = 8;
	pub const FUNCTION: u32 = 9;
	pub const PROPERTY: u32 = 10;
	pub const TYPE_ALIAS: u32 = 11;
	pub const ENUM_ENTRY: u32 = 13;
	pub const SEALED_SUBCLASS_FQ_NAME: u32 = 16;
	pub const INLINE_CLASS_UNDERLYING_PROPERTY_NAME: u32 = 17;
	pub const INLINE_CLASS_UNDERLYING_TYPE: u32 = 18;
	pub const INLINE_CLASS_UNDERLYING_TYPE_ID: u32 = 19;
	pub const CONTEXT_RECEIVER_TYPE: u32 = 20;
	pub const CONTEXT_RECEIVER_TYPE_ID: u32 = 21;
	pub const ANNOTATION: u32 = 25;
	pub const TYPE_TABLE: u32 = 30;
	pub const VERSION_REQUIREMENT: u32 = 31;
	pub const VERSION_REQUIREMENT_TABLE: u32 = 32;
	pub const COMPILER_PLUGIN_DATA: u32 = 33;
	/// `public final class, no annotations`
	pub const FLAGS_DEFAULT: i32 = 6;
	// JvmProtoBuf extensions
	pub const EXT_CLASS_MODULE_NAME: u32 = 101;
	pub const EXT_CLASS_LOCAL_VARIABLE: u32 = 102;
	pub const EXT_ANONYMOUS_OBJECT_ORIGIN_NAME: u32 = 103;
	pub const EXT_JVM_CLASS_FLAGS: u32 = 104;
	// SerializationPluginMetadataExtensions
	pub const EXT_PROPERTIES_NAMES_IN_PROGRAM_ORDER: u32 = 18000;
}

pub static CLASS: MsgDef = MsgDef {
	name: "Class",
	fields: &[
		opt(1, Int32),
		req(3, Int32),
		opt(4, Int32),
		rep(5, msg(&TYPE_PARAMETER)),
		rep(6, msg(&TYPE)),
		rep(2, Int32),
		rep(7, Int32),
		rep(20, msg(&TYPE)),
		rep(21, Int32),
		rep(8, msg(&CONSTRUCTOR)),
		rep(9, msg(&FUNCTION)),
		rep(10, msg(&PROPERTY)),
		rep(11, msg(&TYPE_ALIAS)),
		rep(13, msg(&ENUM_ENTRY)),
		rep(16, Int32),
		opt(17, Int32),
		opt(18, msg(&TYPE)),
		opt(19, Int32),
		rep(25, msg(&ANNOTATION)),
		opt(30, msg(&TYPE_TABLE)),
		rep(31, Int32),
		opt(32, msg(&VERSION_REQUIREMENT_TABLE)),
		rep(33, msg(&COMPILER_PLUGIN_DATA)),
	],
	extensions: &[opt(101, Int32), rep(102, msg(&PROPERTY)), opt(103, Int32), opt(104, Int32), rep(18000, Int32)],
};

pub mod package {
	pub const FUNCTION: u32 = 3;
	pub const PROPERTY: u32 = 4;
	pub const TYPE_ALIAS: u32 = 5;
	pub const TYPE_TABLE: u32 = 30;
	pub const VERSION_REQUIREMENT_TABLE: u32 = 32;
	// JvmProtoBuf extensions
	pub const EXT_PACKAGE_MODULE_NAME: u32 = 101;
	pub const EXT_PACKAGE_LOCAL_VARIABLE: u32 = 102;
}

pub static PACKAGE: MsgDef = MsgDef {
	name: "Package",
	fields: &[
		rep(3, msg(&FUNCTION)),
		rep(4, msg(&PROPERTY)),
		rep(5, msg(&TYPE_ALIAS)),
		opt(30, msg(&TYPE_TABLE)),
		opt(32, msg(&VERSION_REQUIREMENT_TABLE)),
	],
	extensions: &[opt(101, Int32), rep(102, msg(&PROPERTY))],
};

pub mod type_table {
	pub const TYPE: u32 = 1;
	pub const FIRST_NULLABLE: u32 = 2;
}

pub static TYPE_TABLE: MsgDef =
	MsgDef { name: "TypeTable", fields: &[rep(1, msg(&TYPE)), opt(2, Int32)], extensions: &[] };

pub mod constructor {
	pub const FLAGS: u32 = 1;
	pub const VALUE_PARAMETER: u32 = 2;
	pub const ANNOTATION: u32 = 3;
	pub const VERSION_REQUIREMENT: u32 = 31;
	pub const FLAGS_DEFAULT: i32 = 6;
	pub const EXT_CONSTRUCTOR_SIGNATURE: u32 = 100;
}

pub static CONSTRUCTOR: MsgDef = MsgDef {
	name: "Constructor",
	fields: &[
		opt(1, Int32),
		rep(2, msg(&VALUE_PARAMETER)),
		rep(31, Int32),
		rep(32, msg(&COMPILER_PLUGIN_DATA)),
		rep(3, msg(&ANNOTATION)),
	],
	extensions: &[opt(100, msg(&JVM_METHOD_SIGNATURE))],
};

pub mod function {
	pub const OLD_FLAGS: u32 = 1;
	pub const NAME: u32 = 2;
	pub const RETURN_TYPE: u32 = 3;
	pub const TYPE_PARAMETER: u32 = 4;
	pub const RECEIVER_TYPE: u32 = 5;
	pub const VALUE_PARAMETER: u32 = 6;
	pub const RETURN_TYPE_ID: u32 = 7;
	pub const RECEIVER_TYPE_ID: u32 = 8;
	pub const FLAGS: u32 = 9;
	pub const CONTEXT_RECEIVER_TYPE: u32 = 10;
	pub const CONTEXT_RECEIVER_TYPE_ID: u32 = 11;
	pub const ANNOTATION: u32 = 12;
	pub const CONTEXT_PARAMETER: u32 = 13;
	pub const TYPE_TABLE: u32 = 30;
	pub const VERSION_REQUIREMENT: u32 = 31;
	pub const CONTRACT: u32 = 32;
	pub const EXTENSION_RECEIVER_ANNOTATION: u32 = 34;
	/// `public final function, no annotations`
	pub const FLAGS_DEFAULT: i32 = 6;
	pub const EXT_METHOD_SIGNATURE: u32 = 100;
	pub const EXT_LAMBDA_CLASS_ORIGIN_NAME: u32 = 101;
}

pub static FUNCTION: MsgDef = MsgDef {
	name: "Function",
	fields: &[
		opt(9, Int32),
		opt(1, Int32),
		req(2, Int32),
		opt(3, msg(&TYPE)),
		opt(7, Int32),
		rep(4, msg(&TYPE_PARAMETER)),
		opt(5, msg(&TYPE)),
		opt(8, Int32),
		rep(10, msg(&TYPE)),
		rep(11, Int32),
		rep(13, msg(&VALUE_PARAMETER)),
		rep(6, msg(&VALUE_PARAMETER)),
		opt(30, msg(&TYPE_TABLE)),
		rep(31, Int32),
		opt(32, msg(&CONTRACT)),
		rep(33, msg(&COMPILER_PLUGIN_DATA)),
		rep(12, msg(&ANNOTATION)),
		rep(34, msg(&ANNOTATION)),
	],
	extensions: &[opt(100, msg(&JVM_METHOD_SIGNATURE)), opt(101, Int32)],
};

pub mod property {
	pub const OLD_FLAGS: u32 = 1;
	pub const NAME: u32 = 2;
	pub const RETURN_TYPE: u32 = 3;
	pub const TYPE_PARAMETER: u32 = 4;
	pub const RECEIVER_TYPE: u32 = 5;
	pub const SETTER_VALUE_PARAMETER: u32 = 6;
	pub const GETTER_FLAGS: u32 = 7;
	pub const SETTER_FLAGS: u32 = 8;
	pub const RETURN_TYPE_ID: u32 = 9;
	pub const RECEIVER_TYPE_ID: u32 = 10;
	pub const FLAGS: u32 = 11;
	pub const CONTEXT_RECEIVER_TYPE: u32 = 12;
	pub const CONTEXT_RECEIVER_TYPE_ID: u32 = 13;
	pub const ANNOTATION: u32 = 14;
	pub const GETTER_ANNOTATION: u32 = 15;
	pub const SETTER_ANNOTATION: u32 = 16;
	pub const CONTEXT_PARAMETER: u32 = 17;
	pub const VERSION_REQUIREMENT: u32 = 31;
	pub const EXTENSION_RECEIVER_ANNOTATION: u32 = 33;
	pub const BACKING_FIELD_ANNOTATION: u32 = 34;
	pub const DELEGATE_FIELD_ANNOTATION: u32 = 35;
	pub const GETTER_CONTRACT: u32 = 40;
	pub const SETTER_CONTRACT: u32 = 41;
	/// `public (6) final property with getter (512)`
	pub const FLAGS_DEFAULT: i32 = 518;
	pub const EXT_PROPERTY_SIGNATURE: u32 = 100;
	pub const EXT_FLAGS: u32 = 101;
}

pub static PROPERTY: MsgDef = MsgDef {
	name: "Property",
	fields: &[
		opt(11, Int32),
		opt(1, Int32),
		req(2, Int32),
		opt(3, msg(&TYPE)),
		opt(9, Int32),
		rep(4, msg(&TYPE_PARAMETER)),
		opt(5, msg(&TYPE)),
		opt(10, Int32),
		rep(12, msg(&TYPE)),
		rep(13, Int32),
		rep(17, msg(&VALUE_PARAMETER)),
		opt(6, msg(&VALUE_PARAMETER)),
		opt(7, Int32),
		opt(8, Int32),
		rep(31, Int32),
		rep(32, msg(&COMPILER_PLUGIN_DATA)),
		rep(14, msg(&ANNOTATION)),
		rep(15, msg(&ANNOTATION)),
		rep(16, msg(&ANNOTATION)),
		rep(33, msg(&ANNOTATION)),
		rep(34, msg(&ANNOTATION)),
		rep(35, msg(&ANNOTATION)),
		opt(40, msg(&CONTRACT)),
		opt(41, msg(&CONTRACT)),
	],
	extensions: &[opt(100, msg(&JVM_PROPERTY_SIGNATURE)), opt(101, Int32)],
};

pub mod value_parameter {
	pub const FLAGS: u32 = 1;
	pub const NAME: u32 = 2;
	pub const TYPE: u32 = 3;
	pub const VARARG_ELEMENT_TYPE: u32 = 4;
	pub const TYPE_ID: u32 = 5;
	pub const VARARG_ELEMENT_TYPE_ID: u32 = 6;
	pub const ANNOTATION: u32 = 7;
	pub const ANNOTATION_PARAMETER_DEFAULT_VALUE: u32 = 8;
	pub const FLAGS_DEFAULT: i32 = 0;
}

pub static VALUE_PARAMETER: MsgDef = MsgDef {
	name: "ValueParameter",
	fields: &[
		opt(1, Int32),
		req(2, Int32),
		opt(3, msg(&TYPE)),
		opt(5, Int32),
		opt(4, msg(&TYPE)),
		opt(6, Int32),
		rep(7, msg(&ANNOTATION)),
		opt(8, msg(&ANNOTATION_ARGUMENT_VALUE)),
	],
	extensions: &[],
};

pub mod type_alias {
	pub const FLAGS: u32 = 1;
	pub const NAME: u32 = 2;
	pub const TYPE_PARAMETER: u32 = 3;
	pub const UNDERLYING_TYPE: u32 = 4;
	pub const UNDERLYING_TYPE_ID: u32 = 5;
	pub const EXPANDED_TYPE: u32 = 6;
	pub const EXPANDED_TYPE_ID: u32 = 7;
	pub const ANNOTATION: u32 = 8;
	pub const VERSION_REQUIREMENT: u32 = 31;
	pub const FLAGS_DEFAULT: i32 = 6;
}

pub static TYPE_ALIAS: MsgDef = MsgDef {
	name: "TypeAlias",
	fields: &[
		opt(1, Int32),
		req(2, Int32),
		rep(3, msg(&TYPE_PARAMETER)),
		opt(4, msg(&TYPE)),
		opt(5, Int32),
		opt(6, msg(&TYPE)),
		opt(7, Int32),
		rep(8, msg(&ANNOTATION)),
		rep(31, Int32),
		rep(32, msg(&COMPILER_PLUGIN_DATA)),
	],
	extensions: &[],
};

pub mod enum_entry {
	pub const NAME: u32 = 1;
	pub const ANNOTATION: u32 = 2;
}

pub static ENUM_ENTRY: MsgDef =
	MsgDef { name: "EnumEntry", fields: &[opt(1, Int32), rep(2, msg(&ANNOTATION))], extensions: &[] };

pub mod version_requirement {
	pub const VERSION: u32 = 1;
	pub const VERSION_FULL: u32 = 2;
	pub const LEVEL: u32 = 3;
	pub const ERROR_CODE: u32 = 4;
	pub const MESSAGE: u32 = 5;
	pub const VERSION_KIND: u32 = 6;
	pub mod version_requirement_table {
		pub const REQUIREMENT: u32 = 1;
	}
}

pub static VERSION_REQUIREMENT: MsgDef = MsgDef {
	name: "VersionRequirement",
	fields: &[opt(1, Int32), opt(2, Int32), opt(3, Kind::Enum(2)), opt(4, Int32), opt(5, Int32), opt(6, Kind::Enum(2))],
	extensions: &[],
};

pub static VERSION_REQUIREMENT_TABLE: MsgDef =
	MsgDef { name: "VersionRequirementTable", fields: &[rep(1, msg(&VERSION_REQUIREMENT))], extensions: &[] };

pub mod contract {
	pub const EFFECT: u32 = 1;
	pub mod effect {
		pub const EFFECT_TYPE: u32 = 1;
		pub const EFFECT_CONSTRUCTOR_ARGUMENT: u32 = 2;
		pub const CONCLUSION_OF_CONDITIONAL_EFFECT: u32 = 3;
		pub const KIND: u32 = 4;
	}
	pub mod expression {
		pub const FLAGS: u32 = 1;
		pub const VALUE_PARAMETER_REFERENCE: u32 = 2;
		pub const CONSTANT_VALUE: u32 = 3;
		pub const IS_INSTANCE_TYPE: u32 = 4;
		pub const IS_INSTANCE_TYPE_ID: u32 = 5;
		pub const AND_ARGUMENT: u32 = 6;
		pub const OR_ARGUMENT: u32 = 7;
	}
}

pub static CONTRACT: MsgDef = MsgDef { name: "Contract", fields: &[rep(1, msg(&EFFECT))], extensions: &[] };

pub static EFFECT: MsgDef = MsgDef {
	name: "Effect",
	fields: &[
		opt(1, Kind::Enum(2)),
		rep(2, msg(&EXPRESSION)),
		opt(3, msg(&EXPRESSION)),
		opt(4, Kind::Enum(2)),
		opt(5, Kind::Enum(2)),
	],
	extensions: &[],
};

pub static EXPRESSION: MsgDef = MsgDef {
	name: "Expression",
	fields: &[
		opt(1, Int32),
		opt(2, Int32),
		opt(3, Kind::Enum(2)),
		opt(4, msg(&TYPE)),
		opt(5, Int32),
		rep(6, msg(&EXPRESSION)),
		rep(7, msg(&EXPRESSION)),
	],
	extensions: &[],
};

pub static COMPILER_PLUGIN_DATA: MsgDef =
	MsgDef { name: "CompilerPluginData", fields: &[req(1, Int32), req(2, Bytes)], extensions: &[] };

// ---- jvm_metadata.proto ------------------------------------------------------------------

pub mod string_table_types {
	pub const RECORD: u32 = 1;
	pub const LOCAL_NAME: u32 = 5;
	pub mod record {
		pub const RANGE: u32 = 1;
		pub const PREDEFINED_INDEX: u32 = 2;
		pub const OPERATION: u32 = 3;
		pub const SUBSTRING_INDEX: u32 = 4;
		pub const REPLACE_CHAR: u32 = 5;
		pub const STRING: u32 = 6;
		pub const RANGE_DEFAULT: i32 = 1;
		pub const OPERATION_NONE: i32 = 0;
		pub const OPERATION_INTERNAL_TO_CLASS_ID: i32 = 1;
		pub const OPERATION_DESC_TO_CLASS_ID: i32 = 2;
	}
}

pub static STRING_TABLE_TYPES: MsgDef = MsgDef {
	name: "StringTableTypes",
	fields: &[rep(1, msg(&STRING_TABLE_TYPES_RECORD)), rep(5, Int32)],
	extensions: &[],
};

pub static STRING_TABLE_TYPES_RECORD: MsgDef = MsgDef {
	name: "StringTableTypes.Record",
	fields: &[opt(1, Int32), opt(2, Int32), opt(6, Bytes), opt(3, Kind::Enum(2)), rep(4, Int32), rep(5, Int32)],
	extensions: &[],
};

/// `JvmMethodSignature` and `JvmFieldSignature` (same layout).
pub mod jvm_member_signature {
	pub const NAME: u32 = 1;
	pub const DESC: u32 = 2;
}

pub static JVM_METHOD_SIGNATURE: MsgDef =
	MsgDef { name: "JvmMethodSignature", fields: &[opt(1, Int32), opt(2, Int32)], extensions: &[] };

pub static JVM_FIELD_SIGNATURE: MsgDef =
	MsgDef { name: "JvmFieldSignature", fields: &[opt(1, Int32), opt(2, Int32)], extensions: &[] };

pub mod jvm_property_signature {
	pub const FIELD: u32 = 1;
	pub const SYNTHETIC_METHOD: u32 = 2;
	pub const GETTER: u32 = 3;
	pub const SETTER: u32 = 4;
	pub const DELEGATE_METHOD: u32 = 5;
}

pub static JVM_PROPERTY_SIGNATURE: MsgDef = MsgDef {
	name: "JvmPropertySignature",
	fields: &[
		opt(1, msg(&JVM_FIELD_SIGNATURE)),
		opt(2, msg(&JVM_METHOD_SIGNATURE)),
		opt(3, msg(&JVM_METHOD_SIGNATURE)),
		opt(4, msg(&JVM_METHOD_SIGNATURE)),
		opt(5, msg(&JVM_METHOD_SIGNATURE)),
	],
	extensions: &[],
};
