// Ported from jadx-cli/src/main/java/jadx/cli/commands/CommandPlugins.java

use jadx_core::api::plugins::jadx_plugin_info::JadxPluginInfo;
use jadx_core::core::utils::string_utils;
use jadx_java::java::util::HashSet;
use jadx_java::java::{JList, JStr, JStrBuilder};

use crate::cli::commands::i_command::ICommand;
use crate::cli::j_commander_wrapper::JCommanderWrapper;
use crate::ext::jcommander::{
    FieldType, JCommander, JCommanderObject, Parameter, ParameterAnnotation, ParameterField, Parameters,
};
use jadx_java::java::reflect::JValue;
use crate::cli::log_helper;
use crate::cli::log_helper::LogLevelEnum;

// JAVA: `JCommander` (com.beust.jcommander) has no TYPES.tsv row; the name is left unresolved, like
// in `i_command.rs` (see guide_gaps). `JadxPluginsTools`, `JadxPluginsList`,
// `JadxPluginListEntry`, `JadxPluginMetadata`, `JadxPluginUpdate` live in jadx-plugins-tools, which
// is outside port scope v1 (no port-map.tsv / TYPES.tsv rows): their names are left unresolved and
// every `getInstance()` call site calls `unsupported`, which exits with an error.
// JAVA: the getter signatures used on those unresolved types are unverified until jadx-plugins-tools
// has TYPES.tsv rows. Nullability follows the Java source: `JadxPluginMetadata.getVersion()` /
// `getRequiredJadxVersion()` and `JadxPluginUpdate.getOldVersion()` / `getNewVersion()` are
// `@Nullable` (rendered as `Option<JStr>`); the other getters are assumed non-null `JStr`.

/// Java `@Parameters(commandDescription = "manage jadx plugins") class CommandPlugins implements ICommand`.
///
/// The `@Parameter` annotations (names, description, defaultValueDescription, help) are JCommander
/// metadata; they are recorded on each field as comments and are not interpreted here.
#[derive(Default)]
pub struct CommandPlugins {
    /// `@Parameter(names = { "-i", "--install" }, description = "install plugin with locationId", defaultValueDescription = "<locationId>")`
    pub(crate) install: Option<JStr>,

    /// `@Parameter(names = { "-j", "--install-jar" }, description = "install plugin from jar file", defaultValueDescription = "<path-to.jar>")`
    pub(crate) install_jar: Option<JStr>,

    /// `@Parameter(names = { "-l", "--list" }, description = "list installed plugins")`
    pub(crate) list: bool,

    /// `@Parameter(names = { "-a", "--available" }, description = "list available plugins from jadx-plugins-list (aka marketplace)")`
    pub(crate) available: bool,

    /// `@Parameter(names = { "-u", "--update" }, description = "update installed plugins")`
    pub(crate) update: bool,

    /// `@Parameter(names = { "--uninstall" }, description = "uninstall plugin with pluginId", defaultValueDescription = "<pluginId>")`
    pub(crate) uninstall: Option<JStr>,

    /// `@Parameter(names = { "--disable" }, description = "disable plugin with pluginId", defaultValueDescription = "<pluginId>")`
    pub(crate) disable: Option<JStr>,

    /// `@Parameter(names = { "--enable" }, description = "enable plugin with pluginId", defaultValueDescription = "<pluginId>")`
    pub(crate) enable: Option<JStr>,

    /// `@Parameter(names = { "--list-all" }, description = "list all plugins including bundled and dropins")`
    pub(crate) list_all: bool,

    /// `@Parameter(names = { "--list-versions" }, description = "fetch latest versions of plugin from locationId (will download all artefacts, limited to 10)", defaultValueDescription = "<locationId>")`
    pub(crate) list_versions: Option<JStr>,

    /// `@Parameter(names = { "-h", "--help" }, description = "print this help", help = true)`
    /// Java initializer: `= false`.
    pub(crate) print_help: bool,
}

/// JCommander's reflective view of the `@Parameter` fields (declaration order) and of
/// `@Parameters(commandDescription = "manage jadx plugins")`.
static COMMAND_PLUGINS_FIELDS: [ParameterField; 11] = [
    ParameterField {
        name: "install",
        field_type: FieldType::String,
        annotation: ParameterAnnotation::Parameter(Parameter {
            names: &["-i", "--install"],
            description: "install plugin with locationId",
            default_value_description: "<locationId>",
            ..Parameter::DEFAULT
        }),
    },
    ParameterField {
        name: "installJar",
        field_type: FieldType::String,
        annotation: ParameterAnnotation::Parameter(Parameter {
            names: &["-j", "--install-jar"],
            description: "install plugin from jar file",
            default_value_description: "<path-to.jar>",
            ..Parameter::DEFAULT
        }),
    },
    ParameterField {
        name: "list",
        field_type: FieldType::Boolean,
        annotation: ParameterAnnotation::Parameter(Parameter {
            names: &["-l", "--list"],
            description: "list installed plugins",
            ..Parameter::DEFAULT
        }),
    },
    ParameterField {
        name: "available",
        field_type: FieldType::Boolean,
        annotation: ParameterAnnotation::Parameter(Parameter {
            names: &["-a", "--available"],
            description: "list available plugins from jadx-plugins-list (aka marketplace)",
            ..Parameter::DEFAULT
        }),
    },
    ParameterField {
        name: "update",
        field_type: FieldType::Boolean,
        annotation: ParameterAnnotation::Parameter(Parameter {
            names: &["-u", "--update"],
            description: "update installed plugins",
            ..Parameter::DEFAULT
        }),
    },
    ParameterField {
        name: "uninstall",
        field_type: FieldType::String,
        annotation: ParameterAnnotation::Parameter(Parameter {
            names: &["--uninstall"],
            description: "uninstall plugin with pluginId",
            default_value_description: "<pluginId>",
            ..Parameter::DEFAULT
        }),
    },
    ParameterField {
        name: "disable",
        field_type: FieldType::String,
        annotation: ParameterAnnotation::Parameter(Parameter {
            names: &["--disable"],
            description: "disable plugin with pluginId",
            default_value_description: "<pluginId>",
            ..Parameter::DEFAULT
        }),
    },
    ParameterField {
        name: "enable",
        field_type: FieldType::String,
        annotation: ParameterAnnotation::Parameter(Parameter {
            names: &["--enable"],
            description: "enable plugin with pluginId",
            default_value_description: "<pluginId>",
            ..Parameter::DEFAULT
        }),
    },
    ParameterField {
        name: "listAll",
        field_type: FieldType::Boolean,
        annotation: ParameterAnnotation::Parameter(Parameter {
            names: &["--list-all"],
            description: "list all plugins including bundled and dropins",
            ..Parameter::DEFAULT
        }),
    },
    ParameterField {
        name: "listVersions",
        field_type: FieldType::String,
        annotation: ParameterAnnotation::Parameter(Parameter {
            names: &["--list-versions"],
            description: "fetch latest versions of plugin from locationId (will download all artefacts, limited to 10)",
            default_value_description: "<locationId>",
            ..Parameter::DEFAULT
        }),
    },
    ParameterField {
        name: "printHelp",
        field_type: FieldType::Boolean,
        annotation: ParameterAnnotation::Parameter(Parameter {
            names: &["-h", "--help"],
            description: "print this help",
            help: true,
            ..Parameter::DEFAULT
        }),
    },
];

fn opt_str_jvalue(v: &Option<JStr>) -> JValue {
    match v {
        Some(s) => JValue::Str(s.clone()),
        None => JValue::Null,
    }
}

fn jvalue_opt_str(v: JValue) -> Option<JStr> {
    match v {
        JValue::Str(s) => Some(s),
        JValue::Null => None,
        other => unreachable!("String field set to {:?}", other),
    }
}

fn jvalue_bool(v: JValue) -> bool {
    match v {
        JValue::Bool(b) => b,
        other => unreachable!("boolean field set to {:?}", other),
    }
}

impl JCommanderObject for CommandPlugins {
    fn parameter_fields(&self) -> &'static [ParameterField] {
        &COMMAND_PLUGINS_FIELDS
    }

    fn jc_get(&self, name: &str) -> JValue {
        match name {
            "install" => opt_str_jvalue(&self.install),
            "installJar" => opt_str_jvalue(&self.install_jar),
            "list" => JValue::Bool(self.list),
            "available" => JValue::Bool(self.available),
            "update" => JValue::Bool(self.update),
            "uninstall" => opt_str_jvalue(&self.uninstall),
            "disable" => opt_str_jvalue(&self.disable),
            "enable" => opt_str_jvalue(&self.enable),
            "listAll" => JValue::Bool(self.list_all),
            "listVersions" => opt_str_jvalue(&self.list_versions),
            "printHelp" => JValue::Bool(self.print_help),
            _ => unreachable!("CommandPlugins has no field {}", name),
        }
    }

    fn jc_set(&mut self, name: &str, v: JValue) {
        match name {
            "install" => self.install = jvalue_opt_str(v),
            "installJar" => self.install_jar = jvalue_opt_str(v),
            "list" => self.list = jvalue_bool(v),
            "available" => self.available = jvalue_bool(v),
            "update" => self.update = jvalue_bool(v),
            "uninstall" => self.uninstall = jvalue_opt_str(v),
            "disable" => self.disable = jvalue_opt_str(v),
            "enable" => self.enable = jvalue_opt_str(v),
            "listAll" => self.list_all = jvalue_bool(v),
            "listVersions" => self.list_versions = jvalue_opt_str(v),
            "printHelp" => self.print_help = jvalue_bool(v),
            _ => unreachable!("CommandPlugins has no field {}", name),
        }
    }

    fn parameters_annotation(&self) -> Option<Parameters> {
        Some(Parameters { command_description: "manage jadx plugins" })
    }
}

impl ICommand for CommandPlugins {
    fn name(&self) -> JStr {
        JStr::from("plugins")
    }

    // JAVA: @SuppressWarnings("UnnecessaryReturnStatement")
    #[allow(unreachable_code)] // jadx-plugins-tools calls are `unsupported` (not in port scope)
    fn process(&self, jcw: &JCommanderWrapper, sub_commander: &JCommander) {
        if self.print_help {
            jcw.print_usage_j_commander(sub_commander);
            return;
        }
        // JAVA: `new HashSet<>(coll)` (JDK 25) is `HashMap.newHashMap(max(n, 12))`, i.e. initial
        // capacity `(int) Math.ceil(max(n, 12) / 0.75)`, which fixes the iteration order printed
        // below: `HashSet::with_capacity(..)`, then `add` each element in the source collection's order.
        let mut unknown_options: HashSet<JStr> = {
            // JAVA: `new HashSet<>(coll)` presizes to `(int) Math.ceil(max(n, 12) / 0.75)` (JDK 25).
            let coll = sub_commander.get_unknown_options();
            let cap = ((std::cmp::max(coll.len(), 12) as f64) / 0.75f64).ceil() as usize;
            let mut set = HashSet::with_capacity(cap);
            for o in coll {
                set.add(o);
            }
            set
        };
        let verbose = unknown_options.remove(&JStr::from("-v")) || unknown_options.remove(&JStr::from("--verbose"));
        log_helper::set_log_level(if verbose { LogLevelEnum::DEBUG } else { LogLevelEnum::INFO });

        if !unknown_options.is_empty() {
            let mut sb = JStrBuilder::new();
            sb.append_str("Error: found unknown options: ");
            // AbstractCollection.toString: "[a, b]" in HashSet (Java) iteration order
            sb.append_str("[");
            let mut first = true;
            for opt in unknown_options.iter() {
                if !first {
                    sb.append_str(", ");
                }
                first = false;
                sb.append(opt);
            }
            sb.append_str("]");
            println!("{}", sb.build());
        }

        if let Some(install) = &self.install {
            self.install_plugin(install);
            return;
        }
        if let Some(install_jar) = &self.install_jar {
            self.install_plugin(&JStr::from("file:").concat(install_jar));
            return;
        }
        if let Some(uninstall) = &self.uninstall {
            let _ = uninstall;
            let uninstalled: bool =
                unsupported("CommandPlugins.java:92: JadxPluginsTools.getInstance().uninstall(..): jadx-plugins-tools not in port scope");
            println!("{}", if uninstalled { "Uninstalled" } else { "Plugin not found" });
            return;
        }
        if self.update {
            let updates: JList<JadxPluginUpdate> =
                unsupported("CommandPlugins.java:97: JadxPluginsTools.getInstance().updateAll(): jadx-plugins-tools not in port scope");
            if updates.is_empty() {
                println!("No updates");
            } else {
                println!("Installed updates: {}", updates.len());
                for update in updates.iter() {
                    let mut sb = JStrBuilder::new();
                    sb.append_str("  ");
                    sb.append(&update.get_plugin_id());
                    sb.append_str(": ");
                    // JAVA: string concat of a nullable version renders "null"
                    match update.get_old_version() {
                        Some(v) => sb.append(&v),
                        None => sb.append_str("null"),
                    };
                    sb.append_str(" -> ");
                    match update.get_new_version() {
                        Some(v) => sb.append(&v),
                        None => sb.append_str("null"),
                    };
                    println!("{}", sb.build());
                }
            }
            return;
        }
        if self.list {
            let installed: JList<JadxPluginMetadata> =
                unsupported("CommandPlugins.java:109: JadxPluginsTools.getInstance().getInstalled(): jadx-plugins-tools not in port scope");
            print_plugins(&installed);
            return;
        }
        if self.list_all {
            print_all_plugins();
            return;
        }
        if let Some(list_versions) = &self.list_versions {
            self.print_versions(list_versions, 10);
            return;
        }
        if self.available {
            let available_list: JList<JadxPluginListEntry> =
                unsupported("CommandPlugins.java:121: JadxPluginsList.getInstance().get(): jadx-plugins-tools not in port scope");
            println!("Available plugins: {}", available_list.len());
            for plugin in available_list.iter() {
                let mut sb = JStrBuilder::new();
                sb.append_str(" - ");
                sb.append(&plugin.get_name());
                sb.append_str(": ");
                sb.append(&plugin.get_description());
                sb.append_str(" (");
                sb.append(&plugin.get_location_id());
                sb.append_str(")");
                println!("{}", sb.build());
            }
            return;
        }

        if let Some(disable) = &self.disable {
            let changed: bool = {
                let _ = disable;
                unsupported("CommandPlugins.java:131: JadxPluginsTools.getInstance().changeDisabledStatus(disable, true): jadx-plugins-tools not in port scope")
            };
            if changed {
                println!("Plugin '{}' disabled.", disable);
            } else {
                println!("Plugin '{}' already disabled.", disable);
            }
            return;
        }
        if let Some(enable) = &self.enable {
            let changed: bool = {
                let _ = enable;
                unsupported("CommandPlugins.java:139: JadxPluginsTools.getInstance().changeDisabledStatus(enable, false): jadx-plugins-tools not in port scope")
            };
            if changed {
                println!("Plugin '{}' enabled.", enable);
            } else {
                println!("Plugin '{}' already enabled.", enable);
            }
            return;
        }
    }
}

/// jadx-rs: stands in for every jadx-plugins-tools call. Plugin management (install, list,
/// update, ...) is not ported, so instead of panicking this reports that and exits with code 1,
/// like Java jadx-cli does when a command fails. `java_site` names the Java call it replaces.
fn unsupported(java_site: &str) -> ! {
    let _ = java_site;
    eprintln!("ERROR - plugin management is not supported in jadx-rs (jadx-plugins-tools is not ported)");
    std::process::exit(1)
}

/// Java `private static void printPlugins(List<JadxPluginMetadata> installed)`.
fn print_plugins(installed: &JList<JadxPluginMetadata>) {
    println!("Installed plugins: {}", installed.len());
    for plugin in installed.iter() {
        let mut sb = JStrBuilder::new();
        sb.append_str(" - ");
        sb.append(&plugin.get_plugin_id());
        let version: Option<JStr> = plugin.get_version();
        if let Some(version) = &version {
            sb.append_str(" (");
            sb.append(version);
            sb.append_char(b')' as u16);
        }
        if plugin.is_disabled() {
            sb.append_str(" (disabled)");
        }
        sb.append_str(" - ");
        sb.append(&plugin.get_name());
        sb.append_str(": ");
        sb.append(&format_description(&plugin.get_description()));
        println!("{}", sb.build());
    }
}

impl CommandPlugins {
    /// Java `private void printVersions(String locationId, int limit)`.
    #[allow(unreachable_code)] // jadx-plugins-tools calls are `unsupported` (not in port scope)
    fn print_versions(&self, location_id: &JStr, limit: i32) {
        println!("Loading ...");
        let versions: JList<JadxPluginMetadata> = {
            let _ = (location_id, limit);
            unsupported("CommandPlugins.java:168: JadxPluginsTools.getInstance().getVersionsByLocation(locationId, 1, limit): jadx-plugins-tools not in port scope")
        };
        if versions.is_empty() {
            println!("No versions found");
            return;
        }
        let plugin = &versions[0];
        let mut header = JStrBuilder::new();
        header.append_str("Versions for plugin id: ");
        header.append(&plugin.get_plugin_id());
        println!("{}", header.build());
        for version in versions.iter() {
            let mut sb = JStrBuilder::new();
            sb.append_str(" - ");
            // JAVA: StringBuilder.append(String) of a nullable version appends "null"
            match version.get_version() {
                Some(v) => sb.append(&v),
                None => sb.append_str("null"),
            };
            let req_ver: Option<JStr> = version.get_required_jadx_version();
            if string_utils::not_blank(req_ver.as_ref()) {
                sb.append_str(", require jadx: ");
                sb.append(req_ver.as_ref().expect("NPE: reqVer"));
            }
            println!("{}", sb.build());
        }
    }
}

/// Java `private static void printAllPlugins()`.
#[allow(unreachable_code)] // jadx-plugins-tools calls are `unsupported` (not in port scope)
fn print_all_plugins() {
    let installed: JList<JadxPluginMetadata> =
        unsupported("CommandPlugins.java:186: JadxPluginsTools.getInstance().getInstalled(): jadx-plugins-tools not in port scope");
    print_plugins(&installed);
    let mut installed_set: HashSet<JStr> = HashSet::new();
    for p in installed.iter() {
        installed_set.add(p.get_plugin_id());
    }

    let plugins: JList<JadxPluginInfo> =
        unsupported("CommandPlugins.java:190: JadxPluginsTools.getInstance().getAllPluginsInfo(): jadx-plugins-tools not in port scope");
    println!("Other plugins: {}", plugins.len());
    for plugin in plugins.iter() {
        if !installed_set.contains(plugin.get_plugin_id()) {
            let mut sb = JStrBuilder::new();
            sb.append_str(" - ");
            sb.append(plugin.get_plugin_id());
            sb.append_str(" - ");
            sb.append(plugin.get_name());
            sb.append_str(": ");
            sb.append(&format_description(plugin.get_description()));
            println!("{}", sb.build());
        }
    }
}

/// Java `private static String formatDescription(String desc)`.
fn format_description(desc: &JStr) -> JStr {
    let mut desc = desc.clone();
    if desc.contains(&JStr::from("\n")) {
        // remove new lines
        desc = replace_all_linebreaks(&desc, &JStr::from(" "));
    }
    let max_len: i32 = 512;
    if desc.len_utf16() as i32 > max_len {
        // truncate very long descriptions
        desc = desc.substring(0, max_len).concat(&JStr::from(" ..."));
    }
    desc
}

/// `s.replaceAll("\\R+", repl)`: `\R` is `\r\n` or one of `[\n\u000B\f\r\u0085\u2028\u2029]`,
/// so `\R+` matches every maximal run of those units.
fn replace_all_linebreaks(s: &JStr, repl: &JStr) -> JStr {
    let is_linebreak = |c: u16| matches!(c, 0x0A | 0x0B | 0x0C | 0x0D | 0x85 | 0x2028 | 0x2029);
    let mut out: Vec<u16> = Vec::new();
    let mut in_run = false;
    for c in s.units().iter() {
        if is_linebreak(c) {
            if !in_run {
                out.extend(repl.units().iter());
                in_run = true;
            }
        } else {
            out.push(c);
            in_run = false;
        }
    }
    JStr::from_utf16(&out)
}

impl CommandPlugins {
    /// Java `private void installPlugin(String locationId)`.
    #[allow(unreachable_code)] // jadx-plugins-tools calls are `unsupported` (not in port scope)
    fn install_plugin(&self, location_id: &JStr) {
        let plugin: JadxPluginMetadata = {
            let _ = location_id;
            unsupported("CommandPlugins.java:215: JadxPluginsTools.getInstance().install(locationId): jadx-plugins-tools not in port scope")
        };
        let mut sb = JStrBuilder::new();
        sb.append_str("Plugin installed: ");
        sb.append(&plugin.get_plugin_id());
        sb.append_str(":");
        // JAVA: string concat of a nullable version renders "null"
        match plugin.get_version() {
            Some(v) => sb.append(&v),
            None => sb.append_str("null"),
        };
        println!("{}", sb.build());
    }
}

// JAVA: jadx-plugins-tools types (`jadx.plugins.tools.data.*`). The module is outside port scope
// (PORTING.md "External libraries": call sites call `unsupported`), so they are uninhabited stand-ins
// (the `java::ext::gui` pattern) carrying only the getters this file calls, with the Java
// nullability; no value of them can exist, so the bodies are unreachable.

/// `jadx.plugins.tools.data.JadxPluginMetadata` (uninhabited stand-in).
pub enum JadxPluginMetadata {}

impl JadxPluginMetadata {
    pub fn get_plugin_id(&self) -> JStr {
        match *self {}
    }
    /// `@Nullable String getVersion()`.
    pub fn get_version(&self) -> Option<JStr> {
        match *self {}
    }
    /// `@Nullable String getRequiredJadxVersion()`.
    pub fn get_required_jadx_version(&self) -> Option<JStr> {
        match *self {}
    }
    pub fn is_disabled(&self) -> bool {
        match *self {}
    }
    pub fn get_name(&self) -> JStr {
        match *self {}
    }
    pub fn get_description(&self) -> JStr {
        match *self {}
    }
}

/// `jadx.plugins.tools.data.JadxPluginUpdate` (uninhabited stand-in).
pub enum JadxPluginUpdate {}

impl JadxPluginUpdate {
    pub fn get_plugin_id(&self) -> JStr {
        match *self {}
    }
    /// `@Nullable String getOldVersion()`.
    pub fn get_old_version(&self) -> Option<JStr> {
        match *self {}
    }
    /// `@Nullable String getNewVersion()`.
    pub fn get_new_version(&self) -> Option<JStr> {
        match *self {}
    }
}

/// `jadx.plugins.tools.data.JadxPluginListEntry` (uninhabited stand-in).
pub enum JadxPluginListEntry {}

impl JadxPluginListEntry {
    pub fn get_name(&self) -> JStr {
        match *self {}
    }
    pub fn get_description(&self) -> JStr {
        match *self {}
    }
    pub fn get_location_id(&self) -> JStr {
        match *self {}
    }
}
