//! Port of jadx-core/src/test/java/jadx/core/xmlgen/ResXmlGenTest.java

use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::api::security::i_jadx_security::IJadxSecurity;
use jadx_core::api::security::impl_::jadx_security::JadxSecurity;
use jadx_core::api::security::jadx_security_flag;
use jadx_core::core::xmlgen::binary_xml_strings::BinaryXMLStrings;
use jadx_core::core::xmlgen::entry::raw_named_value::RawNamedValue;
use jadx_core::core::xmlgen::entry::raw_value::RawValue;
use jadx_core::core::xmlgen::entry::resource_entry::ResourceEntry;
use jadx_core::core::xmlgen::entry::values_parser::ValuesParser;
use jadx_core::core::xmlgen::manifest_attributes::ManifestAttributes;
use jadx_core::core::xmlgen::res_container::ResContainer;
use jadx_core::core::xmlgen::res_xml_gen::ResXmlGen;
use jadx_core::core::xmlgen::resource_storage::ResourceStorage;
use jadx_core::ir::Shared;
use jadx_core::java::JStr;

/// Java fields `args`, `security`, `manifestAttributes` plus `@BeforeEach init()`.
struct Fixture {
	args: JadxArgs,
	security: Shared<dyn IJadxSecurity>,
	manifest_attributes: ManifestAttributes,
}

impl Fixture {
	fn new() -> Fixture {
		let mut args = JadxArgs::new();
		let security: Shared<dyn IJadxSecurity> =
			Shared::new(JadxSecurity::new_set(jadx_security_flag::all())).upcast(|a| a as _);
		let manifest_attributes = ManifestAttributes::new(security.clone());
		// @BeforeEach init()
		args.set_code_new_line_str(JStr::from("\n"));
		Fixture { args, security, manifest_attributes }
	}

	fn entry(id: i32, type_name: &str, key_name: &str) -> ResourceEntry {
		ResourceEntry::new(
			id,
			JStr::from("jadx.gui.app"),
			JStr::from(type_name),
			JStr::from(key_name),
			JStr::from(""),
		)
	}

	fn make_resources_xml(&self, res_storage: &ResourceStorage, strings: Option<BinaryXMLStrings>) -> Vec<ResContainer> {
		let mut vp = ValuesParser::new(strings, std::sync::Arc::new(res_storage.get_resources_names()));
		let mut res_xml_gen = ResXmlGen::new(res_storage, &mut vp, &self.manifest_attributes);
		res_xml_gen.make_resources_xml(&self.args).into_iter().collect()
	}
}

/// `files.get(0).getText().toString()`
fn text(file: &ResContainer) -> String {
	file.get_text().get().get_code_str().to_string()
}

/// Java: jadx.core.xmlgen.ResXmlGenTest#testSimpleAttr
#[test]
fn test_simple_attr() {
	let f = Fixture::new();
	let mut res_storage = ResourceStorage::new(f.security.clone());
	let mut re = Fixture::entry(2130903103, "attr", "size");
	re.set_named_values(vec![RawNamedValue::new(16777216, RawValue::new(16, 64))]);
	res_storage.add(Shared::new(re));

	let files = f.make_resources_xml(&res_storage, None);

	assert_eq!(files.len(), 1);
	assert_eq!(files[0].get_name().to_string(), "res/values/attrs.xml");
	assert_eq!(
		text(&files[0]),
		"<?xml version=\"1.0\" encoding=\"utf-8\"?>\n".to_string()
			+ "<resources>\n"
			+ "    <attr name=\"size\" format=\"dimension\">\n"
			+ "    </attr>\n"
			+ "</resources>"
	);
}

/// Java: jadx.core.xmlgen.ResXmlGenTest#testAttrEnum
#[test]
fn test_attr_enum() {
	let f = Fixture::new();
	let mut res_storage = ResourceStorage::new(f.security.clone());
	let mut re = Fixture::entry(2130903103, "attr", "size");
	re.set_named_values(vec![
		RawNamedValue::new(0x01000000, RawValue::new(16, 65536)),
		RawNamedValue::new(0x01040000, RawValue::new(16, 1)),
	]);
	res_storage.add(Shared::new(re));

	let files = f.make_resources_xml(&res_storage, None);

	assert_eq!(files.len(), 1);
	assert_eq!(files[0].get_name().to_string(), "res/values/attrs.xml");
	assert_eq!(
		text(&files[0]),
		"<?xml version=\"1.0\" encoding=\"utf-8\"?>\n".to_string()
			+ "<resources>\n"
			+ "    <attr name=\"size\">\n"
			+ "        <enum name=\"android:string.cancel\" value=\"1\" />\n"
			+ "    </attr>\n"
			+ "</resources>"
	);
}

/// Java: jadx.core.xmlgen.ResXmlGenTest#testAttrFlag
#[test]
fn test_attr_flag() {
	let f = Fixture::new();
	let mut res_storage = ResourceStorage::new(f.security.clone());
	let mut re = Fixture::entry(2130903103, "attr", "size");
	re.set_named_values(vec![
		RawNamedValue::new(0x01000000, RawValue::new(16, 131072)),
		RawNamedValue::new(0x01040000, RawValue::new(16, 1)),
	]);
	res_storage.add(Shared::new(re));

	let files = f.make_resources_xml(&res_storage, None);

	assert_eq!(files.len(), 1);
	assert_eq!(files[0].get_name().to_string(), "res/values/attrs.xml");
	assert_eq!(
		text(&files[0]),
		"<?xml version=\"1.0\" encoding=\"utf-8\"?>\n".to_string()
			+ "<resources>\n"
			+ "    <attr name=\"size\">\n"
			+ "        <flag name=\"android:string.cancel\" value=\"1\" />\n"
			+ "    </attr>\n"
			+ "</resources>"
	);
}

/// Java: jadx.core.xmlgen.ResXmlGenTest#testAttrMin
#[test]
fn test_attr_min() {
	let f = Fixture::new();
	let mut res_storage = ResourceStorage::new(f.security.clone());
	let mut re = Fixture::entry(2130903103, "attr", "size");
	re.set_named_values(vec![
		RawNamedValue::new(16777216, RawValue::new(16, 4)),
		RawNamedValue::new(16777217, RawValue::new(16, 1)),
	]);
	res_storage.add(Shared::new(re));

	let files = f.make_resources_xml(&res_storage, None);

	assert_eq!(files.len(), 1);
	assert_eq!(files[0].get_name().to_string(), "res/values/attrs.xml");
	assert_eq!(
		text(&files[0]),
		"<?xml version=\"1.0\" encoding=\"utf-8\"?>\n".to_string()
			+ "<resources>\n"
			+ "    <attr name=\"size\" format=\"integer\" min=\"1\">\n"
			+ "    </attr>\n"
			+ "</resources>"
	);
}

/// Java: jadx.core.xmlgen.ResXmlGenTest#testStyle
#[test]
fn test_style() {
	let f = Fixture::new();
	let mut res_storage = ResourceStorage::new(f.security.clone());
	let mut re = Fixture::entry(2130903103, "style", "JadxGui");
	re.set_named_values(vec![RawNamedValue::new(16842836, RawValue::new(1, 17170445))]);
	res_storage.add(Shared::new(re));

	let mut re = Fixture::entry(2130903104, "style", "JadxGui.Dialog");
	re.set_parent_ref(2130903103);
	re.set_named_values(Vec::new());
	res_storage.add(Shared::new(re));

	let files = f.make_resources_xml(&res_storage, None);

	assert_eq!(files.len(), 1);
	assert_eq!(files[0].get_name().to_string(), "res/values/styles.xml");
	assert_eq!(
		text(&files[0]),
		"<?xml version=\"1.0\" encoding=\"utf-8\"?>\n".to_string()
			+ "<resources>\n"
			+ "    <style name=\"JadxGui\" parent=\"\">\n"
			+ "        <item name=\"android:windowBackground\">@android:color/transparent</item>\n"
			+ "    </style>\n"
			+ "    <style name=\"JadxGui.Dialog\" parent=\"@style/JadxGui\">\n"
			+ "    </style>\n"
			+ "</resources>"
	);
}

/// Java: jadx.core.xmlgen.ResXmlGenTest#testString
#[test]
fn test_string() {
	let f = Fixture::new();
	let mut res_storage = ResourceStorage::new(f.security.clone());
	let mut re = Fixture::entry(2130903103, "string", "app_name");
	re.set_simple_value(RawValue::new(3, 0));
	re.set_named_values(Vec::new());
	res_storage.add(Shared::new(re));

	let mut strings = BinaryXMLStrings::new();
	strings.put(0, JStr::from("Jadx Decompiler App"));
	let files = f.make_resources_xml(&res_storage, Some(strings));

	assert_eq!(files.len(), 1);
	assert_eq!(files[0].get_name().to_string(), "res/values/strings.xml");
	assert_eq!(
		text(&files[0]),
		"<?xml version=\"1.0\" encoding=\"utf-8\"?>\n".to_string()
			+ "<resources>\n"
			+ "    <string name=\"app_name\">Jadx Decompiler App</string>\n"
			+ "</resources>"
	);
}

/// Java: jadx.core.xmlgen.ResXmlGenTest#testStringFormattedFalse
#[test]
fn test_string_formatted_false() {
	let f = Fixture::new();
	let mut res_storage = ResourceStorage::new(f.security.clone());
	let mut re = Fixture::entry(2130903103, "string", "app_name");
	re.set_simple_value(RawValue::new(3, 0));
	re.set_named_values(Vec::new());
	res_storage.add(Shared::new(re));

	let mut strings = BinaryXMLStrings::new();
	strings.put(0, JStr::from("%s at %s"));
	let files = f.make_resources_xml(&res_storage, Some(strings));

	assert_eq!(files.len(), 1);
	assert_eq!(files[0].get_name().to_string(), "res/values/strings.xml");
	assert_eq!(
		text(&files[0]),
		"<?xml version=\"1.0\" encoding=\"utf-8\"?>\n".to_string()
			+ "<resources>\n"
			+ "    <string name=\"app_name\" formatted=\"false\">%s at %s</string>\n"
			+ "</resources>"
	);
}

/// Java: jadx.core.xmlgen.ResXmlGenTest#testArrayEscape
#[test]
fn test_array_escape() {
	let f = Fixture::new();
	let mut res_storage = ResourceStorage::new(f.security.clone());
	let mut re = Fixture::entry(2130903103, "array", "single_quote_escape_sample");
	re.set_named_values(vec![RawNamedValue::new(16777216, RawValue::new(3, 0))]);
	res_storage.add(Shared::new(re));

	let mut strings = BinaryXMLStrings::new();
	strings.put(0, JStr::from("Let's go"));
	let files = f.make_resources_xml(&res_storage, Some(strings));

	assert_eq!(files.len(), 1);
	assert_eq!(files[0].get_name().to_string(), "res/values/arrays.xml");
	assert_eq!(
		text(&files[0]),
		"<?xml version=\"1.0\" encoding=\"utf-8\"?>\n".to_string()
			+ "<resources>\n"
			+ "    <array name=\"single_quote_escape_sample\">\n"
			+ "        <item>Let\\'s go</item>\n"
			+ "    </array>\n"
			+ "</resources>"
	);
}
