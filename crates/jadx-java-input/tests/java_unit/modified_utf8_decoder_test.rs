//! Port of jadx-plugins/jadx-java-input/src/test/java/jadx/plugins/input/java/utils/ModifiedUTF8DecoderTest.java

use jadx_java::java::JStr;
use jadx_java_input::plugins::input::java::utils::modified_utf8_decoder::decode_string;

// TODO: find a way to enter 6-bytes char decode branch

/// Java: ModifiedUTF8DecoderTest#test
#[test]
fn test() {
	// Java literal "aÆřᛒቶ北𝄠😀🨄𐆙"; U+F963 is a CJK compatibility ideograph (escaped so editors do not
	// NFC-normalize it to U+5317).
	let str = "aÆřᛒቶ\u{F963}𝄠😀🨄𐆙";
	let m_utf8_bytes: [i8; 38] = [
		97, -61, -122, -59, -103, -31, -101, -110, -31, -119, -74, -17, -91, -93, -19, -96, -76, -19, -76, -96, -19,
		-96, -67, -19, -72, -128, -19, -96, -66, -19, -72, -124, -19, -96, -128, -19, -74, -103,
	];
	assert_eq!(decode_string(&m_utf8_bytes), JStr::from(str));
}

/// Java: ModifiedUTF8DecoderTest#testASCIIOnly
#[test]
fn test_ascii_only() {
	let str = "Hello, world!";
	let m_utf8_bytes: [i8; 13] = [72, 101, 108, 108, 111, 44, 32, 119, 111, 114, 108, 100, 33];
	assert_eq!(decode_string(&m_utf8_bytes), JStr::from(str));
}
