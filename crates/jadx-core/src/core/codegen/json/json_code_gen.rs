// Ported from jadx-core/src/main/java/jadx/core/codegen/json/JsonCodeGen.java

//! Java `public class JsonCodeGen`: builds the JSON output of one top-level class.
//!
//! Fields: Java keeps `cls`, `args` (`root.getArgs()`) and `root`. `args` and `root` are
//! reachable from the `cx` every method receives (`cx.root`, `cx.root.get_args()`, the same
//! objects Java stored), so only the class ID is stored; holding a borrow of the root here would
//! conflict with the `&mut Ctx` codegen needs.
//!
//! Code writers are `Shared<dyn ICodeWriter>` handles (ICodeWriter is an identity value type, and
//! `RootNode::make_code_writer` returns one); helpers that take `&mut dyn ICodeWriter` get the
//! guard's target for the duration of that one statement only; reads use `get_ref()`.
//!
//! `GSON.toJson(jsonCls)` walks the `JsonClass` tree through `java::lang::reflect::Reflect`; the
//! field-order contract that impl follows is documented in `cls/json_class.rs`,
//! `cls/json_method.rs`, `cls/json_code_line.rs` and `cls/json_node.rs`.

use std::any::Any;
use std::sync::LazyLock;

use crate::api::i_code_writer::ICodeWriter;
use crate::api::impl_::annotated_code_writer::AnnotatedCodeWriter;
use crate::api::impl_::simple_code_writer::SimpleCodeWriter;
use crate::api::metadata::annotations::insn_code_offset::InsnCodeOffset;
use crate::core::codegen::class_gen::ClassGen;
use crate::core::codegen::json::cls::json_class::JsonClass;
use crate::core::codegen::json::cls::json_code_line::JsonCodeLine;
use crate::core::codegen::json::cls::json_field::JsonField;
use crate::core::codegen::json::cls::json_method::JsonMethod;
use crate::core::codegen::json::cls::json_node::JsonNode;
use crate::core::codegen::method_gen::MethodGen;
use crate::core::codegen::utils::code_gen_utils;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::exceptions::jadx_runtime_exception;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, ClassInfoId, FieldId, MethodId, Shared};
use crate::java::exceptions::{java_try, throw, EXCEPTION};
use crate::java::ext::gson::{FieldNamingPolicy, Gson, GsonBuilder, Strictness};
use crate::java::fmt::long_to_hex_string;
use crate::java::{JList, JStr, JStrBuilder};

/// Java `private static final Gson GSON = GsonUtils.defaultGsonBuilder()
///     .setFieldNamingPolicy(FieldNamingPolicy.LOWER_CASE_WITH_DASHES).disableHtmlEscaping().create();`
///
/// JAVA: `GsonUtils.defaultGsonBuilder()` is not declared in `gson_utils.rs` yet (requested); its
/// Java body (`new GsonBuilder().disableJdkUnsafe().disableInnerClassSerialization()
/// .setStrictness(Strictness.STRICT).setPrettyPrinting()`) is expanded inline here, same order.
static GSON: LazyLock<Gson> = LazyLock::new(|| {
	GsonBuilder::new()
		.disable_jdk_unsafe()
		.disable_inner_class_serialization()
		.set_strictness(Strictness::STRICT)
		.set_pretty_printing()
		.set_field_naming_policy(FieldNamingPolicy::LOWER_CASE_WITH_DASHES)
		.disable_html_escaping()
		.create()
});

/// Java `public class JsonCodeGen`.
pub struct JsonCodeGen {
	/// Java `private final ClassNode cls;`
	cls: ClassId,
	// JAVA: `private final JadxArgs args;` -> `cx.root.get_args()` at each use (same object).
	// JAVA: `private final RootNode root;` -> `cx.root` at each use (same object).
}

impl JsonCodeGen {
	/// Java `public JsonCodeGen(ClassNode cls)`.
	///
	/// JAVA: `this.root = cls.root(); this.args = root.getArgs();` — both are read from `cx` later.
	pub fn new(_root: &RootNode, cls: ClassId) -> JsonCodeGen {
		JsonCodeGen { cls }
	}

	/// Java `public String process()`.
	pub fn process(&self, cx: &mut Ctx<'_>) -> JStr {
		let json_cls = self.process_cls(cx, self.cls, None);
		GSON.to_json(&json_cls)
	}

	/// Java `private JsonClass processCls(ClassNode cls, @Nullable ClassGen parentCodeGen)`.
	fn process_cls(&self, cx: &mut Ctx<'_>, cls: ClassId, parent_code_gen: Option<&ClassGen<'_>>) -> JsonNode {
		let class_gen: ClassGen<'_>;
		match parent_code_gen {
			None => {
				class_gen = ClassGen::new_class_node_jadx_args(cls, &cx.root.get_args());
			}
			Some(parent_code_gen) => {
				class_gen = ClassGen::new_class_node_class_gen(cls, parent_code_gen);
			}
		}
		let class_info: ClassInfoId = ClassNode::get_class_info(cx.root, cls);

		let mut json_cls = JsonClass::new();
		JsonClass::set_pkg(&mut json_cls, ClassInfo::get_alias_pkg(cx.root, class_info));
		JsonClass::set_dex(&mut json_cls, ClassNode::get_input_file_name(cx.root, cls));
		json_cls.set_name(Some(ClassInfo::get_full_name(cx.root, class_info)));
		if ClassInfo::has_alias(cx.root, class_info) {
			json_cls.set_alias(Some(ClassInfo::get_alias_full_name(cx.root, class_info)));
		}
		JsonClass::set_type(&mut json_cls, Some(self.get_class_type_str(cx, cls)));
		json_cls.set_access_flags(ClassNode::get_access_flags(cx.root, cls).raw_value());
		let super_class: Option<ArgType> = ClassNode::get_super_class(cx.root, cls);
		if let Some(super_class) = super_class {
			if !(super_class == *arg_type::OBJECT)
				&& !cx.root.arenas.classes[cls].contains_a_flag(AFlag::REMOVE_SUPER_CLASS)
			{
				let alias = self.get_type_alias(cx, &class_gen, &super_class);
				JsonClass::set_super_class(&mut json_cls, Some(alias));
			}
		}
		if !ClassNode::get_interfaces(cx.root, cls).is_empty() {
			// The live list is not modified by `getTypeAlias`; a copy of the handles avoids holding
			// a borrow of `cx.root` across the `&mut Ctx` calls in the mapping function.
			let interfaces: Vec<ArgType> = ClassNode::get_interfaces(cx.root, cls).to_vec();
			let mapped: JList<JStr> =
				utils::collection_map(&interfaces, |cls_type| self.get_type_alias(cx, &class_gen, cls_type));
			JsonClass::set_interfaces(&mut json_cls, Some(mapped.into_items()));
		}

		let cw: Shared<dyn ICodeWriter> =
			Shared::new(SimpleCodeWriter::new_jadx_args(&cx.root.get_args())).upcast(|a| a as _);
		{
			let root: &RootNode = &*cx.root;
			code_gen_utils::add_errors_and_comments(
				root,
				&mut *cw.get(),
				&root.arenas.classes[cls].notification_attr_node,
			);
		}
		class_gen.add_class_declaration(cx.root, &mut *cw.get());
		let declaration = cw.get_ref().get_code_str();
		json_cls.set_declaration(Some(declaration));

		self.add_fields(cx, cls, &mut json_cls, &class_gen);
		self.add_methods(cx, cls, &mut json_cls, &class_gen);
		self.add_inner_classes(cx, cls, &mut json_cls, &class_gen);

		if !ClassInfo::is_inner(cx.root, ClassNode::get_class_info(cx.root, cls)) {
			// JAVA: `Utils.collectionMap(classGen.getImports(), ClassInfo::getAliasFullName)` over
			// a `Set<ClassInfo>` (HashSet): mapped in the set's iteration order, then sorted below,
			// so the iteration order does not reach the output.
			let root: &RootNode = &*cx.root;
			// The `RefCell` borrow ends with this statement (nothing here calls `add_import`).
			let mut imports: Vec<JStr> = class_gen
				.get_imports()
				.borrow()
				.iter()
				.map(|class_info| ClassInfo::get_alias_full_name(root, *class_info))
				.collect();
			// JAVA: Collections.sort(imports) — String.compareTo, stable sort.
			imports.sort_by(|a: &JStr, b: &JStr| a.java_cmp(b));
			JsonClass::set_imports(&mut json_cls, Some(imports));
		}
		json_cls
	}

	/// Java `private void addInnerClasses(ClassNode cls, JsonClass jsonCls, ClassGen classGen)`.
	fn add_inner_classes(&self, cx: &mut Ctx<'_>, cls: ClassId, json_cls: &mut JsonNode, class_gen: &ClassGen<'_>) {
		// The live list is not modified while generating code; a copy of the IDs avoids holding a
		// borrow of `cx.root` across the `&mut Ctx` calls below.
		let inner_classes: Vec<ClassId> = ClassNode::get_inner_classes(cx.root, cls).to_vec();
		if inner_classes.is_empty() {
			return;
		}
		JsonClass::set_inner_classes(json_cls, Some(Vec::with_capacity(inner_classes.len())));
		for &inner_cls in inner_classes.iter() {
			if cx.root.arenas.classes[inner_cls].contains_a_flag(AFlag::DONT_GENERATE) {
				continue;
			}
			let inner_json_cls = self.process_cls(cx, inner_cls, Some(class_gen));
			JsonClass::get_inner_classes_mut(json_cls)
				.expect("NPE: JsonCodeGen.java:116: jsonCls.getInnerClasses()")
				.push(inner_json_cls);
		}
	}

	/// Java `private void addFields(ClassNode cls, JsonClass jsonCls, ClassGen classGen)`.
	fn add_fields(&self, cx: &mut Ctx<'_>, cls: ClassId, json_cls: &mut JsonNode, class_gen: &ClassGen<'_>) {
		JsonClass::set_fields(json_cls, Some(Vec::new()));
		// Copy of the live list's IDs: `addField` does not modify it.
		let fields: Vec<FieldId> = ClassNode::get_fields(cx.root, cls).to_vec();
		for &field in fields.iter() {
			if cx.root.arenas.fields[field].contains_a_flag(AFlag::DONT_GENERATE) {
				continue;
			}
			let mut json_field = JsonField::new();
			json_field.set_name(Some(FieldNode::get_name(cx.root, field)));
			if FieldInfo::has_alias(cx.root, FieldNode::get_field_info(cx.root, field)) {
				json_field.set_alias(Some(FieldNode::get_alias(cx.root, field)));
			}

			let cw: Shared<dyn ICodeWriter> =
				Shared::new(SimpleCodeWriter::new_jadx_args(&cx.root.get_args())).upcast(|a| a as _);
			class_gen.add_field(cx, &cw, field);
			let declaration = cw.get_ref().get_code_str();
			json_field.set_declaration(Some(declaration));
			json_field.set_access_flags(FieldNode::get_access_flags(cx.root, field).raw_value());
			JsonClass::get_fields_mut(json_cls).expect("NPE: JsonCodeGen.java:136: jsonCls.getFields()").push(json_field);
		}
	}

	/// Java `private void addMethods(ClassNode cls, JsonClass jsonCls, ClassGen classGen)`.
	fn add_methods(&self, cx: &mut Ctx<'_>, cls: ClassId, json_cls: &mut JsonNode, class_gen: &ClassGen<'_>) {
		JsonClass::set_methods(json_cls, Some(Vec::new()));
		// Copy of the live list's IDs: codegen does not modify it.
		let methods: Vec<MethodId> = ClassNode::get_methods(cx.root, cls).to_vec();
		for &mth in methods.iter() {
			if cx.root.arenas.methods[mth].contains_a_flag(AFlag::DONT_GENERATE) {
				continue;
			}
			// MethodGen / InsnGen read the method body through `cx.body()` (as in
			// ClassGen.addMethodCode).
			let mut mcx = cx.for_mth(mth);
			let cx = &mut mcx;
			let mut json_mth = JsonMethod::new();
			json_mth.set_name(Some(MethodNode::get_name(cx.root, mth)));
			let method_info = MethodNode::get_method_info(cx.root, mth);
			if MethodInfo::has_alias(cx.root, method_info) {
				json_mth.set_alias(Some(MethodNode::get_alias(cx.root, mth)));
			}
			JsonMethod::set_signature(&mut json_mth, Some(MethodInfo::get_short_id(cx.root, method_info)));
			let return_type: ArgType = MethodNode::get_return_type(cx.root, mth);
			let return_type_alias = self.get_type_alias(cx, class_gen, &return_type);
			JsonMethod::set_return_type(&mut json_mth, Some(return_type_alias));
			// Copy of the argument type handles: `getTypeAlias` does not modify them.
			let argument_types: Vec<ArgType> = MethodInfo::get_arguments_types(cx.root, method_info).to_vec();
			let arguments: JList<JStr> =
				utils::collection_map(&argument_types, |cls_type| self.get_type_alias(cx, class_gen, cls_type));
			JsonMethod::set_arguments(&mut json_mth, Some(arguments.into_items()));

			let mut mth_gen = MethodGen::new(cx.root, class_gen, mth);
			let cw: Shared<dyn ICodeWriter> =
				Shared::new(AnnotatedCodeWriter::new(&cx.root.get_args())).upcast(|a| a as _);
			mth_gen.add_definition(cx, &cw);
			let declaration = cw.get_ref().get_code_str();
			json_mth.set_declaration(Some(declaration));
			json_mth.set_access_flags(MethodNode::get_access_flags(cx.root, mth).raw_value());
			let lines = self.fill_mth_code(cx, mth, &mth_gen);
			JsonMethod::set_lines(&mut json_mth, Some(lines));
			let mut offset = JStrBuilder::new();
			offset.append_str("0x");
			offset.append_str(&long_to_hex_string(MethodNode::get_method_code_offset(cx.root, mth)));
			JsonMethod::set_offset(&mut json_mth, Some(offset.build()));
			JsonClass::get_methods_mut(json_cls).expect("NPE: JsonCodeGen.java:162: jsonCls.getMethods()").push(json_mth);
		}
	}

	/// Java `private List<JsonCodeLine> fillMthCode(MethodNode mth, MethodGen mthGen)`.
	///
	/// Java returns `Collections.emptyList()` for the empty cases; the value is only stored in
	/// `JsonMethod.lines` and serialized (as `[]`), never mutated, so an empty `Vec` is equivalent.
	fn fill_mth_code(&self, cx: &mut Ctx<'_>, mth: MethodId, mth_gen: &MethodGen<'_>) -> Vec<JsonCodeLine> {
		if MethodNode::is_no_code(cx.root, mth) {
			return Vec::new();
		}

		let cw: Shared<dyn ICodeWriter> = MethodNode::root(cx.root, mth).make_code_writer();
		match java_try(|| mth_gen.add_instructions(cx, &cw)) {
			Ok(()) => {}
			// JAVA: catch (Exception e) — Errors are not caught and propagate unchanged
			Err(e) if e.is_instance_of(&EXCEPTION) => throw(jadx_runtime_exception::new_string_throwable(
				Some(JStr::from("Method generation error")),
				Some(e),
			)),
			Err(e) => throw(e),
		}
		let code = cw.get().finish();
		let code_str: JStr = code.get_ref().get_code_str();
		if code_str.is_empty() {
			return Vec::new();
		}

		let new_line_str: JStr = cx.root.get_args().get_code_new_line_str().clone();
		let lines: Vec<JStr> = code_str.split(&new_line_str);
		// JAVA: `lineMapping` and `metadata` are the same `ICodeMetadata` object; one handle is
		// taken and its guard is held only while reading it (no calls back into it).
		let metadata = code.get_ref().get_code_metadata();
		let mth_code_offset: i64 = MethodNode::get_method_code_offset(cx.root, mth).wrapping_add(16);

		let lines_count: i32 = lines.len() as i32;
		let mut code_lines: Vec<JsonCodeLine> = Vec::with_capacity(lines_count as usize);
		let mut line_start_pos: i32 = 0;
		let new_line_len: i32 = new_line_str.len_utf16() as i32;
		for i in 0..lines_count {
			let code_line: &JStr = &lines[i as usize];
			let line: i32 = i.wrapping_add(2);
			let mut json_code_line = JsonCodeLine::new();
			json_code_line.set_code(code_line.clone());
			let source_line: Option<i32> = metadata.get_ref().get_line_mapping().get(&line).copied();
			json_code_line.set_source_line(source_line);
			let obj = metadata.get_ref().get_at(line_start_pos);
			if let Some(obj) = obj {
				if let Some(insn_offset) = obj.downcast::<InsnCodeOffset>(|a| a as &dyn Any) {
					let offset: i64 = insn_offset.get_ref().get_offset() as i64;
					let mut offset_str = JStrBuilder::new();
					offset_str.append_str("0x");
					offset_str.append_str(&long_to_hex_string(mth_code_offset.wrapping_add(offset.wrapping_mul(2))));
					json_code_line.set_offset(offset_str.build());
				}
			}
			code_lines.push(json_code_line);
			line_start_pos = line_start_pos.wrapping_add((code_line.len_utf16() as i32).wrapping_add(new_line_len));
		}
		code_lines
	}

	/// Java `private String getTypeAlias(ClassGen classGen, ArgType clsType)`.
	fn get_type_alias(&self, cx: &mut Ctx<'_>, class_gen: &ClassGen<'_>, cls_type: &ArgType) -> JStr {
		let code: Shared<dyn ICodeWriter> =
			Shared::new(SimpleCodeWriter::new_jadx_args(&cx.root.get_args())).upcast(|a| a as _);
		class_gen.use_type(cx.root, &mut *code.get(), cls_type);
		let code_str = code.get_ref().get_code_str();
		code_str
	}

	/// Java `private String getClassTypeStr(ClassNode cls)`.
	fn get_class_type_str(&self, cx: &Ctx<'_>, cls: ClassId) -> JStr {
		if ClassNode::is_enum(cx.root, cls) {
			return JStr::from("enum");
		}
		if ClassNode::get_access_flags(cx.root, cls).is_interface() {
			return JStr::from("interface");
		}
		JStr::from("class")
	}
}
