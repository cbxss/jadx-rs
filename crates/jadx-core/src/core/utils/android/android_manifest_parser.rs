// Ported from jadx-core/src/main/java/jadx/core/utils/android/AndroidManifestParser.java

// org.w3c.dom → `crate::java::xml::dom` (PORTING.md "External libraries", "XML DOM").
// NOTE (guide gap): `IJadxSecurity.parse_xml` (i_jadx_security.rs) still leaves its `Document`
// return type unresolved; this file assumes it is `crate::java::xml::dom::Document`.

use crate::api::jadx_decompiler::JadxDecompiler;
use crate::api::resource_file::ResourceFile;
use crate::api::resource_type::ResourceType;
use crate::api::security::i_jadx_security::IJadxSecurity;
use crate::core::utils::android::app_attribute::AppAttribute;
use crate::core::utils::android::application_params::ApplicationParams;
use crate::core::utils::exceptions::jadx_runtime_exception::{self, JADX_RUNTIME_EXCEPTION};
use crate::core::utils::utils::safe_parse_integer;
use crate::core::xmlgen::res_container::ResContainer;
use crate::ir::Shared;
use crate::java::exceptions::{self, java_try, EXCEPTION, ILLEGAL_ARGUMENT_EXCEPTION};
use crate::java::io::{get_bytes, ByteArrayInputStream, Charset};
use crate::java::util::EnumSet;
use crate::java::xml::dom::{Document, Element};
use crate::java::JStr;
use crate::jthrow;

/// Java `public class AndroidManifestParser` (TYPES.tsv: value, identity equality).
pub struct AndroidManifestParser {
	/// OWNERSHIP.tsv: `Option<Document>` (null check).
	android_manifest: Option<Document>,
	/// OWNERSHIP.tsv: `Option<Document>` (@Nullable).
	app_strings: Option<Document>,
	parse_attrs: EnumSet<AppAttribute>,
	/// Interface with open implementors, shared with `JadxArgs.security` (as in
	/// `ResourceStorage.security`).
	security: Shared<dyn IJadxSecurity>,
}

impl AndroidManifestParser {
	/// Java `AndroidManifestParser(ResourceFile androidManifestRes, EnumSet<AppAttribute> parseAttrs,
	/// IJadxSecurity security)`. `androidManifestRes` is nullable: callers pass the result of
	/// `getAndroidManifest(..)` directly (MainWindow.goToMainActivity).
	pub fn new_resource_file_enum_set_i_jadx_security(
		android_manifest_res: Option<&ResourceFile>,
		parse_attrs: EnumSet<AppAttribute>,
		security: Shared<dyn IJadxSecurity>,
	) -> AndroidManifestParser {
		AndroidManifestParser::new_resource_file_res_container_enum_set_i_jadx_security(
			android_manifest_res,
			None,
			parse_attrs,
			security,
		)
	}

	/// Java `AndroidManifestParser(ResourceFile androidManifestRes, @Nullable ResContainer
	/// appStrings, EnumSet<AppAttribute> parseAttrs, IJadxSecurity security)`.
	pub fn new_resource_file_res_container_enum_set_i_jadx_security(
		android_manifest_res: Option<&ResourceFile>,
		app_strings: Option<&ResContainer>,
		parse_attrs: EnumSet<AppAttribute>,
		security: Shared<dyn IJadxSecurity>,
	) -> AndroidManifestParser {
		AndroidManifestParser::new_with(android_manifest_res, app_strings, parse_attrs, security, |rf| rf.load_content())
	}

	/// The same constructor for a caller holding the guard of the manifest's decompiler
	/// (`AndroidGradleGenerator.parseApplicationParams` under `JadxDecompiler.getSaveTasks`): the
	/// manifest content is loaded through the borrowed `decompiler` (rule 13e).
	pub(crate) fn new_resource_file_res_container_enum_set_i_jadx_security_in(
		decompiler: &mut JadxDecompiler,
		android_manifest_res: Option<&ResourceFile>,
		app_strings: Option<&ResContainer>,
		parse_attrs: EnumSet<AppAttribute>,
		security: Shared<dyn IJadxSecurity>,
	) -> AndroidManifestParser {
		AndroidManifestParser::new_with(android_manifest_res, app_strings, parse_attrs, security, |rf| {
			rf.load_content_in(decompiler)
		})
	}

	/// Constructor body; `load_content` is `androidManifestRes.loadContent()`.
	fn new_with(
		android_manifest_res: Option<&ResourceFile>,
		app_strings: Option<&ResContainer>,
		parse_attrs: EnumSet<AppAttribute>,
		security: Shared<dyn IJadxSecurity>,
		load_content: impl FnOnce(&ResourceFile) -> ResContainer,
	) -> AndroidManifestParser {
		// JAVA: Objects.requireNonNull(security) unreachable — `security` is a non-null handle.
		let mut this = AndroidManifestParser { android_manifest: None, app_strings: None, parse_attrs, security };
		// Java assigns the final fields in this order, each parse may throw.
		this.android_manifest = this.parse_android_manifest(android_manifest_res, load_content);
		this.app_strings = this.parse_app_strings(app_strings);
		this
	}

	pub fn is_manifest_found(&self) -> bool {
		self.android_manifest.is_some()
	}

}

/// Java `public static @Nullable ResourceFile getAndroidManifest(List<ResourceFile> resources)`.
pub fn get_android_manifest(resources: &[ResourceFile]) -> Option<&ResourceFile> {
	resources.iter().find(|resource_file| resource_file.get_type() == ResourceType::MANIFEST)
}

impl AndroidManifestParser {
	/// Java `public ApplicationParams parse()`.
	pub fn parse(&self) -> ApplicationParams {
		if !self.is_manifest_found() {
			jthrow!(JADX_RUNTIME_EXCEPTION, "AndroidManifest.xml is missing");
		}
		self.parse_attributes()
	}

	fn parse_attributes(&self) -> ApplicationParams {
		let mut app_params = ApplicationParams::new();

		let manifest: Option<Element> = self
			.manifest()
			.get_elements_by_tag_name(&JStr::from("manifest"))
			.item(0)
			.map(|n| n.into_element().expect("ClassCastException: Node cannot be cast to Element"));
		let uses_sdk: Option<Element> = self
			.manifest()
			.get_elements_by_tag_name(&JStr::from("uses-sdk"))
			.item(0)
			.map(|n| n.into_element().expect("ClassCastException: Node cannot be cast to Element"));

		if self.parse_attrs.contains(AppAttribute::APPLICATION_LABEL) {
			app_params.set_application_label(Some(self.get_application_label()));
		}
		if let Some(uses_sdk) = &uses_sdk {
			if self.parse_attrs.contains(AppAttribute::MIN_SDK_VERSION) {
				app_params.set_min_sdk_version(safe_parse_integer(Some(
					&uses_sdk.get_attribute(&JStr::from("android:minSdkVersion")),
				)));
			}
			if self.parse_attrs.contains(AppAttribute::TARGET_SDK_VERSION) {
				let string_target_sdk = uses_sdk.get_attribute(&JStr::from("android:targetSdkVersion"));
				if !string_target_sdk.is_empty() {
					app_params.set_target_sdk_version(safe_parse_integer(Some(&string_target_sdk)));
				} else {
					if app_params.get_min_sdk_version().is_none() {
						app_params.set_min_sdk_version(safe_parse_integer(Some(
							&uses_sdk.get_attribute(&JStr::from("android:minSdkVersion")),
						)));
					}
					app_params.set_target_sdk_version(app_params.get_min_sdk_version());
				}
			}
			if self.parse_attrs.contains(AppAttribute::COMPILE_SDK_VERSION) {
				let string_compile_sdk = uses_sdk.get_attribute(&JStr::from("android:compileSdkVersion"));
				if !string_compile_sdk.is_empty() {
					app_params.set_compile_sdk_version(safe_parse_integer(Some(&string_compile_sdk)));
				} else {
					app_params.set_compile_sdk_version(app_params.get_target_sdk_version());
				}
			}
		}
		if let Some(manifest) = &manifest {
			if self.parse_attrs.contains(AppAttribute::VERSION_CODE) {
				app_params.set_version_code(safe_parse_integer(Some(
					&manifest.get_attribute(&JStr::from("android:versionCode")),
				)));
			}
			if self.parse_attrs.contains(AppAttribute::VERSION_NAME) {
				app_params.set_version_name(Some(manifest.get_attribute(&JStr::from("android:versionName"))));
			}
		}
		if self.parse_attrs.contains(AppAttribute::MAIN_ACTIVITY) {
			app_params.set_main_activity(self.get_main_activity_name());
		}
		if self.parse_attrs.contains(AppAttribute::APPLICATION) {
			app_params.set_application(self.get_application_name());
		}
		app_params
	}

	fn get_application_label(&self) -> JStr {
		let application: Element = self
			.manifest()
			.get_elements_by_tag_name(&JStr::from("application"))
			.item(0)
			.map(|n| n.into_element().expect("ClassCastException: Node cannot be cast to Element"))
			.expect("NPE: application element is null");
		if application.has_attribute(&JStr::from("android:label")) {
			let mut app_label_name = application.get_attribute(&JStr::from("android:label"));
			if app_label_name.starts_with(&JStr::from("@string")) {
				let app_strings = match &self.app_strings {
					None => jthrow!(
						ILLEGAL_ARGUMENT_EXCEPTION,
						"APPLICATION_LABEL attribute requires non null appStrings"
					),
					Some(app_strings) => app_strings,
				};
				app_label_name = app_label_name.split(&JStr::from("/"))[1].clone();
				let strings = app_strings.get_elements_by_tag_name(&JStr::from("string"));

				let mut i: i32 = 0;
				while i < strings.get_length() {
					let string_name: JStr = strings
						.item(i)
						.expect("NPE: item is null")
						.get_attributes()
						.expect("NPE: getAttributes() is null")
						.get_named_item(&JStr::from("name"))
						.expect("NPE: getNamedItem(\"name\") is null")
						.get_node_value()
						.expect("NPE: getNodeValue() is null");

					if string_name == app_label_name {
						return strings
							.item(i)
							.expect("NPE: item is null")
							.get_text_content()
							.expect("NPE: getTextContent() is null");
					}
					i += 1;
				}
			} else {
				return app_label_name;
			}
		}
		JStr::from("UNKNOWN")
	}

	fn get_main_activity_name(&self) -> Option<JStr> {
		let mut main_activity_name = self.get_main_activity_name_through_activity_tag();
		if main_activity_name.is_none() {
			main_activity_name = self.get_main_activity_name_through_activity_alias_tag();
		}
		main_activity_name
	}

	fn get_application_name(&self) -> Option<JStr> {
		let application: Element = self
			.manifest()
			.get_elements_by_tag_name(&JStr::from("application"))
			.item(0)
			.map(|n| n.into_element().expect("ClassCastException: Node cannot be cast to Element"))
			.expect("NPE: application element is null");
		if application.has_attribute(&JStr::from("android:name")) {
			return Some(application.get_attribute(&JStr::from("android:name")));
		}
		None
	}

	fn get_main_activity_name_through_activity_alias_tag(&self) -> Option<JStr> {
		let activity_alias_nodes = self.manifest().get_elements_by_tag_name(&JStr::from("activity-alias"));
		let mut i: i32 = 0;
		while i < activity_alias_nodes.get_length() {
			let activity_element: Option<Element> = activity_alias_nodes
				.item(i)
				.map(|n| n.into_element().expect("ClassCastException: Node cannot be cast to Element"));
			if self.is_main_activity_element(activity_element.as_ref().expect("NPE: activity element is null")) {
				return Some(
					activity_element.expect("NPE").get_attribute(&JStr::from("android:targetActivity")),
				);
			}
			i += 1;
		}
		None
	}

	fn get_main_activity_name_through_activity_tag(&self) -> Option<JStr> {
		let activity_nodes = self.manifest().get_elements_by_tag_name(&JStr::from("activity"));
		let mut i: i32 = 0;
		while i < activity_nodes.get_length() {
			let activity_element: Option<Element> = activity_nodes
				.item(i)
				.map(|n| n.into_element().expect("ClassCastException: Node cannot be cast to Element"));
			if self.is_main_activity_element(activity_element.as_ref().expect("NPE: activity element is null")) {
				return Some(activity_element.expect("NPE").get_attribute(&JStr::from("android:name")));
			}
			i += 1;
		}
		None
	}

	fn is_main_activity_element(&self, element: &Element) -> bool {
		let intent_filter_nodes = element.get_elements_by_tag_name(&JStr::from("intent-filter"));
		let mut j: i32 = 0;
		while j < intent_filter_nodes.get_length() {
			let intent_filter_element: Element = intent_filter_nodes
				.item(j)
				.map(|n| n.into_element().expect("ClassCastException: Node cannot be cast to Element"))
				.expect("NPE: intent-filter element is null");
			let action_nodes = intent_filter_element.get_elements_by_tag_name(&JStr::from("action"));
			let category_nodes = intent_filter_element.get_elements_by_tag_name(&JStr::from("category"));

			let mut is_main_action = false;
			let mut is_launcher_category = false;

			let mut k: i32 = 0;
			while k < action_nodes.get_length() {
				let action_element: Element = action_nodes
					.item(k)
					.map(|n| n.into_element().expect("ClassCastException: Node cannot be cast to Element"))
					.expect("NPE: action element is null");
				let action_name = action_element.get_attribute(&JStr::from("android:name"));
				if action_name == "android.intent.action.MAIN" {
					is_main_action = true;
					break;
				}
				k += 1;
			}

			let mut k: i32 = 0;
			while k < category_nodes.get_length() {
				let category_element: Element = category_nodes
					.item(k)
					.map(|n| n.into_element().expect("ClassCastException: Node cannot be cast to Element"))
					.expect("NPE: category element is null");
				let category_name = category_element.get_attribute(&JStr::from("android:name"));
				if category_name == "android.intent.category.LAUNCHER" {
					is_launcher_category = true;
					break;
				}
				k += 1;
			}

			if is_main_action && is_launcher_category {
				return true;
			}
			j += 1;
		}
		false
	}

	fn parse_xml(&self, xml_content: &JStr) -> Document {
		match java_try(|| {
			// try-with-resources: the stream is closed when it goes out of scope.
			let mut xml_stream = ByteArrayInputStream::new(get_bytes(xml_content, Charset::UTF_8));
			let document = self.security.get().parse_xml(&mut xml_stream);
			document.get_document_element().normalize();
			Ok(document)
		}) {
			Ok(document) => document,
			Err(e) if e.is_instance_of(&EXCEPTION) => exceptions::throw(jadx_runtime_exception::new_string_throwable(
				Some(JStr::from("Can not parse xml content")),
				Some(e),
			)),
			// non-Exception throwables (Errors) propagate
			Err(e) => exceptions::throw(e),
		}
	}

	fn parse_app_strings(&self, app_strings: Option<&ResContainer>) -> Option<Document> {
		let app_strings = match app_strings {
			None => return None,
			Some(app_strings) => app_strings,
		};
		let content = app_strings.get_text().get().get_code_str();
		Some(self.parse_xml(&content))
	}

	fn parse_android_manifest(
		&self,
		android_manifest: Option<&ResourceFile>,
		load_content: impl FnOnce(&ResourceFile) -> ResContainer,
	) -> Option<Document> {
		let android_manifest = match android_manifest {
			None => return None,
			Some(android_manifest) => android_manifest,
		};
		let content = load_content(android_manifest).get_text().get().get_code_str();
		Some(self.parse_xml(&content))
	}

	/// Deref of the `androidManifest` field (Java NPEs if it is null).
	fn manifest(&self) -> &Document {
		self.android_manifest.as_ref().expect("NPE: androidManifest is null")
	}
}
