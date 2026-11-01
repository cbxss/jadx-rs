// Hand-written shared code for jadx-java-input: stand-in for io.github.skylot:raung-disasm 0.1.1 RaungDisasm (PORTING.md 19)
//
// Divergence (PORTING.md 19n, DIVERGENCES.md smali row): raung-disasm is not ported. The planned
// stand-in is a local raung-style printer over the jadx-java-input readers; until written, the
// body is `todo!` and `DisasmUtils.get` calls it.

use jadx_java::java::JStr;

/// Stand-in for `io.github.skylot.raung.disasm.RaungDisasm`.
pub struct RaungDisasm;

impl RaungDisasm {
	/// JAVA: `RaungDisasm.create()`
	pub fn create() -> RaungDisasm {
		RaungDisasm
	}

	/// JAVA: `RaungDisasm.executeForBytes(byte[] bytes)`
	pub fn execute_for_bytes(&self, bytes: &[u8]) -> JStr {
		let _ = bytes;
		todo!("raung-disasm stand-in (PORTING.md 19n)")
	}
}
