// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/utils/SmaliUtils.java

//! `public class SmaliUtils` (static utility, no instances).
//!
//! `LOG` (`LoggerFactory.getLogger(SmaliUtils.class)`) → `tracing::error!` with the same text
//! (PORTING.md "External libraries": slf4j → tracing).

use jadx_core::core::utils::utils::get_stack_trace_throwable;
use jadx_input_api::api::plugins::input::data::access_flags;
use jadx_input_api::api::plugins::input::data::access_flags_scope::AccessFlagsScope;
use jadx_input_api::api::plugins::input::data::i_class_data::IClassData;
use jadx_input_api::api::plugins::input::data::i_field_data::IFieldData;
use jadx_input_api::api::plugins::input::data::i_method_data::IMethodData;
use jadx_input_api::api::plugins::input::data::i_seq_consumer::ISeqConsumer;
use jadx_java::java::exceptions::{java_try, throw, EXCEPTION};
use jadx_java::java::{JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::plugins::input::dex::dex_reader::DexReader;
use crate::plugins::input::dex::sections::annotations::annotations_parser::AnnotationsParser;
use crate::plugins::input::dex::sections::dex_class_data::DexClassData;
use crate::plugins::input::dex::sections::section_reader::SectionReader;
use crate::plugins::input::dex::smali::smali_printer;

/// Field consumer for the `.class` listing: fields are not printed (see `get_smali_code`).
struct SkipFields;

impl ISeqConsumer<Shared<dyn IFieldData>> for SkipFields {
	fn accept(&mut self, _t: Shared<dyn IFieldData>) {}
}

/// Method consumer for the `.class` listing: appends each method's `SmaliPrinter` text.
struct PrintMethods<'a> {
	string_writer: &'a mut JStrBuilder,
}

impl ISeqConsumer<Shared<dyn IMethodData>> for PrintMethods<'_> {
	fn accept(&mut self, mth: Shared<dyn IMethodData>) {
		// `smali_printer::print_method` is `DexMethodData.disassembleMethod()`'s body; it is called
		// with the handle directly because `DexClassData.visitMethods` builds its reused
		// `DexMethodData` with `new` (no `this_ref`), so `disassemble_method()` would NPE.
		let code = smali_printer::print_method(mth);
		self.string_writer.append_str("\n");
		self.string_writer.append(&code);
		self.string_writer.append_str("\n");
	}
}

/// `public static String getSmaliCode(byte[] dexBuf, int clsDefOffset)`.
///
/// Java:
/// ```text
/// StringWriter stringWriter = new StringWriter();
/// try {
///     DexBackedDexFile dexFile = new DexBackedDexFile(null, dexBuf);
///     DexBackedClassDef dexBackedClassDef = new DexBackedClassDef(dexFile, clsDefOffset, 0);
///     ClassDefinition classDefinition = new ClassDefinition(new BaksmaliOptions(), dexBackedClassDef);
///     classDefinition.writeTo(new BaksmaliWriter(stringWriter));
/// } catch (Exception e) {
///     LOG.error("Error generating smali", e);
///     stringWriter.append("Error generating smali code: ");
///     stringWriter.append(e.getMessage());
///     stringWriter.append(System.lineSeparator());
///     e.printStackTrace(new PrintWriter(stringWriter, true));
/// }
/// return stringWriter.toString();
/// ```
///
/// DIVERGENCE (PORTING.md "External libraries" baksmali row; DIVERGENCES.md
/// `SmaliUtils.getSmaliCode`): baksmali is replaced by jadx's own `SmaliPrinter` over the
/// dex-input readers. The `try` body reads the class def at `clsDefOffset` from a `DexReader`
/// over `dexBuf` (header at offset 0, as `new DexBackedDexFile(null, dexBuf)`), writes a
/// `.class <flags><type>` line and then every method's `SmaliPrinter.printMethod` text, each
/// preceded and followed by a newline. The catch arm is kept exactly.
pub fn get_smali_code(dex_buf: &[i8], cls_def_offset: i32) -> JStr {
	let mut string_writer = JStrBuilder::new();
	let result = java_try(|| {
		// JAVA: DexBackedDexFile dexFile = new DexBackedDexFile(null, dexBuf);
		let content: Vec<u8> = dex_buf.iter().map(|&b| b as u8).collect();
		let dex_file = DexReader::new(0, JStr::from(""), content, 0);
		// JAVA: DexBackedClassDef dexBackedClassDef = new DexBackedClassDef(dexFile, clsDefOffset, 0);
		let in_ = Shared::new(SectionReader::new_dex_reader_int(&dex_file, cls_def_offset));
		let annotations_parser = {
			let in_ref = in_.get();
			AnnotationsParser::new(in_ref.copy(), in_ref.copy())
		};
		let class_def = DexClassData::new(in_, annotations_parser);
		// JAVA: classDefinition.writeTo(new BaksmaliWriter(stringWriter));
		string_writer.append_str(".class ");
		string_writer.append(&access_flags::format(class_def.get_access_flags(), AccessFlagsScope::CLASS));
		string_writer.append(&class_def.get_type());
		string_writer.append_str("\n");
		class_def.visit_fields_and_methods(
			&mut SkipFields,
			&mut PrintMethods { string_writer: &mut string_writer },
		);
		Ok(())
	});
	if let Err(e) = result {
		// JAVA: catch (Exception e): non-Exception throwables (Errors) propagate.
		if !e.is_instance_of(&EXCEPTION) {
			throw(e);
		}
		let stack_trace = get_stack_trace_throwable(&e);
		tracing::error!("Error generating smali\n{}", stack_trace);
		string_writer.append_str("Error generating smali code: ");
		// JAVA: StringWriter.append(null) appends "null".
		string_writer.append_nullable(e.get_message());
		// JAVA: System.lineSeparator() ("\n" on Linux).
		string_writer.append_str("\n");
		// JAVA: e.printStackTrace(new PrintWriter(stringWriter, true));
		// `Utils.getStackTrace` filtering is a no-op on port throwables (no JVM frames), so this is
		// the unfiltered `printStackTrace` text (frames: DIVERGENCES.md).
		string_writer.append(&stack_trace);
	}
	string_writer.build()
}
