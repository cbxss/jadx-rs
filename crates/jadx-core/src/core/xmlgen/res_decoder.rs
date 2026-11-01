// Ported from jadx-core/src/main/java/jadx/core/xmlgen/ResDecoder.java

//! Java `public class ResDecoder {}`: the class body is empty (no fields, no methods, no static
//! members), so the port is a unit struct. Java's implicit public no-arg constructor is kept as
//! `new()`; `TYPES.tsv` gives the class identity equality, which a unit struct has by default.

/// Java `public class ResDecoder`.
#[derive(Debug, Default)]
pub struct ResDecoder;

impl ResDecoder {
	/// Java implicit default constructor `public ResDecoder() {}`.
	pub fn new() -> ResDecoder {
		ResDecoder
	}
}
