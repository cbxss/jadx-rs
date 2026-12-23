// Ported from jadx-core/src/main/java/jadx/api/ResourcesLoader.java

// NOTE: this file uses these `crate::java::io` JDK shims:
// - `File`: `new_string(&JStr)` (`new File(String)`), `is_directory()`, `get_absolute_path() -> JStr`,
//   `length() -> i64`
// - `trait InputStream { fn close(&mut self) -> JResult<()>; .. }`
// - `FileInputStream::new(&File) -> JResult<FileInputStream>` (an `InputStream`)
// - `BufferedInputStream::new(Box<dyn InputStream>) -> BufferedInputStream` (an `InputStream`)
// - `ByteArrayOutputStream::new()`, `new_int(i32)`, `to_byte_array() -> Box<[i8]>`,
//   `to_string_charset(Charset) -> JStr`, `close() -> JResult<()>` (an `OutputStream`)
// - `Charset::UTF_8` (`StandardCharsets.UTF_8`)
//
// NOTE (cross-file, phase 4): `decompiler` is the back-reference created in the owner's
// constructor (`new ResourcesLoader(this)`), so it is a `WeakShared<JadxDecompiler>` (resolved
// question 13b). Java only calls this loader from inside `JadxDecompiler` (under its guard), so the
// decompiler state the load path needs arrives borrowed in `ResourcesLoadCx` (resolved question
// 13e), split from the decompiler's own fields by the caller.

use jadx_zip::zip::i_zip_entry::IZipEntry;
use jadx_zip::zip::zip_reader::ZipReader;

use crate::api::i_code_info::ICodeInfo;
use crate::api::i_code_writer::ICodeWriter;
use crate::api::impl_::simple_code_info::SimpleCodeInfo;
use crate::api::jadx_args::JadxArgs;
use crate::api::jadx_decompiler::JadxDecompiler;
use crate::api::plugins::custom_resources_loader::CustomResourcesLoader;
use crate::api::plugins::resources::i_res_container_factory::IResContainerFactory;
use crate::api::plugins::resources::i_res_table_parser_provider::IResTableParserProvider;
use crate::api::plugins::resources::i_resources_loader::IResourcesLoader;
use crate::api::resource_file::{
	create_resource_file_jadx_decompiler_file_resource_type, create_resource_file_jadx_decompiler_string_resource_type,
	ResourceFile,
};
use crate::api::resource_type::ResourceType;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::android::res9patch_stream_decoder::Res9patchStreamDecoder;
use crate::core::utils::exceptions::jadx_exception::{self, JADX_EXCEPTION};
use crate::core::utils::exceptions::jadx_runtime_exception;
use crate::core::utils::files::file_utils::{self, copy_stream, READ_BUFFER_SIZE};
use crate::core::utils::utils;
use crate::core::xmlgen::binary_xml_parser::BinaryXMLParser;
use crate::core::xmlgen::i_res_table_parser::IResTableParser;
use crate::core::xmlgen::res_container::{self, ResContainer};
use crate::core::xmlgen::res_table_binary_parser_provider::ResTableBinaryParserProvider;
use crate::ir::shared::WeakShared;
use crate::ir::Shared;
use crate::java::exceptions::{java_try, throw, EXCEPTION, ILLEGAL_ARGUMENT_EXCEPTION, RUNTIME_EXCEPTION};
use crate::java::io::{
	BufferedInputStream, ByteArrayInputStream, ByteArrayOutputStream, Charset, Closeable, File, FileInputStream, InputStream,
};
use crate::java::object::object_to_string;
use crate::java::{JList, JResult, JStr, JStrBuilder, JavaThrowable};

// TODO: move to core package
/// Java `public final class ResourcesLoader implements IResourcesLoader`.
/// TYPES.tsv: value scope, identity equality (no `PartialEq`).
pub struct ResourcesLoader {
	/// Java `private final JadxDecompiler decompiler`.
	// JAVA: this — back-reference created in `JadxDecompiler`'s constructor (rule 13b).
	decompiler: WeakShared<JadxDecompiler>,
	/// Java `private final List<IResTableParserProvider> resTableParserProviders = new ArrayList<>()`.
	/// Elements are `Shared<dyn ..>` handles (`IResourcesLoader::add_res_table_parser_provider`).
	res_table_parser_providers: JList<Shared<dyn IResTableParserProvider>>,
	/// Java `private final List<IResContainerFactory> resContainerFactories = new ArrayList<>()`.
	res_container_factories: JList<Shared<dyn IResContainerFactory>>,
	/// Java `private BinaryXMLParser binaryXmlParser` (lazily created).
	binary_xml_parser: Option<BinaryXMLParser<'static>>,
}

/// `JadxDecompiler` state the load path reads while the decompiler's guard is held (rule 13e):
/// Java's `decompiler.getArgs()`, `getZipReader()`, `addCloseable(..)`, `getCustomResourcesLoaders()`.
pub struct ResourcesLoadCx<'a> {
	pub args: &'a JadxArgs,
	pub zip_reader: &'a ZipReader,
	pub closeable_list: &'a mut JList<Box<dyn Closeable>>,
	/// Java `decompiler.getCustomResourcesLoaders()` — the decompiler's `Shared` list handle, read
	/// through short guards so a loader that registers more loaders does not conflict.
	pub custom_resources_loaders: &'a Shared<JList<Shared<dyn CustomResourcesLoader>>>,
}

impl ResourcesLoader {
	/// Java package-private `ResourcesLoader(JadxDecompiler decompiler)`.
	/// Called inside `JadxDecompiler`'s `Shared::new_cyclic` closure: the handle is stored, never
	/// upgraded here.
	pub(crate) fn new(decompiler: WeakShared<JadxDecompiler>) -> ResourcesLoader {
		let mut this = ResourcesLoader {
			decompiler,
			res_table_parser_providers: JList::new(),
			res_container_factories: JList::new(),
			binary_xml_parser: None,
		};
		this.res_table_parser_providers.add(Shared::new(ResTableBinaryParserProvider::new()).upcast(|a| a as _));
		this
	}

	/// Java package-private `List<ResourceFile> load(RootNode root)`.
	pub(crate) fn load(&self, cx: &mut ResourcesLoadCx<'_>, root: &mut RootNode) -> JList<ResourceFile> {
		self.init(root);
		let input_files: &JList<File> = cx.args.get_input_files();
		let input_files: Vec<File> = input_files.to_vec();
		let mut list: JList<ResourceFile> = JList::with_capacity(input_files.len());
		for file in &input_files {
			self.load_file(cx, &mut list, file);
		}
		list
	}

	/// Java `private void init(RootNode root)`.
	fn init(&self, root: &mut RootNode) {
		for res_table_parser_provider in self.res_table_parser_providers.iter() {
			let r = java_try(|| {
				res_table_parser_provider.get().init(root);
				Ok(())
			});
			match r {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					// JAVA: cause not attached
					let mut msg = JStrBuilder::new();
					msg.append_str("Failed to init res table provider: ")
						.append(&object_to_string(&*res_table_parser_provider.get_ref()));
					throw(jadx_runtime_exception::new_string(Some(msg.build())));
				}
				Err(e) => throw(e),
			}
		}
		for res_container_factory in self.res_container_factories.iter() {
			let r = java_try(|| {
				res_container_factory.get().init(root);
				Ok(())
			});
			match r {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					// JAVA: cause not attached
					let mut msg = JStrBuilder::new();
					msg.append_str("Failed to init res container factory: ")
						.append(&object_to_string(&*res_container_factory.get_ref()));
					throw(jadx_runtime_exception::new_string(Some(msg.build())));
				}
				Err(e) => throw(e),
			}
		}
	}
}

/// Java `public interface ResourceDecoder<T> { T decode(long size, InputStream is) throws IOException; }`.
/// Java callers pass lambdas, so every `FnMut(i64, &mut dyn InputStream) -> JResult<T>` implements it.
pub trait ResourceDecoder<T> {
	fn decode(&mut self, size: i64, is: &mut dyn InputStream) -> JResult<T>;
}

impl<T, F> ResourceDecoder<T> for F
where
	F: FnMut(i64, &mut dyn InputStream) -> JResult<T>,
{
	fn decode(&mut self, size: i64, is: &mut dyn InputStream) -> JResult<T> {
		self(size, is)
	}
}

impl IResourcesLoader for ResourcesLoader {
	/// Java `public void addResContainerFactory(IResContainerFactory resContainerFactory)`.
	fn add_res_container_factory(&mut self, res_container_factory: Shared<dyn IResContainerFactory>) {
		self.res_container_factories.add(res_container_factory);
	}

	/// Java `public void addResTableParserProvider(IResTableParserProvider resTableParserProvider)`.
	fn add_res_table_parser_provider(&mut self, res_table_parser_provider: Shared<dyn IResTableParserProvider>) {
		self.res_table_parser_providers.add(res_table_parser_provider);
	}
}

/// Java `public static <T> T decodeStream(ResourceFile rf, ResourceDecoder<T> decoder) throws JadxException`.
pub fn decode_stream<T>(rf: &ResourceFile, mut decoder: impl ResourceDecoder<T>) -> JResult<T> {
	let result = java_try(|| -> JResult<T> {
		let zip_entry = rf.get_zip_entry();
		if let Some(zip_entry) = zip_entry {
			// try (InputStream inputStream = zipEntry.getInputStream())
			let mut input_stream: Box<dyn InputStream> = zip_entry.get().get_input_stream();
			let r = java_try(|| {
				let size = zip_entry.get().get_uncompressed_size();
				decoder.decode(size, &mut *input_stream)
			});
			let c = input_stream.close();
			match r {
				Ok(v) => {
					c?;
					Ok(v)
				}
				// JAVA: an exception from close() is suppressed into the primary one
				Err(e) => Err(e),
			}
		} else {
			let file = File::new_string(rf.get_original_name());
			// try (InputStream inputStream = new BufferedInputStream(new FileInputStream(file)))
			let file_input_stream: Box<dyn InputStream> = Box::new(FileInputStream::new(&file)?);
			let mut input_stream = BufferedInputStream::new(file_input_stream);
			let r = java_try(|| decoder.decode(file.length(), &mut input_stream));
			let c = input_stream.close();
			match r {
				Ok(v) => {
					c?;
					Ok(v)
				}
				// JAVA: an exception from close() is suppressed into the primary one
				Err(e) => Err(e),
			}
		}
	});
	match result {
		Ok(v) => Ok(v),
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			let mut msg = JStrBuilder::new();
			msg.append_str("Error decode: ").append(rf.get_original_name());
			Err(jadx_exception::new_string_throwable(msg.build(), e))
		}
		Err(e) => e.rethrow(),
	}
}

/// Java package-private `static ResContainer loadContent(JadxDecompiler jadxRef, ResourceFile rf)`.
/// `jadxRef.getResourcesLoader()` and `jadxRef.getRoot()` arrive borrowed (rule 13e): Java reaches
/// this from code running under the decompiler's guard (`ResourcesSaver` via `ResourceFile.loadContent`).
pub(crate) fn load_content_jadx_decompiler_resource_file(
	res_loader: &mut ResourcesLoader,
	root: &mut RootNode,
	rf: &ResourceFile,
) -> ResContainer {
	let result = decode_stream(rf, |_size: i64, is: &mut dyn InputStream| -> JResult<ResContainer> {
		res_loader.load_content_resource_file_input_stream(root, rf, is)
	});
	match result {
		Ok(container) => container,
		Err(e) if e.is_instance_of(&JADX_EXCEPTION) => {
			tracing::error!(error = %e, "Decode error");
			let cw: Shared<dyn ICodeWriter> = root.make_code_writer();
			let lower: JStr = rf.get_type().to_jstring().to_lower_case();
			{
				let mut w = cw.get();
				w.add_string(&JStr::from("Error decode ")).add_string(&lower);
				// JAVA: Utils.appendStackTrace(cw, e.getCause()) returns early for a null cause.
				if let Some(cause) = e.cause.as_deref() {
					utils::append_stack_trace(&mut *w, cause);
				}
			}
			let info: Shared<dyn ICodeInfo> = cw.get().finish();
			res_container::text_resource(rf.get_deobf_name().clone(), info)
		}
		Err(e) => throw(e),
	}
}

impl ResourcesLoader {
	/// Java `private ResContainer loadContent(ResourceFile resFile, InputStream inputStream) throws IOException`.
	/// `root` is a parameter (root-scope calling convention): the table parser and the XML parser
	/// read it, and Java reaches it through `decompiler.getRoot()`.
	fn load_content_resource_file_input_stream(
		&mut self,
		root: &mut RootNode,
		res_file: &ResourceFile,
		input_stream: &mut dyn InputStream,
	) -> JResult<ResContainer> {
		for custom_factory in self.res_container_factories.iter() {
			let res_container: Option<ResContainer> = custom_factory.get().create(root, res_file, input_stream)?;
			if let Some(res_container) = res_container {
				return Ok(res_container);
			}
		}
		match res_file.get_type() {
			ResourceType::MANIFEST | ResourceType::XML => {
				// Cached parser is taken out for the parse (its lifetime narrows to the stream) and
				// detached back to <'static> for the cache afterwards.
				let mut p: BinaryXMLParser<'_> = self.load_binary_xml_parser(root);
				// JAVA: the one parser is also reused after a file that failed, with the state it was
				// left in (`namespaceDepth`, `isLastEnd`, ..), so keep it when `parse` unwinds too.
				let r = java_try(|| p.parse(root, input_stream));
				self.binary_xml_parser = Some(p.detach());
				let content: Shared<dyn ICodeInfo> = match r {
					Ok(content) => content,
					Err(e) => return e.rethrow(),
				};
				Ok(res_container::text_resource(res_file.get_deobf_name().clone(), content))
			}

			ResourceType::ARSC => {
				let parser = self.decode_table(root, res_file, input_stream)?;
				let files = parser.get().decode_files(root);
				Ok(files)
			}

			ResourceType::IMG => Ok(decode_image(res_file, input_stream)),

			// JAVA: ResContainer.resourceFileLink(resFile) aliases the ResourceFile; `ResData::ResLink`
			// holds it by value, and `ResourceFile: Clone` is a handle-level copy (see resource_file.rs).
			_ => Ok(res_container::resource_file_link(res_file.clone())),
		}
	}

	/// Java `public IResTableParser decodeTable(ResourceFile resFile, InputStream is) throws IOException`.
	/// `root` is a parameter: `IResTableParser::decode` takes it (Java's only external caller,
	/// `RootNode.loadResources`, passes itself).
	pub fn decode_table(
		&self,
		root: &mut RootNode,
		res_file: &ResourceFile,
		is: &mut dyn InputStream,
	) -> JResult<Shared<dyn IResTableParser>> {
		if res_file.get_type() != ResourceType::ARSC {
			let mut msg = JStrBuilder::new();
			msg.append_str("Unexpected resource type for decode: ")
				.append(&res_file.get_type().to_jstring())
				.append_str(", expect '.pb'/'.arsc'");
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, msg.build()));
		}
		let mut parser: Option<Shared<dyn IResTableParser>> = None;
		for provider in self.res_table_parser_providers.iter() {
			parser = provider.get().get_parser(&*root, res_file);
			if parser.is_some() {
				break;
			}
		}
		let parser = match parser {
			Some(parser) => parser,
			None => {
				let mut msg = JStrBuilder::new();
				msg.append_str("Unknown type of resource file: ").append(res_file.get_original_name());
				throw(jadx_runtime_exception::new_string(Some(msg.build())));
			}
		};
		parser.get().set_base_file_name(res_file.get_deobf_name());
		parser.get().decode(root, is)?;
		Ok(parser)
	}
}

/// Java `private static ResContainer decodeImage(ResourceFile rf, InputStream inputStream)`.
fn decode_image(rf: &ResourceFile, input_stream: &mut dyn InputStream) -> ResContainer {
	let name: &JStr = rf.get_deobf_name();
	if name.ends_with(&JStr::from(".9.png")) {
		let r = java_try(|| -> JResult<Option<ResContainer>> {
			// try (ByteArrayOutputStream os = new ByteArrayOutputStream())
			let mut os = ByteArrayOutputStream::new();
			let body = java_try(|| -> JResult<Option<ResContainer>> {
				let decoder = Res9patchStreamDecoder::new();
				// JAVA: decoder.decode(inputStream, os)
				// `Res9patchStreamDecoder::decode` takes an owned `Box<dyn InputStream>` ('static), but this
				// caller only borrows the stream from decodeStream, so the remaining bytes are buffered
				// into a ByteArrayInputStream. The stream is never used after this call in Java either;
				// a read error here is an IOException caught by the same `catch (Exception)` below.
				let in_: Box<dyn InputStream> = Box::new(ByteArrayInputStream::new(input_stream.read_all_bytes()?));
				if decoder.decode(in_, &mut os) {
					return Ok(Some(res_container::decoded_data(rf.get_deobf_name().clone(), os.to_byte_array().into_boxed_slice())));
				}
				Ok(None)
			});
			let c = os.close();
			match body {
				Ok(v) => {
					c?;
					Ok(v)
				}
				// JAVA: an exception from close() is suppressed into the primary one
				Err(e) => Err(e),
			}
		});
		match r {
			Ok(Some(container)) => return container,
			Ok(None) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				tracing::error!(error = %e, "Failed to decode 9-patch png image, path: {}", name);
			}
			Err(e) => throw(e),
		}
	}
	// JAVA: ResContainer.resourceFileLink(rf) aliases the ResourceFile; `ResourceFile: Clone` is a
	// handle-level copy (see resource_file.rs).
	res_container::resource_file_link(rf.clone())
}

impl ResourcesLoader {
	/// Java `private void loadFile(List<ResourceFile> list, File file)`.
	fn load_file(&self, cx: &mut ResourcesLoadCx<'_>, list: &mut JList<ResourceFile>, file: &File) {
		// JAVA: file == null unreachable — OWNERSHIP.tsv JadxArgs.inputFiles is Vec<File> (no null elements)
		if file.is_directory() {
			return;
		}

		// Try to load the resources with a custom loader first
		// Handles cloned out under a short guard (dropped before the loop) so a loader that calls back
		// into `default_load_file` gets `cx` mutably and one that registers more loaders does not conflict.
		let loaders: Vec<Shared<dyn CustomResourcesLoader>> = cx.custom_resources_loaders.get_ref().to_vec();
		for loader in &loaders {
			if loader.get().load(self, cx, list, file) {
				tracing::debug!("Custom loader used for {}", file.get_absolute_path());
				return;
			}
		}

		// If no custom decoder was able to decode the resources, use the default decoder
		self.default_load_file(cx, list, file, &JStr::from(""));
	}

	/// Java `public void defaultLoadFile(List<ResourceFile> list, File file, String subDir)`.
	pub fn default_load_file(&self, cx: &mut ResourcesLoadCx<'_>, list: &mut JList<ResourceFile>, file: &File, sub_dir: &JStr) {
		if file_utils::is_zip_file(file) {
			let r = java_try(|| -> JResult<()> {
				let zip_content = cx.zip_reader.open(file)?;
				// Entry handles taken before `zip_content` moves into the closeable list; nothing
				// observable happens between the two calls.
				let entries: Vec<Shared<dyn IZipEntry>> = zip_content.get_entries().to_vec();
				// do not close a zip now, entry content will be read later
				// JAVA: decompiler.addCloseable(zipContent)
				cx.closeable_list.add(Box::new(zip_content));
				for entry in &entries {
					self.add_entry(cx, list, file, entry, sub_dir);
				}
				Ok(())
			});
			match r {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					let mut msg = JStrBuilder::new();
					msg.append_str("Failed to open zip file: ").append(&file.get_absolute_path());
					throw(JavaThrowable::new(&RUNTIME_EXCEPTION, msg.build()).with_cause(e));
				}
				Err(e) => throw(e),
			}
		} else {
			let type_ = ResourceType::get_file_type(&file.get_absolute_path());
			list.add(create_resource_file_jadx_decompiler_file_resource_type(&self.decompiler.upgrade(), file, type_));
		}
	}

	/// Java `public void addEntry(List<ResourceFile> list, File zipFile, IZipEntry entry, String subDir)`.
	/// `cx` carries Java's `decompiler.getArgs()` (rule 13e): the decompiler's guard is held here.
	pub fn add_entry(
		&self,
		cx: &ResourcesLoadCx<'_>,
		list: &mut JList<ResourceFile>,
		zip_file: &File,
		entry: &Shared<dyn IZipEntry>,
		sub_dir: &JStr,
	) {
		// JAVA: zipFile is unused in the body.
		let _ = zip_file;
		if entry.get().is_directory() {
			return;
		}
		let name: JStr = entry.get().get_name();
		let type_ = ResourceType::get_file_type(&name);
		let rf = create_resource_file_jadx_decompiler_string_resource_type(
			&self.decompiler.upgrade(),
			cx.args,
			sub_dir.concat(&name),
			type_,
		);
		if let Some(mut rf) = rf {
			rf.set_zip_entry(Some(entry.clone()));
			list.add(rf);
		}
	}
}

/// Java `public static ICodeInfo loadToCodeWriter(InputStream is) throws IOException`.
pub fn load_to_code_writer_input_stream(is: &mut dyn InputStream) -> JResult<Shared<dyn ICodeInfo>> {
	load_to_code_writer_input_stream_charset(is, Charset::UTF_8)
}

/// Java `public static ICodeInfo loadToCodeWriter(InputStream is, Charset charset) throws IOException`.
pub fn load_to_code_writer_input_stream_charset(is: &mut dyn InputStream, charset: Charset) -> JResult<Shared<dyn ICodeInfo>> {
	let mut baos = ByteArrayOutputStream::new_int(READ_BUFFER_SIZE);
	copy_stream(is, &mut baos)?;
	Ok(Shared::new(SimpleCodeInfo::new(baos.to_string_charset(charset))).upcast(|a| a as _))
}

impl ResourcesLoader {
	/// Java `private synchronized BinaryXMLParser loadBinaryXmlParser()`.
	/// `root` is a parameter: Java passes `decompiler.getRoot()` to the parser constructor.
	/// Returns the cached parser by value (taken out of the cache); the caller stores it back.
	fn load_binary_xml_parser(&mut self, root: &mut RootNode) -> BinaryXMLParser<'static> {
		// JAVA: synchronized(this)
		self.binary_xml_parser.take().unwrap_or_else(|| BinaryXMLParser::new(root))
	}
}
