// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/sections/DexMethodData.java


use jadx_java::java::exceptions::NULL_POINTER_EXCEPTION;
use jadx_java::java::{JList, JStr};
use jadx_java::jthrow;
use jadx_java::shared::{AttrRef, Shared, SharedMut, WeakShared};

use jadx_core::api::plugins::utils::utils::add_to_list_collection_t;
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::attributes::types::annotation_method_params_attr;
use jadx_input_api::api::plugins::input::data::i_code_reader::ICodeReader;
use jadx_input_api::api::plugins::input::data::i_method_data::IMethodData;
use jadx_input_api::api::plugins::input::data::i_method_proto::IMethodProto;
use jadx_input_api::api::plugins::input::data::i_method_ref::IMethodRef;

use crate::plugins::input::dex::sections::annotations::annotations_parser::AnnotationsParser;
use crate::plugins::input::dex::sections::dex_annotations_convert;
use crate::plugins::input::dex::sections::dex_code_reader::DexCodeReader;
use crate::plugins::input::dex::sections::dex_method_ref::DexMethodRef;
use crate::plugins::input::dex::smali::smali_printer;

/// Java `public class DexMethodData implements IMethodData` (TYPES.tsv: value scope, identity
/// equality; no `equals`/`hashCode`).
///
/// `annotationsParser`: OWNERSHIP.tsv `Option<AnnotationsParser>`; the constructor takes it as
/// such, but `getAttributes()` (a `&self` trait method) reads through it with the state-mutating
/// `readAnnotationList`, so it is held behind a `Shared` handle (same as `DexFieldData`).
///
/// `methodRef` / `codeReader`: OWNERSHIP.tsv `Option<DexMethodRef>` / `Option<DexCodeReader>`.
/// Java returns the same object from the getters (identity interfaces `IMethodRef` /
/// `ICodeReader`, whose trait getters return `Shared<dyn ..>`), so they are held as `Shared`
/// handles; the setters take the owned value and wrap it.
///
/// `this_ref`: PORTING resolved question 13a/e. `disassembleMethod()` passes `this` to
/// `SmaliPrinter.printMethod`, so the object keeps a weak handle to itself, set when built with
/// `new_shared` (`Shared::new_cyclic`). `None` only for objects built by value with `new`.
pub struct DexMethodData {
	// JAVA: this
	this_ref: Option<WeakShared<DexMethodData>>,

	annotations_parser: Option<Shared<AnnotationsParser>>,

	method_ref: Option<Shared<DexMethodRef>>,

	access_flags: i32,
	annotations_offset: i32,
	param_annotations_offset: i32,

	code_reader: Option<Shared<DexCodeReader>>,
}

impl DexMethodData {
	/// Java `public DexMethodData(@Nullable AnnotationsParser annotationsParser)`.
	pub fn new(annotations_parser: Option<AnnotationsParser>) -> DexMethodData {
		DexMethodData {
			this_ref: None,
			annotations_parser: annotations_parser.map(Shared::new),
			method_ref: None,
			access_flags: 0,
			annotations_offset: 0,
			param_annotations_offset: 0,
			code_reader: None,
		}
	}

	/// Java `public DexMethodData(@Nullable AnnotationsParser annotationsParser)`, built as a
	/// `Shared` that knows its own handle (needed by `disassembleMethod()` → `printMethod(this)`).
	pub fn new_shared(annotations_parser: Option<AnnotationsParser>) -> Shared<DexMethodData> {
		Shared::new_cyclic(|this| {
			let mut data = DexMethodData::new(annotations_parser);
			data.this_ref = Some(this.clone());
			data
		})
	}

	/// Java `public DexMethodRef getMethodRef()` with the concrete return type, for callers that
	/// mutate the shared ref in place (`DexClassData.readMethods`: `reset()` + `initMethodRef`).
	/// `None` where Java's field is still `null`.
	pub fn get_method_ref_mut(&self) -> Option<SharedMut<'_, DexMethodRef>> {
		self.method_ref.as_ref().map(|r| r.get())
	}

	/// Java `public void setMethodRef(DexMethodRef methodRef)`.
	pub fn set_method_ref(&mut self, method_ref: DexMethodRef) {
		self.method_ref = Some(Shared::new(method_ref));
	}

	/// Java `public void setAccessFlags(int accessFlags)`.
	pub fn set_access_flags(&mut self, access_flags: i32) {
		self.access_flags = access_flags;
	}

	/// Java `public void setCodeReader(@Nullable DexCodeReader codeReader)`.
	pub fn set_code_reader(&mut self, code_reader: Option<DexCodeReader>) {
		self.code_reader = code_reader.map(Shared::new);
	}

	/// Java `public void setAnnotationsOffset(int annotationsOffset)`.
	pub fn set_annotations_offset(&mut self, annotations_offset: i32) {
		self.annotations_offset = annotations_offset;
	}

	/// Java `public void setParamAnnotationsOffset(int paramAnnotationsOffset)`.
	pub fn set_param_annotations_offset(&mut self, param_annotations_offset: i32) {
		self.param_annotations_offset = param_annotations_offset;
	}

	/// Java `private List<IAnnotation> getAnnotations()`.
	fn get_annotations(&self) -> JList<Shared<dyn IAnnotation>> {
		self.get_annotations_parser().get().read_annotation_list(self.annotations_offset)
	}

	/// Java `private List<List<IAnnotation>> getParamsAnnotations()`.
	fn get_params_annotations(&self) -> JList<JList<Shared<dyn IAnnotation>>> {
		self.get_annotations_parser().get().read_annotation_ref_list(self.param_annotations_offset)
	}

	/// Java `private AnnotationsParser getAnnotationsParser()`.
	fn get_annotations_parser(&self) -> &Shared<AnnotationsParser> {
		match &self.annotations_parser {
			None => jthrow!(NULL_POINTER_EXCEPTION, "Annotation parser not initialized"),
			Some(parser) => parser,
		}
	}

	/// Java `public String toString()`: `return getMethodRef().toString();`.
	pub fn to_jstring(&self) -> JStr {
		self.method_ref
			.as_ref()
			.expect("NullPointerException: DexMethodData.methodRef is null")
			.get()
			.to_jstring()
	}
}

impl IMethodData for DexMethodData {
	/// Java `public DexMethodRef getMethodRef()`. Panics where Java would return `null`
	/// (`DexClassData` sets it before handing the object out).
	fn get_method_ref(&self) -> Shared<dyn IMethodRef> {
		self.method_ref
			.clone()
			.expect("NullPointerException: DexMethodData.methodRef is null")
			.upcast(|a| a as _)
	}

	/// Java `public int getAccessFlags()`.
	fn get_access_flags(&self) -> i32 {
		self.access_flags
	}

	/// Java `public @Nullable ICodeReader getCodeReader()`.
	fn get_code_reader(&self) -> Option<Shared<dyn ICodeReader>> {
		self.code_reader.clone().map(|r| r.upcast(|a| a as _))
	}

	/// Java `public String disassembleMethod()`: `return SmaliPrinter.printMethod(this);`.
	fn disassemble_method(&self) -> JStr {
		// JAVA: `this` (resolved question 13a); the caller reaches this `&self` method through
		// `get_ref()`, and `printMethod` re-enters through shared guards (13e).
		let this: Shared<dyn IMethodData> = self
			.this_ref
			.as_ref()
			.expect("NPE: DexMethodData.disassembleMethod: object not built with new_shared")
			.upgrade()
			.upcast(|a| a as _);
		smali_printer::print_method(this)
	}

	/// Java `public List<IJadxAttribute> getAttributes()`.
	fn get_attributes(&self) -> JList<AttrRef<dyn IJadxAttribute>> {
		let mut list: JList<AttrRef<dyn IJadxAttribute>> = JList::new();
		dex_annotations_convert::for_method(&mut list, &self.get_annotations());
		let params_annotations: Vec<Vec<Shared<dyn IAnnotation>>> = self
			.get_params_annotations()
			.into_iter()
			.map(|l| l.into_iter().collect())
			.collect();
		add_to_list_collection_t(
			&mut list,
			annotation_method_params_attr::pack(&params_annotations).map(|a| a.upcast(|a| a as _)),
		);
		list
	}
}
