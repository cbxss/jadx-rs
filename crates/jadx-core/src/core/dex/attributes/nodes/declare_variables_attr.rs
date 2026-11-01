// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/DeclareVariablesAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::instructions::args::code_var::CodeVar;
use crate::core::utils::utils;
use crate::ir::context::{Attr, Ctx};
use crate::ir::CodeVarId;
use crate::java::{JStr, JStrBuilder};

/// Java `public class DeclareVariablesAttr implements IJadxAttribute`.
/// List of variables to be declared at region start.
///
/// Attribute object (TYPES.tsv scope `attr`, Rust `AttrRef<DeclareVariablesAttr>`, identity equality):
/// stored in `AttributeStorage` as an `AttrRef` handle, so no `PartialEq` is derived.
///
/// Field per OWNERSHIP.tsv: `DeclareVariablesAttr.vars` is `List<CodeVar>` (final, `ArrayList`,
/// unit scope) -> `Vec<CodeVarId>`.
pub struct DeclareVariablesAttr {
	vars: Vec<CodeVarId>,
}

crate::java_object!(DeclareVariablesAttr, "jadx.core.dex.attributes.nodes.DeclareVariablesAttr");

impl DeclareVariablesAttr {
	/// Java implicit default constructor. `private final List<CodeVar> vars = new ArrayList<>();`
	pub fn new() -> DeclareVariablesAttr {
		DeclareVariablesAttr { vars: Vec::new() }
	}

	/// Java `public Iterable<CodeVar> getVars()`: the internal list (live view), returned by
	/// reference (PORTING.md "getter returning an internal list").
	pub fn get_vars(&self) -> &[CodeVarId] {
		&self.vars
	}

	/// Java `public void addVar(CodeVar arg)`.
	pub fn add_var(&mut self, arg: CodeVarId) {
		self.vars.push(arg);
	}

	/// Java `public AType<DeclareVariablesAttr> getAttrType()`: `return AType.DECLARE_VARIABLES;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::DECLARE_VARIABLES
	}

	/// Java `@Override public String toString()`: `"DECL_VAR: " + Utils.listToString(vars)`.
	///
	/// `Utils.listToString(Iterable<?>)` is `listToString(objects, ", ")` with `Objects::toString`
	/// (Utils.java:177-190). Each element is a `CodeVar` whose `toString()` renders its type and
	/// name, which needs `cx`, so the `Function<T, String>` overload is used with the cx-taking
	/// `CodeVar::to_jstring` as the function. The joiner is the same `", "` the 1-arg overload uses.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("DECL_VAR: ");
		let list_str: JStr = utils::list_to_string_iterable_function(&self.vars, |id: &CodeVarId| CodeVar::to_jstring(cx, *id));
		sb.append(&list_str);
		sb.build()
	}
}

impl IJadxAttribute for DeclareVariablesAttr {
	/// Java `@Override public AType<DeclareVariablesAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		DeclareVariablesAttr::get_attr_type(self)
	}

	/// Inherited `IJadxAttribute.toAttrString()` default delegates to `toString()`
	/// (DeclareVariablesAttr.java:31-33), which needs `cx` to render the `CodeVar`s. The input-API
	/// trait is cx-free, so core callers must use `Attr::to_attr_string_cx` below.
	fn to_attr_string(&self) -> JStr {
		todo!(
			"IJadxAttribute.java: toAttrString() delegates to toString() (DeclareVariablesAttr.java:32), which needs cx to render the CodeVars; the cx-free input-API trait method cannot run it. Core callers must use Attr::to_attr_string_cx"
		)
	}
}

/// Core attribute view (context.rs `Attr`): `IJadxAttribute.toAttrString()` -> `this.toString()`
/// with cx, i.e. `to_jstring(cx)`.
impl Attr for DeclareVariablesAttr {
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
