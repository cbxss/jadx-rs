//! `java.text` formatting the port uses.

use super::jstr::JStr;

/// `new SimpleDateFormat("HH:mm:ss").format(new Date())`: the current time of day in the default
/// time zone, 24-hour, zero-padded.
pub fn format_local_time_hh_mm_ss() -> JStr {
	format_hh_mm_ss(super::lang::System::current_time_millis())
}

/// `new SimpleDateFormat("HH:mm:ss").format(new Date(millis))` in the default time zone.
pub fn format_hh_mm_ss(millis: i64) -> JStr {
	use chrono::{DateTime, Local};
	match DateTime::from_timestamp_millis(millis) {
		Some(t) => JStr::from(t.with_timezone(&Local).format("%H:%M:%S").to_string()),
		None => JStr::from("00:00:00"),
	}
}

#[cfg(test)]
mod tests {
	#[test]
	fn hh_mm_ss_shape() {
		let s = super::format_local_time_hh_mm_ss().to_string();
		let b = s.as_bytes();
		assert_eq!(b.len(), 8, "{s}");
		assert_eq!((b[2], b[5]), (b':', b':'));
		assert!(s.split(':').all(|p| p.len() == 2 && p.bytes().all(|c| c.is_ascii_digit())));
		let h: u32 = s[..2].parse().unwrap();
		assert!(h < 24);
	}
}
