// Ported from jadx-core/src/main/java/jadx/api/ResourceFile.java

// NOTE (guide gap): `crate::java` has no `io` module yet (`java.io.File`, `java.io.InputStream`).
// This file uses `crate::java::io::{File, InputStream}` with the shapes `jadx_zip::zip::i_zip_entry`
// already assumes (`File` owned value, `InputStream` as `dyn InputStream`). See report.
use jadx_zip::zip::i_zip_entry::IZipEntry;
use jadx_zip::zip::security::i_jadx_zip_security::IJadxZipSecurity;

use crate::api::jadx_args::JadxArgs;
use crate::api::jadx_decompiler::JadxDecompiler;
use crate::api::resource_file_container::ResourceFileContainer;
use crate::api::resource_file_content::ResourceFileContent;
use crate::api::resource_type::ResourceType;
use crate::api::resources_loader;
use crate::core::deobf::file_type_detector;
use crate::core::utils::exceptions::jadx_exception::JADX_EXCEPTION;
use crate::core::utils::string_utils;
use crate::core::xmlgen::entry::resource_entry::ResourceEntry;
use crate::core::xmlgen::res_container::ResContainer;
use crate::ir::Shared;
use crate::java::exceptions::{java_try, throw};
use crate::java::io::{File, InputStream};
use crate::java::{JResult, JStr, JStrBuilder};

/// Subclass data of `ResourceFile` (PORTING.md resolved question 2/5). Variants are the Java
/// subclass simple names; the variant structs and the override bodies live in the subclass files.
/// `Clone`: required by `ResData::ResLink(ResourceFile)` (`ResContainer: Clone`); a clone is a
/// handle-level copy (shared fields are `Shared` handles).
#[derive(Clone)]
pub enum ResourceFileKind {
	/// Plain `new ResourceFile(..)`.
	ResourceFile,
	/// `jadx.api.ResourceFileContainer` (`resource_file_container.rs`).
	/// Boxed: `ResourceFileContainer` holds a `ResContainer` by value, whose `ResData::ResLink`
	/// holds a `ResourceFile` by value (Java references); the box breaks the infinite-size cycle.
	ResourceFileContainer(Box<ResourceFileContainer>),
	/// `jadx.api.ResourceFileContent` (`resource_file_content.rs`).
	ResourceFileContent(ResourceFileContent),
}

/// Java `public class ResourceFile`. TYPES.tsv: value scope, identity equality (no `PartialEq`).
/// `Clone`: see `ResourceFileKind`.
#[derive(Clone)]
pub struct ResourceFile {
	pub(crate) kind: ResourceFileKind,
	/// Java `private final JadxDecompiler decompiler`.
	/// NOTE (table conflict, coordinator): OWNERSHIP.tsv says `JadxDecompiler` by value, non-null.
	/// Both subclasses call `super(null, name, type)` (ResourceFileContainer.java:9,
	/// ResourceFileContent.java:9), so real Java code produces null -> `Option` (rule 3). A by-value
	/// `JadxDecompiler` is also recursive (`JadxDecompiler.resources: Vec<ResourceFile>`), so this
	/// back-reference is held as a `Shared` handle (Java aliasing).
	decompiler: Option<Shared<JadxDecompiler>>,
	/// Java `private final String name`.
	name: JStr,
	/// Java `private ResourceType type`.
	type_: ResourceType,
	/// Java `private @Nullable IZipEntry zipEntry`. `IZipEntry` is an identity interface with an
	/// empty Rust column -> `Shared<dyn IZipEntry>` (rule 9).
	zip_entry: Option<Shared<dyn IZipEntry>>,
	/// Java `private String deobfName` (null until set).
	deobf_name: Option<JStr>,
}

/// Java `public static ResourceFile createResourceFile(JadxDecompiler decompiler, File file,
/// ResourceType type)`.
pub fn create_resource_file_jadx_decompiler_file_resource_type(
	decompiler: &Shared<JadxDecompiler>,
	file: &File,
	type_: ResourceType,
) -> ResourceFile {
	ResourceFile::new(Some(decompiler.clone()), file.get_absolute_path(), type_)
}

/// Java `public static ResourceFile createResourceFile(JadxDecompiler decompiler, String name,
/// ResourceType type)`: null if the entry name is rejected by the security settings.
/// `args` is Java's `decompiler.getArgs()`, passed borrowed (rule 13e): the only caller
/// (`ResourcesLoader.addEntry`) runs inside `JadxDecompiler.load()` under the decompiler's guard.
pub fn create_resource_file_jadx_decompiler_string_resource_type(
	decompiler: &Shared<JadxDecompiler>,
	args: &JadxArgs,
	name: JStr,
	type_: ResourceType,
) -> Option<ResourceFile> {
	let security = args.get_security();
	let valid = security.get_ref().is_valid_entry_name(&name);
	if !valid {
		return None;
	}
	Some(ResourceFile::new(Some(decompiler.clone()), name, type_))
}

impl ResourceFile {
	/// Java `protected ResourceFile(JadxDecompiler decompiler, String name, ResourceType type)`.
	pub(crate) fn new(decompiler: Option<Shared<JadxDecompiler>>, name: JStr, type_: ResourceType) -> ResourceFile {
		ResourceFile::new_kind(ResourceFileKind::ResourceFile, decompiler, name, type_)
	}

	/// Java `super(decompiler, name, type)` for subclasses (rule 5).
	pub(crate) fn new_kind(
		kind: ResourceFileKind,
		decompiler: Option<Shared<JadxDecompiler>>,
		name: JStr,
		type_: ResourceType,
	) -> ResourceFile {
		ResourceFile { kind, decompiler, name, type_, zip_entry: None, deobf_name: None }
	}

	/// Java `public String getOriginalName()`.
	pub fn get_original_name(&self) -> &JStr {
		&self.name
	}

	/// Java `public String getDeobfName()`.
	pub fn get_deobf_name(&self) -> &JStr {
		match &self.deobf_name {
			Some(deobf_name) => deobf_name,
			None => &self.name,
		}
	}

	/// Java `public void setDeobfName(String resFullName)`.
	pub fn set_deobf_name(&mut self, res_full_name: JStr) {
		self.deobf_name = Some(res_full_name);
	}

	/// Java `public ResourceType getType()`.
	pub fn get_type(&self) -> ResourceType {
		self.type_
	}

	/// Java `public ResContainer loadContent()`; overridden by both subclasses.
	pub fn load_content(&self) -> ResContainer {
		match &self.kind {
			ResourceFileKind::ResourceFile => {
				// Java passes `decompiler` as is; a null here would NPE inside ResourcesLoader.
				let decompiler = self.decompiler.as_ref().expect("NullPointerException: ResourceFile.decompiler");
				// JAVA: jadxRef.getResourcesLoader() / jadxRef.getRoot() are both reached inside
				// ResourcesLoader.loadContent; split-borrowed from one exclusive guard (rule 13e).
				let mut guard = decompiler.get();
				self.load_content_in(&mut guard)
			}
			ResourceFileKind::ResourceFileContainer(_) => ResourceFileContainer::load_content(self),
			ResourceFileKind::ResourceFileContent(_) => ResourceFileContent::load_content(self),
		}
	}

	/// Java `public ResContainer loadContent()` for a caller that already holds the guard of this
	/// file's decompiler (rule 13e): `decompiler` is `this.decompiler`, borrowed by the caller
	/// (`JadxDecompiler.appendResourcesSaveTasks` saves the manifest inline under its own guard).
	pub(crate) fn load_content_in(&self, decompiler: &mut JadxDecompiler) -> ResContainer {
		match &self.kind {
			ResourceFileKind::ResourceFile => {
				// JAVA: jadxRef.getResourcesLoader() / jadxRef.getRoot() are both reached inside
				// ResourcesLoader.loadContent; split-borrowed from one exclusive guard (rule 13e).
				let (mut res_loader, root) = decompiler.get_resources_loader_and_root_mut();
				resources_loader::load_content_jadx_decompiler_resource_file(&mut res_loader, root, self)
			}
			ResourceFileKind::ResourceFileContainer(_) => ResourceFileContainer::load_content(self),
			ResourceFileKind::ResourceFileContent(_) => ResourceFileContent::load_content(self),
		}
	}

	/// Java `public boolean setAlias(ResourceEntry entry, boolean useHeaders)`.
	pub fn set_alias(&mut self, entry: &ResourceEntry, use_headers: bool) -> bool {
		let mut sb = JStrBuilder::new();
		sb.append_str("res/").append(entry.get_type_name()).append(entry.get_config());
		sb.append_str("/").append(entry.get_key_name());

		if use_headers {
			let this: &ResourceFile = self;
			let result = java_try(|| {
				let max_bytes_to_read_limit: i32 = 4096;
				let bytes: Box<[i8]> = resources_loader::decode_stream(
					this,
					|size: i64, is: &mut dyn InputStream| -> JResult<Box<[i8]>> {
						let bytes_to_read: i32;
						if size > 0 {
							bytes_to_read = std::cmp::min(size, max_bytes_to_read_limit as i64) as i32;
						} else if size == 0 {
							bytes_to_read = 0;
						} else {
							bytes_to_read = max_bytes_to_read_limit;
						}
						if bytes_to_read == 0 {
							return Ok(Vec::new().into_boxed_slice());
						}
						Ok(is.read_n_bytes(bytes_to_read)?.into_boxed_slice())
					},
				)?;

				let file_extension: Option<JStr> = file_type_detector::detect_file_extension(&bytes);
				if !string_utils::is_empty(file_extension.as_ref()) {
					sb.append(file_extension.as_ref().expect("checked by isEmpty"));
				} else {
					sb.append(&this.get_ext_from_name(&this.name));
				}
				Ok(())
			});
			match result {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&JADX_EXCEPTION) => {
					// ignored
				}
				// Not caught in Java: propagates. `setAlias` declares no checked exceptions and
				// `decodeStream` declares only `JadxException`, so this is an unchecked throw.
				Err(e) => throw(e),
			}
		} else {
			sb.append(&self.get_ext_from_name(&self.name));
		}
		let alias = sb.build();
		if alias != self.name {
			self.set_deobf_name(alias.clone());
			self.type_ = ResourceType::get_file_type(&alias);
			return true;
		}
		false
	}

	/// Java `private String getExtFromName(String name)`.
	fn get_ext_from_name(&self, name: &JStr) -> JStr {
		// the image .9.png extension always saved, when resource shrinking by aapt2
		if name.contains(&JStr::from(".9.png")) {
			return JStr::from(".9.png");
		}

		let last_dot = name.last_index_of_char(b'.' as u16);
		if last_dot != -1 {
			return name.substring_from(last_dot);
		}

		JStr::from("")
	}

	/// Java `public @Nullable IZipEntry getZipEntry()`.
	pub fn get_zip_entry(&self) -> Option<&Shared<dyn IZipEntry>> {
		self.zip_entry.as_ref()
	}

	/// Java package-private `void setZipEntry(@Nullable IZipEntry zipEntry)`.
	pub(crate) fn set_zip_entry(&mut self, zip_entry: Option<Shared<dyn IZipEntry>>) {
		self.zip_entry = zip_entry;
	}

	/// Java `public JadxDecompiler getDecompiler()`: null for `ResourceFileContainer` /
	/// `ResourceFileContent`.
	pub fn get_decompiler(&self) -> Option<&Shared<JadxDecompiler>> {
		self.decompiler.as_ref()
	}

	/// Java `toString()` (not overridden by the subclasses).
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("ResourceFile{name='")
			.append(&self.name)
			.append_char(b'\'' as u16)
			.append_str(", type=")
			.append(&self.type_.to_jstring())
			.append_char(b'}' as u16);
		sb.build()
	}
}
