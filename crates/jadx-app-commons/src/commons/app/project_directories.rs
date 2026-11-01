//! Hand-written stand-in for `dev.dirs.ProjectDirectories` (directories-jvm, wrapped by
//! io.get-coursier.util:directories-jni), PORTING.md "External libraries" `jadx.commons.app.*`.
//! Only the fields jadx reads (`configDir`, `cacheDir`) are reproduced, for the Linux/BSD (XDG),
//! macOS and Windows branches.

use jadx_java::java::exceptions::{JavaThrowable, ThrowableClass, UNSUPPORTED_OPERATION_EXCEPTION, throw};

/// `dev.dirs.UnsupportedOperatingSystemException`.
pub static UNSUPPORTED_OPERATING_SYSTEM_EXCEPTION: ThrowableClass = ThrowableClass {
	name: "dev.dirs.UnsupportedOperatingSystemException",
	parent: Some(&UNSUPPORTED_OPERATION_EXCEPTION),
};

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
		// JAVA: `Constants.operatingSystem` is derived from `os.name`; "linux", "bsd" (incl. DragonFlyBSD),
		// "sunos" (Solaris/illumos), "aix" and "os/400" all take the XDG branch.
		if cfg!(any(
			target_os = "linux",
			target_os = "freebsd",
			target_os = "openbsd",
			target_os = "netbsd",
			target_os = "dragonfly",
			target_os = "solaris",
			target_os = "illumos",
			target_os = "aix"
		)) {
			// case LIN: case BSD: case SOLARIS: case IBMI: case AIX:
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
			// JAVA: the message appends `os.name`; the Rust target OS name stands in for it.
			throw(JavaThrowable::new(
				&UNSUPPORTED_OPERATING_SYSTEM_EXCEPTION,
				format!("Project directories are not supported on {}", std::env::consts::OS),
			))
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
		buf.push_str(&trim_lowercase_replace_whitespace(qualifier, "-", false));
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
	let mut buf = String::new();
	let is_organization_empty = organization.is_empty();
	let is_application_empty = application.is_empty();
	if !is_organization_empty {
		buf.push_str(organization);
		if !is_application_empty {
			buf.push('\\');
		}
	}
	if !is_application_empty {
		buf.push_str(application);
	}
	buf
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
		Some(v) if !v.is_empty() => ensure_single_slash(&v, relative_path),
		// JAVA: fromPath passes `homeDir + defaultRelativePath` as one argument.
		_ => ensure_single_slash(&format!("{home_dir}{default_relative_path}"), relative_path),
	}
}

/// `Linux.ensureSingleSlash(path1, path2)`.
fn ensure_single_slash(path1: &str, path2: &str) -> String {
	let path1_ends_with_slash = path1.ends_with('/');
	let path2_starts_with_slash = path2.starts_with('/');
	if path1_ends_with_slash && path2_starts_with_slash {
		format!("{}{path2}", &path1[..path1.len() - 1])
	} else if !path1_ends_with_slash && !path2_starts_with_slash {
		format!("{path1}/{path2}")
	} else {
		format!("{path1}{path2}")
	}
}

/// `Util.trimLowercaseReplaceWhitespace(original, replacement, lowerCase)`.
fn trim_lowercase_replace_whitespace(original: &str, replacement: &str, lower_case: bool) -> String {
	let mut buf = String::with_capacity(original.len());
	let mut previous_char_valid = false;
	let code_points: Vec<char> = original.chars().collect();
	let code_point_count = code_points.len();
	let replace = !replacement.is_empty();
	for (i, &code_point) in code_points.iter().enumerate() {
		if code_point == ' ' {
			if previous_char_valid && replace && code_point_exists_and_not_space(&code_points, code_point_count, i + 1) {
				buf.push('-');
				previous_char_valid = false;
			}
		} else {
			buf.push(if lower_case { to_lower_case_code_point(code_point) } else { code_point });
			previous_char_valid = true;
		}
	}
	buf
}

/// `Character.toLowerCase(int)`: 1:1 code point mapping.
fn to_lower_case_code_point(c: char) -> char {
	let mut lower = c.to_lowercase();
	match (lower.next(), lower.next()) {
		(Some(l), None) => l,
		// JAVA: Character.toLowerCase(0x130) == 'i'; other multi-char expansions keep the first char.
		(Some(l), Some(_)) => l,
		_ => c,
	}
}

/// `Util.codePointExistsAndNotSpace(s, codePointCount, index)`.
fn code_point_exists_and_not_space(code_points: &[char], code_point_count: usize, index: usize) -> bool {
	index < code_point_count && code_points[index] != ' '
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
		assert_eq!(trim_lowercase_replace_whitespace("My  Big App", "-", false), "My-Big-App");
		assert_eq!(default_if_null_or_empty_extended(Some("/x/".into()), "/home/u", "/.cache/", "jadx"), "/x/jadx");
	}
}
