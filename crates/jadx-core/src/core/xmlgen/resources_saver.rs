// Ported from jadx-core/src/main/java/jadx/core/xmlgen/ResourcesSaver.java

//! `ResourcesSaver`: write one `ResourceFile` (decoded) into the output directory.
//!
//! - `implements Runnable` follows the `ITaskExecutor` mapping (`Box<dyn FnOnce()>`): callers wrap
//!   `move || saver.run()`; `run` is a plain method here.
//! - `java.io.File` is `crate::java::io::File`; `java.nio.file.Files` / `Path` have no shared core
//!   type yet: each JDK call used here is a private helper below whose body is a `todo!` (same
//!   pattern as `file_utils.rs`).
//! - `IJadxSecurity` field: `Shared<dyn IJadxSecurity>` (aliases `JadxArgs.security`, as in
//!   `android_manifest_parser.rs` / `resource_storage.rs`).

use std::path::PathBuf;

use crate::api::jadx_decompiler::JadxDecompiler;
use crate::api::resource_file::ResourceFile;
use crate::api::resources_loader;
use crate::api::security::i_jadx_security::IJadxSecurity;
use crate::core::dex::visitors::save_code;
use crate::core::utils::exceptions::jadx_runtime_exception;
use crate::core::utils::files::file_utils;
use crate::core::xmlgen::res_container::{DataType, ResContainer};
use crate::ir::Shared;
use crate::java::exceptions::{java_try, throw, EXCEPTION, STACK_OVERFLOW_ERROR};
use crate::java::io::{File, InputStream};
use crate::java::{JResult, JStr};

/// Java `public class ResourcesSaver implements Runnable`.
pub struct ResourcesSaver {
	resource_file: ResourceFile,
	out_dir: File,
	security: Shared<dyn IJadxSecurity>,
}

impl ResourcesSaver {
	/// Java `public ResourcesSaver(JadxDecompiler decompiler, File outDir, ResourceFile resourceFile)`.
	pub fn new(decompiler: &JadxDecompiler, out_dir: File, resource_file: ResourceFile) -> ResourcesSaver {
		let security = decompiler.get_args().get_security().clone();
		ResourcesSaver { resource_file, out_dir, security }
	}

	/// Java `public void run()` (`Runnable`).
	pub fn run(&self) {
		match java_try(|| {
			self.save_resources(&self.resource_file.load_content());
			Ok(())
		}) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&STACK_OVERFLOW_ERROR) || e.is_instance_of(&EXCEPTION) => {
				tracing::warn!(error = %e, "Failed to save resource: {}", self.resource_file.get_original_name());
			}
			// Java: an Error other than StackOverflowError is not caught: propagates.
			Err(e) => throw(e),
		}
	}

	/// Java `private void saveResources(ResContainer rc)`.
	fn save_resources(&self, rc: &ResContainer) {
		// JAVA: `rc == null` unreachable — `ResourceFile.load_content` returns a non-null
		// `ResContainer` (every Java `loadContent` path returns a container) and sub files are
		// never null (OWNERSHIP.tsv ResContainer.subFiles).
		if rc.get_data_type() == DataType::RES_TABLE {
			self.save_to_file(rc, &file_new_file_string(&self.out_dir, &JStr::from("res/values/public.xml")));
			for sub_file in rc.get_sub_files() {
				self.save_resources(sub_file);
			}
		} else {
			self.save(rc, &self.out_dir);
		}
	}

	/// Java `private void save(ResContainer rc, File outDir)`.
	fn save(&self, rc: &ResContainer, out_dir: &File) {
		let out_file = file_new_file_string(out_dir, &rc.get_file_name());
		if !self.security.get().is_in_sub_directory(out_dir, &out_file) {
			tracing::error!("Invalid resource name or path traversal attack detected: {}", file_get_path(&out_file));
			return;
		}
		self.save_to_file(rc, &out_file);
	}

	/// Java `private void saveToFile(ResContainer rc, File outFile)`.
	fn save_to_file(&self, rc: &ResContainer, out_file: &File) {
		match rc.get_data_type() {
			DataType::TEXT | DataType::RES_TABLE => {
				let text = rc.get_text();
				save_code::save_i_code_info_file(&*text.get(), out_file);
			}

			DataType::DECODED_DATA => {
				let data: &[i8] = rc.get_decoded_data();
				file_utils::make_dirs_for_file_file(out_file);
				match java_try(|| files_write(&file_to_path(out_file), data)) {
					Ok(()) => {}
					Err(e) if e.is_instance_of(&EXCEPTION) => {
						tracing::warn!(error = %e, "Resource '{}' not saved, got exception", rc.get_name());
					}
					// Java: an Error is not caught by `catch (Exception e)`: propagates.
					Err(e) => throw(e),
				}
			}

			DataType::RES_LINK => {
				let res_file: &ResourceFile = rc.get_res_link();
				file_utils::make_dirs_for_file_file(out_file);
				match java_try(|| Self::save_resource_file(res_file, out_file)) {
					Ok(()) => {}
					Err(e) if e.is_instance_of(&EXCEPTION) => {
						tracing::warn!(error = %e, "Resource '{}' not saved, got exception", rc.get_name());
					}
					// Java: an Error is not caught by `catch (Exception e)`: propagates.
					Err(e) => throw(e),
				}
			} // JAVA: `default: LOG.warn("Resource '{}' not saved, unknown type", rc.getName());`
			  // unreachable — the four cases above cover every `ResContainer.DataType` constant.
		}
	}

	/// Java `private void saveResourceFile(ResourceFile resFile, File outFile) throws JadxException`.
	fn save_resource_file(res_file: &ResourceFile, out_file: &File) -> JResult<()> {
		resources_loader::decode_stream(res_file, |_size: i64, is: &mut dyn InputStream| -> JResult<()> {
			let target: PathBuf = file_to_path(out_file);
			match java_try(|| files_copy_replace_existing(is, &target)) {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					files_delete_if_exists(&target)?; // delete partially written file
					throw(jadx_runtime_exception::new_string_throwable(
						Some(JStr::from("Resource file save error")),
						Some(e),
					));
				}
				Err(e) => return e.rethrow(),
			}
			Ok(())
		})
	}
}

/// `new File(parent, child)`.
fn file_new_file_string(parent: &File, child: &JStr) -> File {
	todo!("ResourcesSaver.java:47,57: needs crate::java::io::File: new File(File, String)")
}

/// `file.getPath()`.
fn file_get_path(file: &File) -> JStr {
	todo!("ResourcesSaver.java:59: needs crate::java::io::File: getPath()")
}

/// `file.toPath()` (unchecked InvalidPathException).
fn file_to_path(file: &File) -> PathBuf {
	todo!("ResourcesSaver.java:76,100: needs crate::java::io::File: toPath()")
}

/// `Files.write(path, data)` (throws IOException).
fn files_write(path: &PathBuf, data: &[i8]) -> JResult<()> {
	todo!("ResourcesSaver.java:76: needs crate::java::nio::files: Files.write(Path, byte[])")
}

/// `Files.copy(is, target, StandardCopyOption.REPLACE_EXISTING)` (throws IOException).
fn files_copy_replace_existing(is: &mut dyn InputStream, target: &PathBuf) -> JResult<()> {
	todo!("ResourcesSaver.java:102: needs crate::java::nio::files: Files.copy(InputStream, Path, REPLACE_EXISTING)")
}

/// `Files.deleteIfExists(path)` (throws IOException; result ignored by the caller).
fn files_delete_if_exists(path: &PathBuf) -> JResult<()> {
	todo!("ResourcesSaver.java:104: needs crate::java::nio::files: Files.deleteIfExists(Path)")
}
