// Ported from jadx-core/src/main/java/jadx/core/utils/android/ApplicationParams.java

use crate::api::jadx_decompiler::JadxDecompiler;
use crate::api::java_class::JavaClass;
use crate::java::JStr;

#[derive(Clone, Debug, Default)]
pub struct ApplicationParams {
	application_label: Option<JStr>,
	min_sdk_version: Option<i32>,
	target_sdk_version: Option<i32>,
	compile_sdk_version: Option<i32>,
	version_code: Option<i32>,
	version_name: Option<JStr>,
	main_activity: Option<JStr>,
	application: Option<JStr>,
}

impl ApplicationParams {
	/// Java implicit default constructor.
	pub fn new() -> ApplicationParams {
		ApplicationParams::default()
	}

	pub fn get_application(&self) -> Option<&JStr> {
		self.application.as_ref()
	}

	pub fn set_application(&mut self, application: Option<JStr>) {
		self.application = application;
	}

	pub fn get_application_java_class(&self, decompiler: &mut JadxDecompiler) -> Option<JavaClass> {
		let application = match &self.application {
			None => return None,
			Some(a) => a,
		};
		decompiler.search_java_class_by_alias_full_name(application)
	}

	pub fn get_application_label(&self) -> Option<&JStr> {
		self.application_label.as_ref()
	}

	pub fn set_application_label(&mut self, application_label: Option<JStr>) {
		self.application_label = application_label;
	}

	pub fn get_main_activity(&self) -> Option<&JStr> {
		self.main_activity.as_ref()
	}

	pub fn set_main_activity(&mut self, main_activity: Option<JStr>) {
		self.main_activity = main_activity;
	}

	pub fn get_main_activity_java_class(&self, decompiler: &mut JadxDecompiler) -> Option<JavaClass> {
		let main_activity = match &self.main_activity {
			None => return None,
			Some(a) => a,
		};
		decompiler.search_java_class_by_alias_full_name(main_activity)
	}

	pub fn get_compile_sdk_version(&self) -> Option<i32> {
		self.compile_sdk_version
	}

	pub fn set_compile_sdk_version(&mut self, compile_sdk_version: Option<i32>) {
		self.compile_sdk_version = compile_sdk_version;
	}

	pub fn get_min_sdk_version(&self) -> Option<i32> {
		self.min_sdk_version
	}

	pub fn set_min_sdk_version(&mut self, min_sdk_version: Option<i32>) {
		self.min_sdk_version = min_sdk_version;
	}

	pub fn get_target_sdk_version(&self) -> Option<i32> {
		self.target_sdk_version
	}

	pub fn set_target_sdk_version(&mut self, target_sdk_version: Option<i32>) {
		self.target_sdk_version = target_sdk_version;
	}

	pub fn get_version_code(&self) -> Option<i32> {
		self.version_code
	}

	pub fn set_version_code(&mut self, version_code: Option<i32>) {
		self.version_code = version_code;
	}

	pub fn get_version_name(&self) -> Option<&JStr> {
		self.version_name.as_ref()
	}

	pub fn set_version_name(&mut self, version_name: Option<JStr>) {
		self.version_name = version_name;
	}
}
