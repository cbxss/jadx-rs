// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/prepare/CollectConstValues.java

use jadx_input_api::api::plugins::input::data::annotations::encoded_type::EncodedType;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;

use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::const_storage::ConstStorage;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, FieldId, MethodId};
use crate::java::exceptions::{java_try, EXCEPTION};
use crate::java::{JResult, JStr, JStrBuilder, JavaBoxed};

/// Java annotation on the class:
/// `@JadxVisitor(name = "CollectConstValues", desc = "Collect and store values from static final fields",
/// runAfter = { UsageInfoVisitor.class })`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { UsageInfoVisitor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.usage.UsageInfoVisitor"),
	];
	JadxVisitor::new(
		JStr::from("CollectConstValues"),
		JStr::from("Collect and store values from static final fields"),
	)
		.with_run_after(RUN_AFTER)
}

/// Java `public class CollectConstValues extends AbstractVisitor` (stateless; TYPES.tsv scope
/// `value`, identity equality: no `PartialEq`).
pub struct CollectConstValues;

crate::java_object!(CollectConstValues, "jadx.core.dex.visitors.prepare.CollectConstValues");

impl CollectConstValues {
	/// Implicit default constructor.
	pub fn new() -> CollectConstValues {
		CollectConstValues
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for CollectConstValues {
	fn default() -> Self {
		Self::new()
	}
}

impl IDexTreeVisitor for CollectConstValues {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("CollectConstValues")
	}

	/// Inherited `AbstractVisitor.init(RootNode root)`: `// no op implementation`.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		// no op implementation
		Ok(())
	}

	/// Java `@Override public boolean visit(ClassNode cls) throws JadxException`.
	fn visit_class_node(&mut self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		// JAVA: RootNode root = cls.root(); — the context's root is the class's root.
		if !cx.root.get_args().is_replace_consts() {
			return Ok(true);
		}
		if ClassNode::get_fields(cx.root, cls).is_empty() {
			return Ok(true);
		}
		// JAVA: ConstStorage constStorage = root.getConstValues(); — not held across the loop:
		// ConstStorage::add_const_field re-fetches it from root on every call.
		// JAVA: for (FieldNode fld : cls.getFields()) — iterates a snapshot: the loop body never
		// adds or removes fields of cls (it only touches const storage and comments).
		let fields: Vec<FieldId> = ClassNode::get_fields(cx.root, cls).to_vec();
		for fld in fields {
			match java_try(|| {
				let value = get_field_const_value(cx.root, fld);
				if let Some(value) = value {
					// JAVA: constStorage.addConstField(fld, value, fld.getAccessFlags().isPublic());
					// Non-boxed payloads (see `encoded_val_as_boxed`) are not stored: ConstStorage keys
					// are `JavaBoxed`, and no lookup can ever equal such a key.
					if let Some(boxed) = encoded_val_as_boxed(&value) {
						let is_public = FieldNode::get_access_flags(cx.root, fld).is_public();
						ConstStorage::add_const_field(cx.root, fld, boxed, is_public);
					}
				}
				Ok(())
			}) {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					// JAVA: cls.addWarnComment("Failed to process value of field: " + fld, e);
					let mut msg = JStrBuilder::new();
					msg.append_str("Failed to process value of field: ");
					msg.append(&FieldNode::to_jstring(cx.root, fld));
					ClassNode::add_warn_comment_string_throwable(cx.root, cls, msg.build(), e);
				}
				// not an Exception (an Error): unchecked, propagate
				Err(e) => return e.rethrow(),
			}
		}
		Ok(true)
	}

	/// Inherited `AbstractVisitor.visit(MethodNode)`: no op implementation.
	fn visit_method_node(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId) -> JResult<()> {
		// no op implementation
		Ok(())
	}
}

/// Java `public static @Nullable Object getFieldConstValue(FieldNode fld)`.
///
/// `Object` is the field's `EncodedValue.getValue()` payload, so the Rust return type is
/// `Option<EncodedVal>` (`None` = Java `null`). Reads only root data (`FieldNode`, its attributes,
/// `useIn`), so it takes `root: &RootNode`.
pub fn get_field_const_value(root: &RootNode, fld: FieldId) -> Option<EncodedVal> {
	let acc_flags = FieldNode::get_access_flags(root, fld);
	if !acc_flags.is_static() || !acc_flags.is_final() {
		return None;
	}
	let const_val = match root.arenas.fields[fld].get::<EncodedValue>(&jadx_attr_type::CONSTANT_VALUE) {
		Some(const_val) => const_val,
		None => return None,
	};
	let guard = const_val.get();
	// JAVA: constVal == EncodedValue.NULL — identity against the NULL singleton; the parser returns
	// that singleton for every ENCODED_NULL, so the check is on the kind (PORTING.md rule 5).
	if matches!(guard.get_type(), EncodedType::ENCODED_NULL) {
		return None;
	}
	if !FieldNode::get_use_in(root, fld).is_empty() {
		// field still used somewhere and not inlined by compiler, so we don't need to restore it
		return None;
	}
	// JAVA: return constVal.getValue(); — a Java null payload is `None`.
	match guard.get_value() {
		EncodedVal::Null => None,
		value => Some(value.clone()),
	}
}

/// Java `Object value` passed to `ConstStorage.addConstField(FieldNode, Object, boolean)`, which keys
/// its maps by Java `equals`. Boxed primitives and `String`s (incl. `ENCODED_TYPE`, a `String` in
/// Java) map to `JavaBoxed`.
///
/// Other payloads (`IFieldRef`, `IMethodRef`, `IMethodProto`, `IMethodHandle`, `List<EncodedValue>`,
/// `IAnnotation`) return `None` and are not stored. In Java they would be stored under keys that
/// never equal any looked-up value: every `ConstStorage` lookup in jadx-core is by a boxed literal,
/// a `String`, or a resource `Integer` (`getConstField` / `getConstFieldByLiteralArg`; ModVisitor's
/// `replaceConstValue` port already treats such payloads as "no key equals them"), and keys of
/// different kinds never collide in `ValueStorage.put` duplicate tracking. The only observable
/// difference would be via `getGlobalConstFields()`, which has no caller in jadx-core.
fn encoded_val_as_boxed(value: &EncodedVal) -> Option<JavaBoxed> {
	Some(match value {
		EncodedVal::Bool(v) => JavaBoxed::Boolean(*v),
		EncodedVal::Byte(v) => JavaBoxed::Byte(*v),
		EncodedVal::Short(v) => JavaBoxed::Short(*v),
		EncodedVal::Char(v) => JavaBoxed::Character(*v),
		EncodedVal::Int(v) => JavaBoxed::Integer(*v),
		EncodedVal::Long(v) => JavaBoxed::Long(*v),
		EncodedVal::Float(v) => JavaBoxed::Float(*v),
		EncodedVal::Double(v) => JavaBoxed::Double(*v),
		EncodedVal::String(s) => JavaBoxed::String(s.clone()),
		EncodedVal::Type(s) => JavaBoxed::String(s.clone()),
		_ => return None,
	})
}
