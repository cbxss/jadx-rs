// Ported from jadx-commons/jadx-app-commons/src/main/java/jadx/commons/app/JadxSystemInfo.java

use std::sync::LazyLock;

// JAVA: values come from JVM system properties; the Rust build reports its own runtime.
pub static JAVA_VM: &str = "?";
pub static JAVA_VER: &str = "?";

/// `System.getProperty("os.name")`: the JDK reports `uname` sysname ("Linux", "Mac OS X", "Windows ..").
pub static OS_NAME: LazyLock<String> = LazyLock::new(|| {
	match std::env::consts::OS {
		"linux" => "Linux".to_string(),
		"macos" => "Mac OS X".to_string(),
		"windows" => "Windows".to_string(),
		other => other.to_string(),
	}
});
/// `System.getProperty("os.arch")`: the JDK names x86-64 "amd64".
pub static OS_ARCH: LazyLock<String> = LazyLock::new(|| {
	match std::env::consts::ARCH {
		"x86_64" => "amd64".to_string(),
		other => other.to_string(),
	}
});
/// `System.getProperty("os.version", "?")`: on Linux the JDK reports the `uname` release.
/// JAVA: other platforms fall back to the Java default "?".
pub static OS_VERSION: LazyLock<String> = LazyLock::new(|| {
	std::fs::read_to_string("/proc/sys/kernel/osrelease")
		.ok()
		.map(|s| s.trim().to_string())
		.filter(|s| !s.is_empty())
		.unwrap_or_else(|| "?".to_string())
});

static OS_NAME_LOWER: LazyLock<String> = LazyLock::new(|| OS_NAME.to_lowercase());
pub static IS_WINDOWS: LazyLock<bool> = LazyLock::new(|| OS_NAME_LOWER.starts_with("windows"));
pub static IS_MAC: LazyLock<bool> = LazyLock::new(|| OS_NAME_LOWER.starts_with("mac"));
pub static IS_LINUX: LazyLock<bool> = LazyLock::new(|| !*IS_WINDOWS && !*IS_MAC);
pub static IS_UNIX: LazyLock<bool> = LazyLock::new(|| !*IS_WINDOWS);

static OS_ARCH_LOWER: LazyLock<String> = LazyLock::new(|| OS_ARCH.to_lowercase());
pub static IS_AMD64: LazyLock<bool> = LazyLock::new(|| *OS_ARCH_LOWER == "amd64");
pub static IS_ARM64: LazyLock<bool> = LazyLock::new(|| *OS_ARCH_LOWER == "aarch64");
