// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/smali/InsnFormatter.java

//! `interface InsnFormatter`: a single-method interface implemented by lambdas in `SmaliInsnFormat`.
//! Interface with open implementors -> `trait` (PORTING.md Java -> Rust patterns). TYPES.tsv:
//! scope `value`, equality `identity`, no implementor in this file.

use crate::plugins::input::dex::smali::insn_formatter_info::InsnFormatterInfo;

/// Java `interface InsnFormatter { void format(InsnFormatterInfo insnFormatInfo); }`.
///
/// The formatter writes into `InsnFormatterInfo.getCodeWriter()` (a mutable value owned by the
/// info object), so the parameter is `&mut`. There is no checked exception and no `cx`: the
/// dex-input crate is outside the body/unit scopes.
///
/// Java's `Map<Integer, InsnFormatter>` stores these as `Box<dyn InsnFormatter>` (the interface is
/// open, so the stored value is a trait object).
///
/// Java's `interface` has no `public` modifier, so the trait is `pub(crate)`.
pub(crate) trait InsnFormatter {
	/// Java `void format(InsnFormatterInfo insnFormatInfo)`.
	fn format(&self, insn_format_info: &mut InsnFormatterInfo<'_>);
}

/// Rust-side adapter with no Java counterpart: it lets a closure stand in for a Java lambda that
/// implements `InsnFormatter`. Java `fi -> ...` assigned to `InsnFormatter` (for example
/// `map.put(DexOpcodes.NOP, fi -> fi.getCodeWriter().add("nop"))`) becomes a closure coerced to
/// `Box<dyn InsnFormatter>`.
///
/// Java lambdas capture effectively-final locals (for example the `name` string in `simpleInsn`),
/// so they are `Fn`, not stateless. A Rust closure that captures the same immutable values is also
/// `Fn`.
///
/// Java `void` lambdas discard the value of their expression. Rust's `Fn(&mut InsnFormatterInfo<'_>)`
/// returns `()`, so a closure body must end in `;`, for example
/// `|fi| { fi.get_code_writer().add_string("nop"); }`. A closure whose body is an expression of
/// type `&mut SmaliCodeWriter` (a borrow from `fi`) cannot be generic over the return type, so the
/// bound stays `()`.
///
/// A closure created inside `Box::new(..)` gets no expected signature from the later coercion, so
/// its parameter needs an explicit annotation:
/// `Box::new(|fi: &mut InsnFormatterInfo<'_>| { fi.get_code_writer().add_string("nop"); })`.
impl<F: Fn(&mut InsnFormatterInfo<'_>)> InsnFormatter for F {
	fn format(&self, insn_format_info: &mut InsnFormatterInfo<'_>) {
		self(insn_format_info)
	}
}
