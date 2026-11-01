// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/args/Named.java

use crate::ir::context::Ctx;
use crate::ir::ArgId;
use crate::java::jstr::JStr;

/// Java `interface Named`.
///
/// TYPES.tsv: scope `value`, equality `java`, implementors `NamedArg`, `RegisterArg`.
/// Both implementors are body-scope `InsnArg` arena objects (TYPES.tsv rust `ArgId`), so,
/// per the calling convention, the interface methods are associated functions taking
/// `cx` and the object's ID: `NamedArg::get_name(cx, this)`, `RegisterArg::get_name(cx, this)`.
///
/// Implementors (in their own ported files): `impl Named for NamedArg` and
/// `impl Named for RegisterArg`.
///
/// Java `arg instanceof Named` / `((Named) arg).getName()` on an `InsnArg` is a runtime
/// check on the `InsnArg` kind; callers match the `InsnArg` kind enum (NamedArg or
/// RegisterArg variant) and call the matching implementor's associated function.
pub trait Named {
	/// Java `String getName()`. Nullable across implementors: `RegisterArg.getName()` returns
	/// null when its `sVar` is null (`NamedArg.getName()` is `@NotNull` and always `Some`).
	fn get_name(cx: &Ctx, this: ArgId) -> Option<JStr>;

	/// Java `void setName(String name)`. Nullable across implementors: `RegisterArg.setName`
	/// accepts null (and ignores it); `NamedArg.setName` is `@NotNull`.
	fn set_name(cx: &mut Ctx, this: ArgId, name: Option<JStr>);
}
