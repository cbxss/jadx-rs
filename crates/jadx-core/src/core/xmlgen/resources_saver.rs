// Ported from jadx-core/src/main/java/jadx/core/xmlgen/ResourcesSaver.java

//! `ResourcesSaver`: write one `ResourceFile` (decoded) into the output directory.
//!
//! - `implements Runnable` follows the `ITaskExecutor` mapping (`Box<dyn FnOnce()>`): callers wrap
//!   `move || saver.run()`; `run` is a plain method here.
//! - `java.io.File` is `crate::java::io::File`; `java.nio.file.Files` is `crate::java::file::files`
//!   and `Path` is `PathBuf`: each JDK call used here is a thin private helper below.
//! - `IJadxSecurity` field: `Shared<dyn IJadxSecurity>` (aliases `JadxArgs.security`, as in
//!   `android_manifest_parser.rs` / `resource_storage.rs`).

use std::path::PathBuf;

use crate::api::jadx_decompiler::JadxDecompiler;
use crate::api::resource_file::ResourceFile;
use crate::api::resources_loader;
use crate::api::security::i_jadx_security::IJadxSecurity;
use crate::core::dex::visitors::save_code;
use crate::core::utils::exceptions::jadx_runtime_exception;
use crate::core::utils::tasks::output_writer::{self, Job};
use crate::core::xmlgen::res_container::{DataType, ResContainer};
use crate::ir::Shared;
use crate::java::exceptions::{java_try, throw, JavaThrowable, EXCEPTION, STACK_OVERFLOW_ERROR};
use crate::java::file::files;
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
		self.run_with(|| self.resource_file.load_content());
	}

	/// Java `public void run()` called by code holding the decompiler's guard
	/// (`JadxDecompiler.appendResourcesSaveTasks` saves the manifest inline): the content is loaded
	/// through the borrowed decompiler instead of locking it again (rule 13e).
	pub(crate) fn run_in(&self, decompiler: &mut JadxDecompiler) {
		self.run_with(|| self.resource_file.load_content_in(decompiler));
	}

	/// `run()` body; `load_content` is `resourceFile.loadContent()`.
	fn run_with(&self, load_content: impl FnOnce() -> ResContainer) {
		match java_try(|| {
			self.save_resources(&load_content());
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
				save_code::save_i_code_info_file(&text, out_file);
			}

			DataType::DECODED_DATA => {
				let data: &[i8] = rc.get_decoded_data();
				// PORTING.md 20c: mkdirs stays here (outside the `try`, may throw); with the `-j N > 1`
				// output writer only the `try`/`catch` becomes a queued job.
				output_writer::make_dirs_for_file(out_file);
				if output_writer::is_active() {
					output_writer::submit(Job::Bytes {
						file: file_to_path(out_file),
						data: data.iter().map(|&b| b as u8).collect(),
						name: rc.get_name().to_string(),
					});
				} else {
					Self::write_decoded_data_body(out_file, data, rc.get_name());
				}
			}

			DataType::RES_LINK => {
				let res_file: &ResourceFile = rc.get_res_link();
				output_writer::make_dirs_for_file(out_file);
				// PORTING.md 20c: the copy (and its delete) is not a job: wait for queued writes.
				// The wait keeps program order for a queued write to the same path, and for 20g (no
				// file written after a writer Error). It only waits for writes that `-j 1` runs inline
				// on this thread, plus one lock (an empty queue) or one condvar handoff per
				// TEXT/DECODED_DATA -> RES_LINK switch. The copy is not a job because it streams from
				// the input `ResourceFile` (not plain owned data); buffering it on this thread would
				// leave only the page-cache write to overlap.
				output_writer::barrier();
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

	/// The `DECODED_DATA` `try`/`catch` of `saveToFile`, after `makeDirsForFile`. `name` is
	/// `rc.getName()`.
	fn write_decoded_data_body(out_file: &File, data: &[i8], name: &JStr) {
		match java_try(|| files_write(&file_to_path(out_file), data)) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => Self::log_not_saved(&name.to_string(), &e),
			// Java: an Error is not caught by `catch (Exception e)`: propagates.
			Err(e) => throw(e),
		}
	}

	/// The `catch (Exception)` log of `write_decoded_data_body` (also for a write that failed on the
	/// output writer thread).
	pub(crate) fn log_not_saved(name: &str, e: &JavaThrowable) {
		tracing::warn!(error = %e, "Resource '{}' not saved, got exception", name);
	}

	/// Not Java (test hook): `run()` with an already loaded `ResContainer` in place of
	/// `resourceFile.loadContent()`.
	#[doc(hidden)]
	pub fn run_with_content(&self, rc: ResContainer) {
		self.run_with(move || rc);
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
	File::new_file_string(parent, child)
}

/// `file.getPath()`.
fn file_get_path(file: &File) -> JStr {
	file.get_path()
}

/// `file.toPath()` (unchecked InvalidPathException).
fn file_to_path(file: &File) -> PathBuf {
	file.to_path()
}

/// `Files.write(path, data)` (throws IOException).
fn files_write(path: &PathBuf, data: &[i8]) -> JResult<()> {
	files::write(path, data)
}

/// `Files.copy(is, target, StandardCopyOption.REPLACE_EXISTING)` (throws IOException).
fn files_copy_replace_existing(is: &mut dyn InputStream, target: &PathBuf) -> JResult<()> {
	files::copy(&mut |buf: &mut [i8]| is.read_byte_arr(buf), target, true)?;
	Ok(())
}

/// `Files.deleteIfExists(path)` (throws IOException; result ignored by the caller).
fn files_delete_if_exists(path: &PathBuf) -> JResult<()> {
	files::delete_if_exists(path)?;
	Ok(())
}
