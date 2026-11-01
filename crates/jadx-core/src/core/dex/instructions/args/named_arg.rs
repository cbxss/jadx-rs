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
	fn data(cx: &Ctx, this: ArgId) -> &NamedArg {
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
	pub fn new(cx: &mut Ctx, name: JStr, r#type: Option<ArgType>) -> ArgId {
		let mut arg = InsnArg::new(InsnArgKind::NamedArg(NamedArg { name }));
		// Java: this.name = name; (done above)  this.type = type;
		arg.typed.type_ = r#type;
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
		let r#type = cx.body().args[this].typed.type_.clone();
		let copy = NamedArg::new(cx, name, r#type);
		InsnArg::copy_common_params(cx, this, copy)
	}

	/// Java `@Override public int hashCode()`: `return name.hashCode();`
	pub fn hash_code(cx: &Ctx, this: ArgId) -> i32 {
		NamedArg::data(cx, this).name.java_hash()
	}

	/// Java `@Override public boolean equals(Object o)`.
	/// The nullable operand remains opaque until the shared core provides Java Object references.
	pub fn java_equals<O>(_cx: &Ctx, _this: ArgId, _o: Option<O>) -> bool {
		todo!("NamedArg.java:41-48: needs crate::java::ObjectRef: nullable Object operand, Java identity and instanceof NamedArg before argument-arena access")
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
		match name {
			Some(name) => NamedArg::set_name(cx, this, name),
			None => {
				todo!("NamedArg.java:26-27: Java stores null; OWNERSHIP.tsv NamedArg.name is non-null JStr; needs coordinator ownership override/regeneration before nullable storage and original dereference points can be ported")
			}
		}
	}
}
