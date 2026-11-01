// Ported from jadx-core/src/main/java/jadx/core/xmlgen/CommonBinaryParser.java

use crate::core::xmlgen::binary_xml_strings::BinaryXMLStrings;
use crate::core::xmlgen::parser_constants::{RES_STRING_POOL_TYPE, UTF8_FLAG};
use crate::core::xmlgen::parser_stream::ParserStream;
use crate::java::exceptions::IO_EXCEPTION;
use crate::java::fmt::{int_to_hex_string, long_to_hex_string};
use crate::java::{JResult, JStr, JStrBuilder, JavaThrowable};

// JAVA: `extends ParserConstants` — ParserConstants has no instance state; its constants are
// module-level items in parser_constants.rs (see the `use` above), so no base field is needed.
// JAVA: `private static final Logger LOG` — replaced by `tracing::warn!` with the same text.

/// Java: `public class CommonBinaryParser extends ParserConstants`.
// Lifetime `'a`: ParserStream<'a> wraps a borrowed `dyn InputStream + 'a` (subclasses assign it
// from the `InputStream` parameter of parse/decode, which the caller keeps, as in Java).
pub struct CommonBinaryParser<'a> {
	/// Java: `protected ParserStream is;` (null until a subclass assigns it).
	pub(crate) is: Option<ParserStream<'a>>,
}

impl<'a> CommonBinaryParser<'a> {
	pub fn new() -> CommonBinaryParser<'a> {
		CommonBinaryParser { is: None }
	}

	/// Java field access `is.<method>` on a null field: NullPointerException.
	fn stream(&mut self) -> &mut ParserStream<'a> {
		self.is.as_mut().expect("NullPointerException: CommonBinaryParser.is")
	}

	fn stream_ref(&self) -> &ParserStream<'a> {
		self.is.as_ref().expect("NullPointerException: CommonBinaryParser.is")
	}

	pub(crate) fn parse_string_pool(&mut self) -> JResult<BinaryXMLStrings> {
		self.stream()
			.check_int16(RES_STRING_POOL_TYPE, &JStr::from("String pool expected"))?;
		self.parse_string_pool_no_type()
	}

	pub(crate) fn parse_string_pool_no_type(&mut self) -> JResult<BinaryXMLStrings> {
		let start = self.stream().get_pos().wrapping_sub(2);
		let header_size = self.stream().read_int16()?;
		if header_size != 0x1c {
			tracing::warn!(
				"Unexpected string pool header size: 0x{}, expected: 0x1C",
				int_to_hex_string(header_size)
			);
		}
		let size = self.stream().read_u_int32()?;
		let chunk_end = start.wrapping_add(size);

		self.parse_string_pool_no_size(start, chunk_end)
	}

	pub(crate) fn parse_string_pool_no_size(
		&mut self,
		start: i64,
		chunk_end: i64,
	) -> JResult<BinaryXMLStrings> {
		let string_count = self.stream().read_int32()?;
		let _style_count = self.stream().read_int32()?;
		let flags = self.stream().read_int32()?;
		let mut strings_start = self.stream().read_int32()? as i64;
		let _styles_start = self.stream().read_int32()? as i64;

		// Correct the offset of actual strings, as the header is already read.
		strings_start = strings_start.wrapping_sub(self.stream_ref().get_pos().wrapping_sub(start));
		let is = self.stream();
		let buffer = is.read_int8_array((chunk_end.wrapping_sub(is.get_pos())) as i32)?;
		is.check_pos(chunk_end, &JStr::from("Expected strings pool end"))?;

		Ok(BinaryXMLStrings::new_int_long_byte_arr_boolean(
			string_count,
			strings_start,
			buffer,
			(flags & UTF8_FLAG) != 0,
		))
	}

	pub(crate) fn die(&self, message: &JStr) -> JResult<()> {
		let mut sb = JStrBuilder::new();
		sb.append_str("Decode error: ")
			.append(message)
			.append_str(", position: 0x")
			.append_str(&long_to_hex_string(self.stream_ref().get_pos()));
		Err(JavaThrowable::new(&IO_EXCEPTION, sb.build()))
	}
}
