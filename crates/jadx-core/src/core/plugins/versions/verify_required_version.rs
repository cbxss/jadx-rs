// Ported from jadx-core/src/main/java/jadx/core/plugins/versions/VerifyRequiredVersion.java

use crate::core::jadx;
use crate::core::plugins::versions::version_comparator;
use crate::java::exceptions::{
	self, java_try, JavaThrowable, EXCEPTION, ILLEGAL_ARGUMENT_EXCEPTION, RUNTIME_EXCEPTION,
};
use crate::java::jstr::{JStr, JStrBuilder};

/// Java `public static boolean isJadxCompatible(@Nullable String reqVersionStr)`.
pub fn is_jadx_compatible(req_version_str: Option<&JStr>) -> bool {
	VerifyRequiredVersion::new().is_compatible(req_version_str)
}

/// Java `public static void verify(String requiredJadxVersion)`.
pub fn verify(required_jadx_version: &JStr) {
	match java_try(|| {
		parse(required_jadx_version);
		Ok(())
	}) {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			let mut sb = JStrBuilder::new();
			sb.append_str("Malformed 'requiredJadxVersion': ");
			match e.get_message() {
				Some(m) => sb.append(m),
				None => sb.append_str("null"),
			};
			let msg = sb.build();
			exceptions::throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, msg).with_cause(e));
		}
		Err(e) => {
			let _: () = e.rethrow().expect("checked exception cannot escape verify");
		}
	}
}

#[derive(Debug, Clone)]
pub struct VerifyRequiredVersion {
	jadx_version: JStr,
	unstable: bool,
	dev: bool,
}

impl VerifyRequiredVersion {
	/// Java `public VerifyRequiredVersion()`.
	pub fn new() -> VerifyRequiredVersion {
		VerifyRequiredVersion::new_string(jadx::get_version())
	}

	/// Java `public VerifyRequiredVersion(String jadxVersion)`.
	pub fn new_string(jadx_version: JStr) -> VerifyRequiredVersion {
		let unstable = jadx_version.starts_with(&JStr::from("r"));
		let dev = jadx_version == JStr::from(jadx::VERSION_DEV);
		VerifyRequiredVersion { jadx_version, unstable, dev }
	}

	/// Java `public boolean isCompatible(@Nullable String reqVersionStr)`.
	pub fn is_compatible(&self, req_version_str: Option<&JStr>) -> bool {
		let req_version_str = match req_version_str {
			None => return true,
			Some(s) if s.is_empty() => return true,
			Some(s) => s,
		};
		let req_ver = parse(req_version_str);
		if self.dev {
			// keep version str parsing for verification
			return true;
		}
		if self.unstable {
			return version_comparator::check_and_compare(&self.jadx_version, req_ver.get_unstable_rev()) >= 0;
		}
		version_comparator::check_and_compare(&self.jadx_version, req_ver.get_release_ver()) >= 0
	}

	/// Java `public String getJadxVersion()`.
	pub fn get_jadx_version(&self) -> &JStr {
		&self.jadx_version
	}
}

/// Java `REQ_VER_FORMAT.toString()` (the source regex).
const REQ_VER_FORMAT: &str = "(\\d+\\.\\d+\\.\\d+),\\s+(r\\d+)";

/// Hand-written equivalent of `REQ_VER_FORMAT.matcher(s).matches()` returning groups 1 and 2.
/// Java `\d` = `[0-9]`, `\s` = `[ \t\n\x0B\f\r]` (no UNICODE_CHARACTER_CLASS flag).
/// The pattern has no backtracking ambiguity: each `+` run is followed by a char outside its class.
fn match_req_ver_format(s: &[u16]) -> Option<(JStr, JStr)> {
	fn is_digit(c: u16) -> bool {
		(b'0' as u16..=b'9' as u16).contains(&c)
	}
	fn is_space(c: u16) -> bool {
		matches!(c, 0x20 | 0x09 | 0x0A | 0x0B | 0x0C | 0x0D)
	}
	fn digits(s: &[u16], mut i: usize) -> Option<usize> {
		let start = i;
		while i < s.len() && is_digit(s[i]) {
			i += 1;
		}
		if i == start { None } else { Some(i) }
	}
	fn lit(s: &[u16], i: usize, c: u8) -> Option<usize> {
		if i < s.len() && s[i] == c as u16 { Some(i + 1) } else { None }
	}
	let mut i = 0;
	i = digits(s, i)?;
	i = lit(s, i, b'.')?;
	i = digits(s, i)?;
	i = lit(s, i, b'.')?;
	i = digits(s, i)?;
	let g1_end = i;
	i = lit(s, i, b',')?;
	let ws_start = i;
	while i < s.len() && is_space(s[i]) {
		i += 1;
	}
	if i == ws_start {
		return None;
	}
	let g2_start = i;
	i = lit(s, i, b'r')?;
	i = digits(s, i)?;
	if i != s.len() {
		return None;
	}
	Some((JStr::from_utf16(&s[..g1_end]), JStr::from_utf16(&s[g2_start..])))
}

/// Java `private static RequiredVersionData parse(String reqVersionStr)`.
fn parse(req_version_str: &JStr) -> RequiredVersionData {
	match match_req_ver_format(&req_version_str.as_utf16()) {
		None => {
			let mut sb = JStrBuilder::new();
			sb.append_str("Expect format: ");
			sb.append_str(REQ_VER_FORMAT);
			sb.append_str(", got: ");
			sb.append(req_version_str);
			exceptions::throw(JavaThrowable::new(&RUNTIME_EXCEPTION, sb.build()));
		}
		Some((g1, g2)) => RequiredVersionData::new(g1, g2),
	}
}

#[derive(Debug, Clone)]
struct RequiredVersionData {
	release_ver: JStr,
	unstable_rev: JStr,
}

impl RequiredVersionData {
	fn new(release_ver: JStr, unstable_rev: JStr) -> RequiredVersionData {
		RequiredVersionData { release_ver, unstable_rev }
	}

	pub fn get_release_ver(&self) -> &JStr {
		&self.release_ver
	}

	pub fn get_unstable_rev(&self) -> &JStr {
		&self.unstable_rev
	}
}
