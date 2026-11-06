// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/args/NamedArg.java

use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg::{InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::named::Named;
use crate::ir::context::Ctx;
use crate::ir::ArgId;
use crate::java::jstr::{JStr, JStrBuilder};

/// Java `public final class NamedArg extends InsnArg implements Named`.
///
/// TYPES.tsv: scope `body`, Rust type `ArgId`, equality `java`. PORTING.md "class hierarchy":
/// this struct is the subclass data of the `InsnArg` arena object, stored in
/// `InsnArgKind::NamedArg`; the inherited `InsnArg`/`Typed`/`AttrNode` fields live in the
/// enclosing `InsnArg` struct (`cx.body().args[this]`).
pub struct NamedArg {
	/// Java `@NotNull private String name`.
	/// OWNERSHIP.tsv `NamedArg.name`: `JStr` (non-null).
	name: JStr,
}

impl NamedArg {
	/// Read the `NamedArg` data of the arg `this`. Java code only reaches these methods
	/// on a `NamedArg` instance, so another kind here is a ClassCastException.
	fn data<'c>(cx: &'c Ctx, this: ArgId) -> &'c NamedArg {
		match &cx.body().args[this].kind {
			InsnArgKind::NamedArg(n) => n,
			_ => panic!("ClassCastException: InsnArg is not NamedArg"),
		}
	}

	fn data_mut<'c>(cx: &'c mut Ctx, this: ArgId) -> &'c mut NamedArg {
		match &mut cx.body_mut().args[this].kind {
			InsnArgKind::NamedArg(n) => n,
			_ => panic!("ClassCastException: InsnArg is not NamedArg"),
		}
	}

	/// Java `public NamedArg(@NotNull String name, @NotNull ArgType type)`.
	/// Allocates the new arg in the current method body's `args` arena (storage only; no list
	/// registration, as in Java). `parentInsn` starts null and the `AttrNode` part empty, from
	/// the implicit `InsnArg`/`Typed`/`AttrNode` super constructors.
	/// `type` is `@NotNull` (PORTING.md resolved question 3; every Java caller passes non-null).
	pub fn new(cx: &mut Ctx, name: JStr, r#type: ArgType) -> ArgId {
		let mut arg = InsnArg::new_kind(InsnArgKind::NamedArg(Box::new(NamedArg { name })));
		// Java: this.name = name; (done above)  this.type = type;
		arg.typed.type_ = Some(r#type);
		cx.body_mut().args.alloc(arg)
	}

	/// Java `@NotNull public String getName()`.
	pub fn get_name(cx: &Ctx, this: ArgId) -> JStr {
		NamedArg::data(cx, this).name.clone()
	}

	/// Java `@Override public boolean isNamed()` (overrides `InsnArg.isNamed`).
	pub fn is_named(_cx: &Ctx, _this: ArgId) -> bool {
		true
	}

	/// Java `@Override public void setName(@NotNull String name)`.
	pub fn set_name(cx: &mut Ctx, this: ArgId, name: JStr) {
		NamedArg::data_mut(cx, this).name = name;
	}

	/// Java `@Override public InsnArg duplicate()`:
	/// `return copyCommonParams(new NamedArg(name, type));`
	pub fn duplicate(cx: &mut Ctx, this: ArgId) -> ArgId {
		let name = NamedArg::data(cx, this).name.clone();
		// JAVA: `new NamedArg(name, type)` would copy a null `type` silently. A NamedArg's type is
		// never null, though: the constructor's `type` param is `@NotNull`, all four Java `new
		// NamedArg` sites pass a non-null type, and no Java code calls `setType(null)`. OWNERSHIP.tsv
		// Typed.type is nullable only because other subclasses leave it unset. So, per PORTING.md
		// resolved question 3, `new` takes a plain `ArgType` and this `None` arm cannot be reached.
		let r#type = cx.body().args[this].typed.type_.clone().expect("NPE: NamedArg.type is null");
		let copy = NamedArg::new(cx, name, r#type);
		InsnArg::copy_common_params(cx, this, copy)
	}

	/// Java `@Override public int hashCode()`: `return name.hashCode();`
	pub fn hash_code(cx: &Ctx, this: ArgId) -> i32 {
		NamedArg::data(cx, this).name.java_hash()
	}

	/// Java `@Override public boolean equals(Object o)`.
	/// PORTING.md resolved question 4: callers pass an `InsnArg` (`ArgId`), never null; the
	/// `instanceof NamedArg` is a kind check.
	pub fn java_equals(cx: &Ctx, this: ArgId, o: ArgId) -> bool {
		if this == o {
			return true;
		}
		let other = match &cx.body().args[o].kind {
			InsnArgKind::NamedArg(n) => n,
			_ => return false,
		};
		NamedArg::data(cx, this).name == other.name
	}

	/// Java `@Override public String toShortString()`: `return name;`
	pub fn to_short_string(cx: &Ctx, this: ArgId) -> JStr {
		NamedArg::data(cx, this).name.clone()
	}

	/// Java `@Override public String toString()`: `'(' + name + ' ' + type + ')'`.
	/// A null `type` renders as `null` (Java string concatenation).
	pub fn to_jstring(cx: &Ctx, this: ArgId) -> JStr {
		let name = NamedArg::data(cx, this).name.clone();
		let r#type = cx.body().args[this].typed.type_.clone();
		let mut sb = JStrBuilder::new();
		sb.append_char(b'(' as u16);
		sb.append(&name);
		sb.append_char(b' ' as u16);
		match &r#type {
			Some(t) => {
				sb.append(&t.to_jstring());
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.append_char(b')' as u16);
		sb.build()
	}
}

/// Java `implements Named`. The trait signatures are nullable across implementors
/// (see `named.rs`); `NamedArg`'s are `@NotNull`.
impl Named for NamedArg {
	fn get_name(cx: &Ctx, this: ArgId) -> Option<JStr> {
		Some(NamedArg::get_name(cx, this))
	}

	fn set_name(cx: &mut Ctx, this: ArgId, name: Option<JStr>) {
		// `NamedArg.setName` is `@NotNull` (PORTING.md resolved question 3): no Java caller passes
		// null to a NamedArg, so `None` here is the NPE Java would hit on first use of `name`.
		NamedArg::set_name(cx, this, name.expect("NPE: NamedArg.setName(null)"));
	}
}

/// Detached copy of the `NamedArg` subclass data (`InsnArgKind::NamedArg`), used when an
/// `InsnArg` is copied out of a method body. `name` is an immutable `JStr`: plain clone.
impl crate::ir::insn_tree::DetachedCopy for NamedArg {
	fn detached_copy(&self, _m: &mut dyn crate::ir::insn_tree::IdMap) -> Self {
		NamedArg { name: self.name.clone() }
	}
}
