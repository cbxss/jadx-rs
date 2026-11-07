// Ported from jadx-core/src/main/java/jadx/core/codegen/AnnotationGen.java

//! Java `public class AnnotationGen`.
//!
//! Value-scope class (TYPES.tsv, equality `identity`). Fields (OWNERSHIP.tsv): `cls` → `ClassId`
//! (back-reference), `classGen` → the owning `ClassGen`. Java builds it inside the `ClassGen`
//! constructor with a back-reference to that `ClassGen` (`new AnnotationGen(cls, this)`), which a
//! Rust struct cannot own; `ClassGen::get_annotation_gen()` builds this object on each use from
//! `cls` and `&self` (see `class_gen.rs` module docs), so `classGen` is held as `&'a ClassGen<'a>`.
//! The struct is `Copy`: `MethodGen.annotationGen = classGen.getAnnotationGen()` keeps a copy.
//!
//! Calling convention: every method touches only root data, so it takes `root: &mut RootNode`
//! (`RootNode.resolveClass(String)`, `FieldInfo.fromRef` and `ClassGen.useType/useClass` need
//! `&mut`). `ICodeWriter` parameters are `&mut dyn ICodeWriter` (as in `class_gen.rs`).
//! `cls.root()` is the same `RootNode` as the `root` parameter. Gap: `insn_gen.rs`
//! `make_static_field_access_i_code_writer_field_info_class_gen` takes `cx: &mut Ctx` although
//! Java's static `InsnGen.makeStaticFieldAccess` reads only root data (`ClassGen.useClass` here
//! takes `root`); the call below passes `root` per this convention.

use jadx_input_api::api::plugins::input::data::annotations::encoded_type::EncodedType;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;
use jadx_input_api::api::plugins::input::data::attributes::types::annotation_default_attr::AnnotationDefaultAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::annotation_method_params_attr::AnnotationMethodParamsAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::annotations_attr::AnnotationsAttr;
use jadx_input_api::api::plugins::input::data::i_field_ref::IFieldRef;

use crate::api::i_code_writer::ICodeWriter;
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::core::codegen::class_gen::ClassGen;
use crate::core::codegen::insn_gen;
use crate::core::consts;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::field_info;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::string_utils::{self, StringUtils};
use crate::ir::{AttrRef, ClassId, FieldId, MethodId, Shared};
use crate::java::JStr;
use crate::java::object::{self, JavaObject};
use crate::jthrow;

#[derive(Clone, Copy)]
pub struct AnnotationGen<'a> {
	cls: ClassId,
	class_gen: &'a ClassGen<'a>,
}

impl<'a> AnnotationGen<'a> {
	/// Java `public AnnotationGen(ClassNode cls, ClassGen classGen)`.
	pub fn new(cls: ClassId, class_gen: &'a ClassGen<'a>) -> AnnotationGen<'a> {
		AnnotationGen { cls, class_gen }
	}

	/// Java `public void addForClass(ICodeWriter code)`.
	pub fn add_for_class(&self, root: &mut RootNode, code: &mut dyn ICodeWriter) {
		self.add(root, CodeNodeRef::Class(self.cls), code);
	}

	/// Java `public void addForMethod(ICodeWriter code, MethodNode mth)`.
	pub fn add_for_method(&self, root: &mut RootNode, code: &mut dyn ICodeWriter, mth: MethodId) {
		self.add(root, CodeNodeRef::Method(mth), code);
	}

	/// Java `public void addForField(ICodeWriter code, FieldNode field)`.
	pub fn add_for_field(&self, root: &mut RootNode, code: &mut dyn ICodeWriter, field: FieldId) {
		self.add(root, CodeNodeRef::Field(field), code);
	}

	/// Java `public void addForParameter(ICodeWriter code, AnnotationMethodParamsAttr paramsAnnotations, int n)`.
	///
	/// `paramsAnnotations` is the attribute handle (TYPES.tsv `AttrRef<AnnotationMethodParamsAttr>`);
	/// it is locked only to read the list entry, not across the code-writing calls.
	pub fn add_for_parameter(
		&self,
		root: &mut RootNode,
		code: &mut dyn ICodeWriter,
		params_annotations: &AttrRef<AnnotationMethodParamsAttr>,
		n: i32,
	) {
		let a_list: Option<AttrRef<AnnotationsAttr>> = {
			let params = params_annotations.get_ref();
			let param_list = params.get_param_list();
			if n >= param_list.len() as i32 {
				return;
			}
			param_list[n as usize].clone()
		};
		let a_list = match a_list {
			Some(a_list) if !a_list.get_ref().is_empty() => a_list,
			_ => return,
		};
		let all: Vec<Shared<dyn IAnnotation>> = a_list.get_ref().get_all().cloned().collect();
		for a in all.iter() {
			self.format_annotation(root, code, a);
			code.add_char(b' ' as u16);
		}
	}

	/// Java `private void add(IAttributeNode node, ICodeWriter code)`.
	///
	/// `node` is the `ClassNode` / `MethodNode` / `FieldNode` Java passes (root arena nodes), as a
	/// `CodeNodeRef`; the attribute handle is read first so no arena borrow is held while writing.
	fn add(&self, root: &mut RootNode, node: CodeNodeRef, code: &mut dyn ICodeWriter) {
		let a_list: Option<AttrRef<AnnotationsAttr>> = match node {
			CodeNodeRef::Class(c) => root.arenas.classes[c].get::<AnnotationsAttr>(&*jadx_attr_type::ANNOTATION_LIST),
			CodeNodeRef::Method(m) => root.arenas.methods[m].get::<AnnotationsAttr>(&*jadx_attr_type::ANNOTATION_LIST),
			CodeNodeRef::Field(f) => root.arenas.fields[f].get::<AnnotationsAttr>(&*jadx_attr_type::ANNOTATION_LIST),
			CodeNodeRef::Pkg(_) | CodeNodeRef::Var(_) => {
				unreachable!("AnnotationGen.add: Java passes only ClassNode, MethodNode or FieldNode")
			}
		};
		let a_list = match a_list {
			Some(a_list) if !a_list.get_ref().is_empty() => a_list,
			_ => return,
		};
		let all: Vec<Shared<dyn IAnnotation>> = a_list.get_ref().get_all().cloned().collect();
		for a in all.iter() {
			let a_cls: JStr = a.get_ref().get_annotation_class();
			if a_cls != JStr::from(consts::OVERRIDE_ANNOTATION) {
				code.start_line();
				self.format_annotation(root, code, a);
			}
		}
	}

	/// Java `private void formatAnnotation(ICodeWriter code, IAnnotation a)`.
	fn format_annotation(&self, root: &mut RootNode, code: &mut dyn ICodeWriter, a: &Shared<dyn IAnnotation>) {
		code.add_char(b'@' as u16);
		let annotation_class: JStr = a.get_ref().get_annotation_class();
		// `cls.root().resolveClass(..)`: `cls.root()` is `root`.
		let ann_cls: Option<ClassId> = root.resolve_class_string(&annotation_class);
		if let Some(ann_cls) = ann_cls {
			self.class_gen.use_class_i_code_writer_class_node(root, code, ann_cls);
		} else {
			self.class_gen.use_class_i_code_writer_string(root, code, &a.get_ref().get_annotation_class());
		}

		// Snapshot of `a.getValues()` in the map's iteration order: the annotation guard is not held
		// across the nested writes (nested annotations are other `Shared` objects; nothing mutates).
		// Java's map is a LinkedHashMap (AnnotationsParser.java:147): parameters print in declaration order.
		let vl: Vec<(JStr, EncodedValue)> = a.get_ref().get_values().iter().map(|(k, v)| (k.clone(), v.clone())).collect();
		if !vl.is_empty() {
			code.add_char(b'(' as u16);
			let size = vl.len();
			for (i, (key, value)) in vl.iter().enumerate() {
				let param_name: JStr = self.get_param_name(root, ann_cls, key);
				if param_name == JStr::from("value") && size == 1 {
					// don't add "value = " if no other parameters
				} else {
					code.add_string(&param_name);
					code.add_string(&JStr::from(" = "));
				}
				self.encode_value(root, code, value);
				if i + 1 < size {
					code.add_string(&JStr::from(", "));
				}
			}
			code.add_char(b')' as u16);
		}
	}

	/// Java `private String getParamName(@Nullable ClassNode annCls, String paramName)`.
	fn get_param_name(&self, root: &RootNode, ann_cls: Option<ClassId>, param_name: &JStr) -> JStr {
		if let Some(ann_cls) = ann_cls {
			// TODO: save value type and search using signature
			let mth: Option<MethodId> = ClassNode::search_method_by_short_name(root, ann_cls, param_name);
			if let Some(mth) = mth {
				return MethodNode::get_alias(root, mth);
			}
		}
		param_name.clone()
	}

	/// Java `public void addThrows(MethodNode mth, ICodeWriter code)`.
	pub fn add_throws(&self, root: &mut RootNode, mth: MethodId, code: &mut dyn ICodeWriter) {
		let throw_list = MethodNode::get_throws(root, mth);
		if !throw_list.is_empty() {
			code.add_string(&JStr::from(" throws "));
			let len = throw_list.len();
			for (i, ex) in throw_list.iter().enumerate() {
				let ex: &ArgType = ex;
				self.class_gen.use_type(root, code, ex);
				if i + 1 < len {
					code.add_string(&JStr::from(", "));
				}
			}
		}
	}

	/// Java `public EncodedValue getAnnotationDefaultValue(MethodNode mth)`.
	///
	/// `None` is Java's `null`. The value is copied out of the attribute (`EncodedValue` is a value
	/// type with Java `equals`; Java callers only read it).
	pub fn get_annotation_default_value(&self, root: &RootNode, mth: MethodId) -> Option<EncodedValue> {
		let default_attr: Option<AttrRef<AnnotationDefaultAttr>> =
			root.arenas.methods[mth].get::<AnnotationDefaultAttr>(&*jadx_attr_type::ANNOTATION_DEFAULT);
		let default_attr = default_attr?;
		let value = default_attr.get_ref().get_value().clone();
		Some(value)
	}

	// TODO: refactor this boilerplate code
	/// Java `public void encodeValue(RootNode root, ICodeWriter code, EncodedValue encodedValue)`.
	pub fn encode_value(&self, root: &mut RootNode, code: &mut dyn ICodeWriter, encoded_value: &EncodedValue) {
		// JAVA: encodedValue == null unreachable — `{ code.add("null"); return; }`; every Java
		// caller passes a non-null value (MethodGen null-checks `def`; ClassGen passes a non-null
		// constValue; map values and array elements are non-null), so the parameter is not `Option`
		// (PORTING.md resolved question 3).

		// Copy of `cls.root().getStringUtils()` (read-only config holder) so no `root` borrow is held
		// across the `&mut RootNode` calls below; Java reads the same object.
		let string_utils: StringUtils = self.get_string_utils(root).clone();
		let value: &EncodedVal = encoded_value.get_value();
		match encoded_value.get_type() {
			EncodedType::ENCODED_NULL => {
				code.add_string(&JStr::from("null"));
			}
			EncodedType::ENCODED_BOOLEAN => {
				code.add_string(&JStr::from(if matches!(value, EncodedVal::Bool(true)) { "true" } else { "false" }));
			}
			EncodedType::ENCODED_BYTE => {
				let v = match value {
					EncodedVal::Byte(v) => *v,
					_ => panic!("ClassCastException: EncodedValue value is not a java.lang.Byte"),
				};
				code.add_string(&string_utils.format_byte(v as i64, false));
			}
			EncodedType::ENCODED_SHORT => {
				let v = match value {
					EncodedVal::Short(v) => *v,
					_ => panic!("ClassCastException: EncodedValue value is not a java.lang.Short"),
				};
				code.add_string(&string_utils.format_short(v as i64, false));
			}
			EncodedType::ENCODED_CHAR => {
				let v = match value {
					EncodedVal::Char(v) => *v,
					_ => panic!("ClassCastException: EncodedValue value is not a java.lang.Character"),
				};
				code.add_string(&string_utils.unescape_char_char(v));
			}
			EncodedType::ENCODED_INT => {
				let v = match value {
					EncodedVal::Int(v) => *v,
					_ => panic!("ClassCastException: EncodedValue value is not a java.lang.Integer"),
				};
				code.add_string(&string_utils.format_integer(v as i64, false));
			}
			EncodedType::ENCODED_LONG => {
				let v = match value {
					EncodedVal::Long(v) => *v,
					_ => panic!("ClassCastException: EncodedValue value is not a java.lang.Long"),
				};
				code.add_string(&string_utils.format_long(v, false));
			}
			EncodedType::ENCODED_FLOAT => {
				let v = match value {
					EncodedVal::Float(v) => *v,
					_ => panic!("ClassCastException: EncodedValue value is not a java.lang.Float"),
				};
				code.add_string(&string_utils::format_float(v));
			}
			EncodedType::ENCODED_DOUBLE => {
				let v = match value {
					EncodedVal::Double(v) => *v,
					_ => panic!("ClassCastException: EncodedValue value is not a java.lang.Double"),
				};
				code.add_string(&string_utils::format_double(v));
			}
			EncodedType::ENCODED_STRING => {
				// `(String) value`: both `String` and `Type` payloads are Java Strings.
				let v = match value {
					EncodedVal::String(s) | EncodedVal::Type(s) => s,
					// JAVA: `(String) null` casts; `unescapeString(null)` then NPEs on `str.length()`
					// (the dex parser stores null for a NO_INDEX string).
					EncodedVal::Null => {
						panic!("NullPointerException: Cannot invoke \"String.length()\" because \"str\" is null")
					}
					other => other.throw_class_cast("java.lang.String"),
				};
				code.add_string(&string_utils.unescape_string(v));
			}
			EncodedType::ENCODED_TYPE => {
				// `(String) value`: both `String` and `Type` payloads are Java Strings.
				let v = match value {
					EncodedVal::String(s) | EncodedVal::Type(s) => s,
					// JAVA: `(String) null` casts; `ArgType.parse(null)` throws its own
					// "Failed to parse type string: null" (the dex parser stores null for a NO_INDEX type).
					EncodedVal::Null => jthrow!(JADX_RUNTIME_EXCEPTION, "Failed to parse type string: null"),
					other => other.throw_class_cast("java.lang.String"),
				};
				let t: ArgType = arg_type::parse_string(v);
				self.class_gen.use_type(root, code, &t);
				code.add_string(&JStr::from(".class"));
			}
			EncodedType::ENCODED_ENUM | EncodedType::ENCODED_FIELD => {
				// must be a static field
				if let EncodedVal::Field(field_ref) = value {
					let field_ref: Shared<dyn IFieldRef> = field_ref.clone();
					let field_info = {
						let guard = field_ref.get_ref();
						field_info::from_ref(root, &*guard)
					};
					insn_gen::make_static_field_access_i_code_writer_field_info_class_gen(root, code, field_info, self.class_gen);
				}
				// JAVA: `else if (value instanceof FieldInfo) { InsnGen.makeStaticFieldAccess(code,
				// (FieldInfo) value, classGen); }` — `ModVisitor.java:335` stores a core `FieldInfo` in an
				// `ENCODED_FIELD` value, carried as `EncodedVal::CoreFieldInfo` (raw `FieldInfoId` index;
				// OWNERSHIP.tsv EncodedValue.value `IFieldRef|FieldInfoId`).
				else if let EncodedVal::CoreFieldInfo(idx) = value {
					insn_gen::make_static_field_access_i_code_writer_field_info_class_gen(
						root,
						code,
						crate::ir::FieldInfoId(*idx),
						self.class_gen,
					);
				}
				else {
					let cls_name: &str = match value {
						EncodedVal::Null => panic!("NPE: value.getClass() on null"),
						EncodedVal::Bool(_) => "java.lang.Boolean",
						EncodedVal::Byte(_) => "java.lang.Byte",
						EncodedVal::Short(_) => "java.lang.Short",
						EncodedVal::Char(_) => "java.lang.Character",
						EncodedVal::Int(_) => "java.lang.Integer",
						EncodedVal::Long(_) => "java.lang.Long",
						EncodedVal::Float(_) => "java.lang.Float",
						EncodedVal::Double(_) => "java.lang.Double",
						EncodedVal::String(_) | EncodedVal::Type(_) => "java.lang.String",
						// every producer builds an `ArrayList` (EncodedValueParser.java:93,
						// EncodedValueReader.java:55; ModVisitor.java:331 reuses it)
						EncodedVal::Array(_) => "java.util.ArrayList",
						// `value.getClass()` of an input-API object: its concrete Java implementation class
						EncodedVal::Method(m) => JavaObject::java_class_name(&*m.get_ref()),
						EncodedVal::MethodType(p) => JavaObject::java_class_name(&**p),
						EncodedVal::MethodHandle(h) => JavaObject::java_class_name(&*h.get_ref()),
						EncodedVal::Annotation(a) => JavaObject::java_class_name(&*a.get_ref()),
						// handled by the branches above
						EncodedVal::Field(_) | EncodedVal::CoreFieldInfo(_) => unreachable!(),
					};
					jthrow!(JADX_RUNTIME_EXCEPTION, "Unexpected field type class: {}", object::class_to_string(cls_name));
				}
			}
			EncodedType::ENCODED_METHOD => {
				// TODO
			}
			EncodedType::ENCODED_ARRAY => {
				code.add_char(b'{' as u16);
				let list: &Vec<EncodedValue> = match value {
					EncodedVal::Array(list) => list,
					_ => panic!("ClassCastException: EncodedValue value is not a java.lang.Iterable"),
				};
				let len = list.len();
				for (i, v) in list.iter().enumerate() {
					self.encode_value(root, code, v);
					if i + 1 < len {
						code.add_string(&JStr::from(", "));
					}
				}
				code.add_char(b'}' as u16);
			}
			EncodedType::ENCODED_ANNOTATION => {
				let a: Shared<dyn IAnnotation> = match value {
					EncodedVal::Annotation(a) => a.clone(),
					_ => panic!("ClassCastException: EncodedValue value is not an IAnnotation"),
				};
				self.format_annotation(root, code, &a);
			}

			_ => {
				jthrow!(
					JADX_RUNTIME_EXCEPTION,
					"Can't decode value: {} ({})",
					encoded_value.get_type().name(),
					encoded_value.to_jstring()
				);
			}
		}
	}

	/// Java `private StringUtils getStringUtils()`: `cls.root().getStringUtils()`.
	fn get_string_utils<'r>(&self, root: &'r RootNode) -> &'r StringUtils {
		ClassNode::root(root, self.cls).get_string_utils()
	}
}
