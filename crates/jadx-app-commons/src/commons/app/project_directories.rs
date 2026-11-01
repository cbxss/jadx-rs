//! Hand-written stand-in for `dev.dirs.ProjectDirectories` (directories-jvm, wrapped by
//! io.get-coursier.util:directories-jni), PORTING.md "External libraries" `jadx.commons.app.*`.
//! Only the fields jadx reads (`configDir`, `cacheDir`) are reproduced, for the Linux/BSD (XDG),
//! macOS and Windows branches.

/// `ProjectDirectories` (fields jadx reads).
#[derive(Clone, Debug)]
pub struct ProjectDirectories {
	pub project_path: String,
	pub cache_dir: String,
	pub config_dir: String,
}

impl ProjectDirectories {
	/// `ProjectDirectories.from(qualifier, organization, application, windowsSupplier)`.
	pub fn from(qualifier: &str, organization: &str, application: &str) -> ProjectDirectories {
		if cfg!(any(target_os = "linux", target_os = "freebsd", target_os = "openbsd", target_os = "netbsd")) {
			// case LIN: case BSD:
			let path = trim_lowercase_replace_whitespace(application, "", true);
			let home_dir = user_home();
			let cache_dir =
				default_if_null_or_empty_extended(std::env::var("XDG_CACHE_HOME").ok(), &home_dir, "/.cache/", &path);
			let config_dir =
				default_if_null_or_empty_extended(std::env::var("XDG_CONFIG_HOME").ok(), &home_dir, "/.config/", &path);
			ProjectDirectories { project_path: path, cache_dir, config_dir }
		} else if cfg!(target_os = "macos") {
			// case MAC:
			let path = mac_os_application_path(qualifier, organization, application);
			let home_dir = user_home();
			let cache_dir = format!("{home_dir}/Library/Caches/{path}");
			let config_dir = format!("{home_dir}/Library/Application Support/{path}");
			ProjectDirectories { project_path: path, cache_dir, config_dir }
		} else if cfg!(target_os = "windows") {
			// case WIN:
			let path = windows_application_path(qualifier, organization, application);
			// JAVA: getWinDirs(FOLDERID_RoamingAppData, FOLDERID_LocalAppData) queries the shell's
			// known folders; here the environment variables they normally resolve to are read.
			let app_data_roaming = format!("{}\\{path}", std::env::var("APPDATA").unwrap_or_default());
			let app_data_local = format!("{}\\{path}", std::env::var("LOCALAPPDATA").unwrap_or_default());
			let config_dir = format!("{app_data_roaming}\\config");
			let cache_dir = format!("{app_data_local}\\cache");
			ProjectDirectories { project_path: path, cache_dir, config_dir }
		} else {
			// default: throw new UnsupportedOperatingSystemException(..)
			panic!("UnsupportedOperatingSystemException: Project directories are not supported on {}", std::env::consts::OS)
		}
	}
}

/// `Util.macOSApplicationPath(qualifier, organization, application)`.
fn mac_os_application_path(qualifier: &str, organization: &str, application: &str) -> String {
	let mut buf = String::new();
	let is_qualifier_empty = qualifier.is_empty();
	let is_organization_empty = organization.is_empty();
	let is_application_empty = application.is_empty();
	if !is_qualifier_empty {
		buf.push_str(&trim_lowercase_replace_whitespace(qualifier, "-", true));
		if !is_organization_empty || !is_application_empty {
			buf.push('.');
		}
	}
	if !is_organization_empty {
		buf.push_str(&trim_lowercase_replace_whitespace(organization, "-", false));
		if !is_application_empty {
			buf.push('.');
		}
	}
	if !is_application_empty {
		buf.push_str(&trim_lowercase_replace_whitespace(application, "-", false));
	}
	buf
}

/// `Util.windowsApplicationPath(qualifier, organization, application)`.
fn windows_application_path(_qualifier: &str, organization: &str, application: &str) -> String {
	if organization.is_empty() { application.to_string() } else { format!("{organization}\\{application}") }
}

/// `System.getProperty("user.home")`.
// JAVA: the JDK takes the passwd entry's home (falling back to $HOME); std's `home_dir` reads
// $HOME first, then the passwd entry.
fn user_home() -> String {
	#[allow(deprecated)]
	std::env::home_dir().map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| "?".to_string())
}

/// `Util.defaultIfNullOrEmptyExtended(value, homeDir, defaultRelativePath, relativePath)`.
fn default_if_null_or_empty_extended(
	value: Option<String>,
	home_dir: &str,
	default_relative_path: &str,
	relative_path: &str,
) -> String {
	match value {
		Some(v) if !v.is_empty() => format!("{v}/{relative_path}"),
		_ => format!("{home_dir}{default_relative_path}{relative_path}"),
	}
}

/// `Util.trimLowercaseReplaceWhitespace(original, replacement, lowerCase)`.
fn trim_lowercase_replace_whitespace(original: &str, replacement: &str, lower_case: bool) -> String {
	let mut buf = String::new();
	let mut first = true;
	for part in original.trim().split_whitespace() {
		if !first {
			buf.push_str(replacement);
		}
		first = false;
		buf.push_str(part);
	}
	if lower_case { buf.to_lowercase() } else { buf }
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn xdg_resolution() {
		assert_eq!(default_if_null_or_empty_extended(None, "/home/u", "/.config/", "jadx"), "/home/u/.config/jadx");
		assert_eq!(
			default_if_null_or_empty_extended(Some(String::new()), "/home/u", "/.cache/", "jadx"),
			"/home/u/.cache/jadx"
		);
		assert_eq!(default_if_null_or_empty_extended(Some("/x".into()), "/home/u", "/.cache/", "jadx"), "/x/jadx");
		assert_eq!(trim_lowercase_replace_whitespace(" My App ", "", true), "myapp");
	}
}
