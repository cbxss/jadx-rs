// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/InsnDecoder.java

//! Java `public class InsnDecoder`: converts raw input-API instructions (`InsnData`) into
//! `InsnNode` arena objects of the method body being loaded.
//!
//! TYPES.tsv: scope `value`, identity equality. Fields per OWNERSHIP.tsv: `method` is a
//! `MethodId`; `root` is `/*&RootNode param*/`, so it is not stored: every method that needs the
//! root (or allocates insns/args in the body) takes `cx` and reads `cx.root`.

use jadx_input_api::api::plugins::input::data::i_code_reader::ICodeReader;
use jadx_input_api::api::plugins::input::data::i_method_proto::IMethodProto;
use jadx_input_api::api::plugins::input::insns::custom::i_custom_payload::ICustomPayload;
use jadx_input_api::api::plugins::input::insns::custom::impl_::switch_payload::SwitchPayload;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;
use jadx_input_api::api::plugins::input::insns::opcode::Opcode;

use crate::core::consts::CLASS_CLASS;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::code_features_attr::{self, CodeFeature};
use crate::core::dex::attributes::nodes::jadx_error::JadxError;
use crate::core::dex::attributes::nodes::notification_attr_node::NotificationAttrNode;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::field_info::{self, FieldInfo};
use crate::core::dex::info::method_info::{self, MethodInfo};
use crate::core::dex::instructions::arith_node::{self, ArithNode};
use crate::core::dex::instructions::arith_op::ArithOp;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::insn_arg::{self, InsnArg};
use crate::core::dex::instructions::const_class_node::ConstClassNode;
use crate::core::dex::instructions::const_string_node::ConstStringNode;
use crate::core::dex::instructions::fill_array_insn::FillArrayInsn;
use crate::core::dex::instructions::filled_new_array_node::FilledNewArrayNode;
use crate::core::dex::instructions::goto_node::GotoNode;
use crate::core::dex::instructions::if_node::IfNode;
use crate::core::dex::instructions::if_op::IfOp;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_custom_builder;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::invoke_polymorphic_node::InvokePolymorphicNode;
use crate::core::dex::instructions::invoke_type::InvokeType;
use crate::core::dex::instructions::java::jsr_node::JsrNode;
use crate::core::dex::instructions::new_array_node::NewArrayNode;
use crate::core::dex::instructions::switch_data::SwitchData;
use crate::core::dex::instructions::switch_insn::SwitchInsn;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::utils::exceptions::decode_exception;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::input::insn_data_utils;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, FieldInfoId, InsnId, MethodId, Shared};
use crate::java::exceptions::{java_try, throw, EXCEPTION};
use crate::java::{JResult, JStr, JStrBuilder, JavaThrowable};

pub struct InsnDecoder {
	/// Java `private final MethodNode method;`
	method: MethodId,
	// Java `private final RootNode root;` = `method.root()`: OWNERSHIP.tsv `/*&RootNode param*/`,
	// read through `cx.root` in every method.
}

/// Java `(ISwitchPayload) payload`: the only in-scope `ISwitchPayload` implementor is
/// `SwitchPayload` (TYPES.tsv), so the cast checks that concrete type. If another
/// `ISwitchPayload` implementor is ever added, this needs an interface cast hook on
/// `ICustomPayload` instead. The ClassCastException message approximates the JDK text.
fn cast_switch_payload(payload: &Shared<dyn ICustomPayload>) -> Shared<SwitchPayload> {
	payload
		.downcast::<SwitchPayload>(|a| a)
		.expect("ClassCastException: ICustomPayload cannot be cast to ISwitchPayload")
}

impl InsnDecoder {
	/// Java `public InsnDecoder(MethodNode mthNode)`: `this.root = method.root()` is not stored
	/// (see the struct doc).
	pub fn new(mth_node: MethodId) -> InsnDecoder {
		InsnDecoder { method: mth_node }
	}

	/// Java `public InsnNode[] process(ICodeReader codeReader)`: array indexed by insn offset,
	/// `None` at offsets without an instruction (OWNERSHIP.tsv `MethodNode.instructions`).
	///
	/// Precondition: `cx` is focused on `self.method` (`cx.for_mth(method)`, as `MethodNode.load`
	/// does): insns and args are allocated in `cx.body_mut()`.
	pub fn process(&self, cx: &mut Ctx<'_>, code_reader: &mut dyn ICodeReader) -> Box<[Option<InsnId>]> {
		debug_assert_eq!(cx.mth, Some(self.method));
		let units_count = code_reader.get_units_count();
		let mut instructions: Vec<Option<InsnId>> =
			vec![None; usize::try_from(units_count).expect("NegativeArraySizeException")];
		code_reader.visit_instructions(&mut |raw_insn: &mut dyn InsnData| {
			let offset = raw_insn.get_offset();
			let insn: InsnId;
			match java_try(|| {
				raw_insn.decode();
				self.decode(cx, &*raw_insn)
			}) {
				Ok(v) => {
					insn = v;
				}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					let mth_with_errors =
						cx.root.arenas.methods[self.method].contains_i_jadx_attr_type(&a_type::JADX_ERROR);
					// JAVA: "Failed to decode insn: " + rawInsn
					let raw_insn_str: JStr = todo!(
						"InsnDecoder.java:54: `\"\" + rawInsn` needs InsnData.toString(), but the InsnData trait \
						 declares no to_jstring (only DexInsnData has an inherent one)"
					);
					let mut msg = JStrBuilder::new();
					msg.append_str("Failed to decode insn: ").append(&raw_insn_str);
					NotificationAttrNode::add_error(cx.root, self.method, msg.build(), e.clone());
					if mth_with_errors {
						// second error in this method => abort processing
						let mut msg = JStrBuilder::new();
						msg.append_str("Failed to decode insn: ").append(&raw_insn_str);
						throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()).with_cause(e));
					}
					insn = InsnNode::new_insn_type_int(cx, InsnType::NOP, 0);
					let mut err_msg = JStrBuilder::new();
					err_msg.append_str("decode failed: ");
					match e.get_message() {
						Some(m) => {
							err_msg.append(m);
						}
						None => {
							err_msg.append_str("null");
						}
					}
					cx.body_mut().insns[insn]
						.add_attr_i_jadx_attr_type_t(&a_type::JADX_ERROR, JadxError::new(err_msg.build(), Some(e)));
				}
				// not an `Exception` (an `Error`): Java's catch does not apply, keep unwinding
				Err(e) => throw(e),
			}
			InsnNode::set_offset(cx, insn, offset);
			// JAVA: instructions[offset] = insn; a negative offset wraps to a huge index, so the
			// standard index-out-of-bounds panic stands in for ArrayIndexOutOfBoundsException.
			instructions[offset as usize] = Some(insn);
		});
		instructions.into_boxed_slice()
	}

	/// Java `protected InsnNode decode(InsnData insn) throws DecodeException`.
	pub fn decode(&self, cx: &mut Ctx<'_>, insn: &dyn InsnData) -> JResult<InsnId> {
		debug_assert_eq!(cx.mth, Some(self.method));
		match insn.get_opcode() {
			Opcode::NOP => Ok(InsnNode::new_insn_type_int(cx, InsnType::NOP, 0)),

			// move-result will be process in invoke and filled-new-array instructions
			Opcode::MOVE_RESULT => {
				let res = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(arg_type::UNKNOWN.clone()));
				Ok(self.insn_insn_type_register_arg(cx, InsnType::MOVE_RESULT, Some(res)))
			}

			Opcode::CONST => {
				let narrow_lit_arg = insn_arg::lit_insn_data_arg_type(cx, insn, Some(arg_type::NARROW.clone()));
				let lit_type = InsnArg::get_type(cx, narrow_lit_arg);
				let res = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, lit_type);
				Ok(self.insn_insn_type_register_arg_insn_arg(cx, InsnType::CONST, Some(res), narrow_lit_arg))
			}

			Opcode::CONST_WIDE => {
				let wide_lit_arg = insn_arg::lit_insn_data_arg_type(cx, insn, Some(arg_type::WIDE.clone()));
				let lit_type = InsnArg::get_type(cx, wide_lit_arg);
				let res = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, lit_type);
				Ok(self.insn_insn_type_register_arg_insn_arg(cx, InsnType::CONST, Some(res), wide_lit_arg))
			}

			Opcode::CONST_STRING => {
				let const_str_insn = ConstStringNode::new(cx, insn.get_index_as_string());
				let res = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(arg_type::STRING.clone()));
				InsnNode::set_result(cx, const_str_insn, Some(res));
				Ok(const_str_insn)
			}

			Opcode::CONST_CLASS => {
				let cls_type = arg_type::parse_string(&insn.get_index_as_type());
				let const_cls_insn = ConstClassNode::new(cx, cls_type.clone());
				let res_type = arg_type::generic_string_arg_type(&JStr::from(CLASS_CLASS), &cls_type);
				let res = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(res_type));
				InsnNode::set_result(cx, const_cls_insn, Some(res));
				Ok(const_cls_insn)
			}

			Opcode::MOVE => {
				let res = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(arg_type::NARROW.clone()));
				let arg = insn_arg::reg_insn_data_int_arg_type(cx, insn, 1, Some(arg_type::NARROW.clone()));
				Ok(self.insn_insn_type_register_arg_insn_arg(cx, InsnType::MOVE, Some(res), arg))
			}

			Opcode::MOVE_MULTI => {
				let len = insn.get_regs_count();
				let mmv = InsnNode::new_insn_type_int(cx, InsnType::MOVE_MULTI, len);
				let mut i = 0;
				while i < len {
					let arg = insn_arg::reg_insn_data_int_arg_type(cx, insn, i, Some(arg_type::UNKNOWN.clone()));
					InsnNode::add_arg(cx, mmv, arg);
					i += 1;
				}
				Ok(mmv)
			}

			Opcode::MOVE_WIDE => {
				let res = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(arg_type::WIDE.clone()));
				let arg = insn_arg::reg_insn_data_int_arg_type(cx, insn, 1, Some(arg_type::WIDE.clone()));
				Ok(self.insn_insn_type_register_arg_insn_arg(cx, InsnType::MOVE, Some(res), arg))
			}

			Opcode::MOVE_OBJECT => {
				let res = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(arg_type::UNKNOWN_OBJECT.clone()));
				let arg = insn_arg::reg_insn_data_int_arg_type(cx, insn, 1, Some(arg_type::UNKNOWN_OBJECT.clone()));
				Ok(self.insn_insn_type_register_arg_insn_arg(cx, InsnType::MOVE, Some(res), arg))
			}

			Opcode::ADD_INT => Ok(self.arith(cx, insn, ArithOp::ADD, &arg_type::INT)),

			Opcode::ADD_DOUBLE => Ok(self.arith(cx, insn, ArithOp::ADD, &arg_type::DOUBLE)),

			Opcode::ADD_FLOAT => Ok(self.arith(cx, insn, ArithOp::ADD, &arg_type::FLOAT)),

			Opcode::ADD_LONG => Ok(self.arith(cx, insn, ArithOp::ADD, &arg_type::LONG)),

			Opcode::ADD_INT_LIT => Ok(self.arith_lit(cx, insn, ArithOp::ADD, &arg_type::INT)),

			Opcode::SUB_INT => Ok(self.arith(cx, insn, ArithOp::SUB, &arg_type::INT)),

			Opcode::RSUB_INT => {
				let res = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(arg_type::INT.clone()));
				let a = insn_arg::lit_insn_data_arg_type(cx, insn, Some(arg_type::INT.clone()));
				let b = insn_arg::reg_insn_data_int_arg_type(cx, insn, 1, Some(arg_type::INT.clone()));
				Ok(ArithNode::new(cx, ArithOp::SUB, Some(res), a, b))
			}

			Opcode::SUB_LONG => Ok(self.arith(cx, insn, ArithOp::SUB, &arg_type::LONG)),

			Opcode::SUB_FLOAT => Ok(self.arith(cx, insn, ArithOp::SUB, &arg_type::FLOAT)),

			Opcode::SUB_DOUBLE => Ok(self.arith(cx, insn, ArithOp::SUB, &arg_type::DOUBLE)),

			Opcode::MUL_INT => Ok(self.arith(cx, insn, ArithOp::MUL, &arg_type::INT)),

			Opcode::MUL_DOUBLE => Ok(self.arith(cx, insn, ArithOp::MUL, &arg_type::DOUBLE)),

			Opcode::MUL_FLOAT => Ok(self.arith(cx, insn, ArithOp::MUL, &arg_type::FLOAT)),

			Opcode::MUL_LONG => Ok(self.arith(cx, insn, ArithOp::MUL, &arg_type::LONG)),

			Opcode::MUL_INT_LIT => Ok(self.arith_lit(cx, insn, ArithOp::MUL, &arg_type::INT)),

			Opcode::DIV_INT => Ok(self.arith(cx, insn, ArithOp::DIV, &arg_type::INT)),

			Opcode::REM_INT => Ok(self.arith(cx, insn, ArithOp::REM, &arg_type::INT)),

			Opcode::REM_LONG => Ok(self.arith(cx, insn, ArithOp::REM, &arg_type::LONG)),

			Opcode::REM_FLOAT => Ok(self.arith(cx, insn, ArithOp::REM, &arg_type::FLOAT)),

			Opcode::REM_DOUBLE => Ok(self.arith(cx, insn, ArithOp::REM, &arg_type::DOUBLE)),

			Opcode::DIV_DOUBLE => Ok(self.arith(cx, insn, ArithOp::DIV, &arg_type::DOUBLE)),

			Opcode::DIV_FLOAT => Ok(self.arith(cx, insn, ArithOp::DIV, &arg_type::FLOAT)),

			Opcode::DIV_LONG => Ok(self.arith(cx, insn, ArithOp::DIV, &arg_type::LONG)),

			Opcode::DIV_INT_LIT => Ok(self.arith_lit(cx, insn, ArithOp::DIV, &arg_type::INT)),

			Opcode::REM_INT_LIT => Ok(self.arith_lit(cx, insn, ArithOp::REM, &arg_type::INT)),

			Opcode::AND_INT => Ok(self.arith(cx, insn, ArithOp::AND, &arg_type::INT)),

			Opcode::AND_INT_LIT => Ok(self.arith_lit(cx, insn, ArithOp::AND, &arg_type::INT)),

			Opcode::XOR_INT_LIT => Ok(self.arith_lit(cx, insn, ArithOp::XOR, &arg_type::INT)),

			Opcode::AND_LONG => Ok(self.arith(cx, insn, ArithOp::AND, &arg_type::LONG)),

			Opcode::OR_INT => Ok(self.arith(cx, insn, ArithOp::OR, &arg_type::INT)),

			Opcode::OR_INT_LIT => Ok(self.arith_lit(cx, insn, ArithOp::OR, &arg_type::INT)),

			Opcode::XOR_INT => Ok(self.arith(cx, insn, ArithOp::XOR, &arg_type::INT)),

			Opcode::OR_LONG => Ok(self.arith(cx, insn, ArithOp::OR, &arg_type::LONG)),

			Opcode::XOR_LONG => Ok(self.arith(cx, insn, ArithOp::XOR, &arg_type::LONG)),

			Opcode::USHR_INT => Ok(self.arith(cx, insn, ArithOp::USHR, &arg_type::INT)),

			Opcode::USHR_LONG => Ok(self.arith(cx, insn, ArithOp::USHR, &arg_type::LONG)),

			Opcode::SHL_INT => Ok(self.arith(cx, insn, ArithOp::SHL, &arg_type::INT)),

			Opcode::SHL_LONG => Ok(self.arith(cx, insn, ArithOp::SHL, &arg_type::LONG)),

			Opcode::SHR_INT => Ok(self.arith(cx, insn, ArithOp::SHR, &arg_type::INT)),

			Opcode::SHR_LONG => Ok(self.arith(cx, insn, ArithOp::SHR, &arg_type::LONG)),

			Opcode::SHL_INT_LIT => Ok(self.arith_lit(cx, insn, ArithOp::SHL, &arg_type::INT)),
			Opcode::SHR_INT_LIT => Ok(self.arith_lit(cx, insn, ArithOp::SHR, &arg_type::INT)),
			Opcode::USHR_INT_LIT => Ok(self.arith_lit(cx, insn, ArithOp::USHR, &arg_type::INT)),

			Opcode::NEG_INT => Ok(self.neg(cx, insn, &arg_type::INT)),
			Opcode::NEG_LONG => Ok(self.neg(cx, insn, &arg_type::LONG)),
			Opcode::NEG_FLOAT => Ok(self.neg(cx, insn, &arg_type::FLOAT)),
			Opcode::NEG_DOUBLE => Ok(self.neg(cx, insn, &arg_type::DOUBLE)),

			Opcode::NOT_INT => Ok(self.not(cx, insn, &arg_type::INT)),
			Opcode::NOT_LONG => Ok(self.not(cx, insn, &arg_type::LONG)),

			Opcode::INT_TO_BYTE => Ok(self.cast(cx, insn, &arg_type::INT, &arg_type::BYTE)),
			Opcode::INT_TO_CHAR => Ok(self.cast(cx, insn, &arg_type::INT, &arg_type::CHAR)),
			Opcode::INT_TO_SHORT => Ok(self.cast(cx, insn, &arg_type::INT, &arg_type::SHORT)),
			Opcode::INT_TO_FLOAT => Ok(self.cast(cx, insn, &arg_type::INT, &arg_type::FLOAT)),
			Opcode::INT_TO_DOUBLE => Ok(self.cast(cx, insn, &arg_type::INT, &arg_type::DOUBLE)),
			Opcode::INT_TO_LONG => Ok(self.cast(cx, insn, &arg_type::INT, &arg_type::LONG)),

			Opcode::FLOAT_TO_INT => Ok(self.cast(cx, insn, &arg_type::FLOAT, &arg_type::INT)),
			Opcode::FLOAT_TO_DOUBLE => Ok(self.cast(cx, insn, &arg_type::FLOAT, &arg_type::DOUBLE)),
			Opcode::FLOAT_TO_LONG => Ok(self.cast(cx, insn, &arg_type::FLOAT, &arg_type::LONG)),

			Opcode::DOUBLE_TO_INT => Ok(self.cast(cx, insn, &arg_type::DOUBLE, &arg_type::INT)),
			Opcode::DOUBLE_TO_FLOAT => Ok(self.cast(cx, insn, &arg_type::DOUBLE, &arg_type::FLOAT)),
			Opcode::DOUBLE_TO_LONG => Ok(self.cast(cx, insn, &arg_type::DOUBLE, &arg_type::LONG)),

			Opcode::LONG_TO_INT => Ok(self.cast(cx, insn, &arg_type::LONG, &arg_type::INT)),
			Opcode::LONG_TO_FLOAT => Ok(self.cast(cx, insn, &arg_type::LONG, &arg_type::FLOAT)),
			Opcode::LONG_TO_DOUBLE => Ok(self.cast(cx, insn, &arg_type::LONG, &arg_type::DOUBLE)),

			Opcode::IF_EQ | Opcode::IF_EQZ => Ok(IfNode::new_insn_data_if_op(cx, insn, IfOp::EQ)),

			Opcode::IF_NE | Opcode::IF_NEZ => Ok(IfNode::new_insn_data_if_op(cx, insn, IfOp::NE)),

			Opcode::IF_GT | Opcode::IF_GTZ => Ok(IfNode::new_insn_data_if_op(cx, insn, IfOp::GT)),

			Opcode::IF_GE | Opcode::IF_GEZ => Ok(IfNode::new_insn_data_if_op(cx, insn, IfOp::GE)),

			Opcode::IF_LT | Opcode::IF_LTZ => Ok(IfNode::new_insn_data_if_op(cx, insn, IfOp::LT)),

			Opcode::IF_LE | Opcode::IF_LEZ => Ok(IfNode::new_insn_data_if_op(cx, insn, IfOp::LE)),

			Opcode::CMP_LONG => Ok(self.cmp(cx, insn, InsnType::CMP_L, &arg_type::LONG)),
			Opcode::CMPL_FLOAT => Ok(self.cmp(cx, insn, InsnType::CMP_L, &arg_type::FLOAT)),
			Opcode::CMPL_DOUBLE => Ok(self.cmp(cx, insn, InsnType::CMP_L, &arg_type::DOUBLE)),

			Opcode::CMPG_FLOAT => Ok(self.cmp(cx, insn, InsnType::CMP_G, &arg_type::FLOAT)),
			Opcode::CMPG_DOUBLE => Ok(self.cmp(cx, insn, InsnType::CMP_G, &arg_type::DOUBLE)),

			Opcode::GOTO => Ok(GotoNode::new_int(cx, insn.get_target())),

			Opcode::JAVA_JSR => {
				cx.root.arenas.methods[self.method].add_a_flag(AFlag::RESOLVE_JAVA_JSR);
				let jsr = JsrNode::new_int(cx, insn.get_target());
				let res = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(arg_type::UNKNOWN_INT.clone()));
				InsnNode::set_result(cx, jsr, Some(res));
				Ok(jsr)
			}

			Opcode::JAVA_RET => {
				cx.root.arenas.methods[self.method].add_a_flag(AFlag::RESOLVE_JAVA_JSR);
				let arg = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(arg_type::UNKNOWN_INT.clone()));
				Ok(self.insn_insn_type_register_arg_insn_arg(cx, InsnType::JAVA_RET, None, arg))
			}

			Opcode::THROW => {
				let arg = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(arg_type::THROWABLE.clone()));
				Ok(self.insn_insn_type_register_arg_insn_arg(cx, InsnType::THROW, None, arg))
			}

			Opcode::MOVE_EXCEPTION => {
				// Post dominators required for try/catch block processing
				cx.root.arenas.methods[self.method].add_a_flag(AFlag::COMPUTE_POST_DOM);
				let res =
					insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(arg_type::UNKNOWN_OBJECT_NO_ARRAY.clone()));
				Ok(self.insn_insn_type_register_arg(cx, InsnType::MOVE_EXCEPTION, Some(res)))
			}

			Opcode::RETURN_VOID => Ok(InsnNode::new_insn_type_int(cx, InsnType::RETURN, 0)),

			Opcode::RETURN => {
				let ret_type = MethodNode::get_return_type(cx.root, self.method);
				let arg = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(ret_type));
				Ok(self.insn_insn_type_register_arg_insn_arg(cx, InsnType::RETURN, None, arg))
			}

			Opcode::INSTANCE_OF => {
				let inst_type = arg_type::parse_string(&insn.get_index_as_type());
				let inst_insn = IndexInsnNode::new(cx, InsnType::INSTANCE_OF, InsnIndex::Type(inst_type), 1);
				let res = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(arg_type::BOOLEAN.clone()));
				InsnNode::set_result(cx, inst_insn, Some(res));
				let arg = insn_arg::reg_insn_data_int_arg_type(cx, insn, 1, Some(arg_type::UNKNOWN_OBJECT.clone()));
				InsnNode::add_arg(cx, inst_insn, arg);
				Ok(inst_insn)
			}

			Opcode::CHECK_CAST => {
				let cast_type = arg_type::parse_string(&insn.get_index_as_type());
				let check_cast_insn = IndexInsnNode::new(cx, InsnType::CHECK_CAST, InsnIndex::Type(cast_type.clone()), 1);
				let res = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(cast_type));
				InsnNode::set_result(cx, check_cast_insn, Some(res));
				let arg_num = if insn.get_regs_count() == 2 { 1 } else { 0 };
				let arg = insn_arg::reg_insn_data_int_arg_type(cx, insn, arg_num, Some(arg_type::UNKNOWN_OBJECT.clone()));
				InsnNode::add_arg(cx, check_cast_insn, arg);
				Ok(check_cast_insn)
			}

			Opcode::IGET => {
				let iget_fld = field_info::from_ref(cx.root, &*insn.get_index_as_field().get());
				let iget_insn = IndexInsnNode::new(cx, InsnType::IGET, InsnIndex::Field(iget_fld), 1);
				let res_type = self.try_resolve_field_type(cx, iget_fld);
				let res = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(res_type));
				InsnNode::set_result(cx, iget_insn, Some(res));
				let decl_type = ClassInfo::get_type(cx.root, FieldInfo::get_decl_class(cx.root, iget_fld));
				let arg = insn_arg::reg_insn_data_int_arg_type(cx, insn, 1, Some(decl_type));
				InsnNode::add_arg(cx, iget_insn, arg);
				Ok(iget_insn)
			}

			Opcode::IPUT => {
				let iput_fld = field_info::from_ref(cx.root, &*insn.get_index_as_field().get());
				let iput_insn = IndexInsnNode::new(cx, InsnType::IPUT, InsnIndex::Field(iput_fld), 2);
				let val_type = self.try_resolve_field_type(cx, iput_fld);
				let val = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(val_type));
				InsnNode::add_arg(cx, iput_insn, val);
				let decl_type = ClassInfo::get_type(cx.root, FieldInfo::get_decl_class(cx.root, iput_fld));
				let arg = insn_arg::reg_insn_data_int_arg_type(cx, insn, 1, Some(decl_type));
				InsnNode::add_arg(cx, iput_insn, arg);
				Ok(iput_insn)
			}

			Opcode::SGET => {
				let sget_fld = field_info::from_ref(cx.root, &*insn.get_index_as_field().get());
				let sget_insn = IndexInsnNode::new(cx, InsnType::SGET, InsnIndex::Field(sget_fld), 0);
				let res_type = self.try_resolve_field_type(cx, sget_fld);
				let res = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(res_type));
				InsnNode::set_result(cx, sget_insn, Some(res));
				Ok(sget_insn)
			}

			Opcode::SPUT => {
				let sput_fld = field_info::from_ref(cx.root, &*insn.get_index_as_field().get());
				let sput_insn = IndexInsnNode::new(cx, InsnType::SPUT, InsnIndex::Field(sput_fld), 1);
				let val_type = self.try_resolve_field_type(cx, sput_fld);
				let val = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(val_type));
				InsnNode::add_arg(cx, sput_insn, val);
				Ok(sput_insn)
			}

			Opcode::ARRAY_LENGTH => {
				let arr_len_insn = InsnNode::new_insn_type_int(cx, InsnType::ARRAY_LENGTH, 1);
				let res = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(arg_type::INT.clone()));
				InsnNode::set_result(cx, arr_len_insn, Some(res));
				let arg = insn_arg::reg_insn_data_int_arg_type(
					cx,
					insn,
					1,
					Some(arg_type::array_arg_type(&arg_type::UNKNOWN)),
				);
				InsnNode::add_arg(cx, arr_len_insn, arg);
				Ok(arr_len_insn)
			}

			Opcode::AGET => {
				Ok(self.array_get_insn_data_arg_type_arg_type(cx, insn, &arg_type::INT_FLOAT, &arg_type::NARROW_NUMBERS_NO_BOOL))
			}
			Opcode::AGET_BOOLEAN => Ok(self.array_get_insn_data_arg_type(cx, insn, &arg_type::BOOLEAN)),
			Opcode::AGET_BYTE => {
				Ok(self.array_get_insn_data_arg_type_arg_type(cx, insn, &arg_type::BYTE, &arg_type::NARROW_INTEGRAL))
			}
			Opcode::AGET_BYTE_BOOLEAN => Ok(self.array_get_insn_data_arg_type(cx, insn, &arg_type::BYTE_BOOLEAN)),
			Opcode::AGET_CHAR => Ok(self.array_get_insn_data_arg_type(cx, insn, &arg_type::CHAR)),
			Opcode::AGET_SHORT => Ok(self.array_get_insn_data_arg_type(cx, insn, &arg_type::SHORT)),
			Opcode::AGET_WIDE => Ok(self.array_get_insn_data_arg_type(cx, insn, &arg_type::WIDE)),
			Opcode::AGET_OBJECT => Ok(self.array_get_insn_data_arg_type(cx, insn, &arg_type::UNKNOWN_OBJECT)),

			Opcode::APUT => {
				Ok(self.array_put_insn_data_arg_type_arg_type(cx, insn, &arg_type::INT_FLOAT, &arg_type::NARROW_NUMBERS_NO_BOOL))
			}
			Opcode::APUT_BOOLEAN => Ok(self.array_put_insn_data_arg_type(cx, insn, &arg_type::BOOLEAN)),
			Opcode::APUT_BYTE => Ok(self.array_put_insn_data_arg_type(cx, insn, &arg_type::BYTE)),
			Opcode::APUT_BYTE_BOOLEAN => Ok(self.array_put_insn_data_arg_type(cx, insn, &arg_type::BYTE_BOOLEAN)),
			Opcode::APUT_CHAR => Ok(self.array_put_insn_data_arg_type(cx, insn, &arg_type::CHAR)),
			Opcode::APUT_SHORT => Ok(self.array_put_insn_data_arg_type(cx, insn, &arg_type::SHORT)),
			Opcode::APUT_WIDE => Ok(self.array_put_insn_data_arg_type(cx, insn, &arg_type::WIDE)),
			Opcode::APUT_OBJECT => Ok(self.array_put_insn_data_arg_type(cx, insn, &arg_type::UNKNOWN_OBJECT)),

			Opcode::INVOKE_STATIC => Ok(self.invoke(cx, insn, InvokeType::STATIC, false)),

			Opcode::INVOKE_STATIC_RANGE => Ok(self.invoke(cx, insn, InvokeType::STATIC, true)),

			Opcode::INVOKE_DIRECT => Ok(self.invoke(cx, insn, InvokeType::DIRECT, false)),
			Opcode::INVOKE_INTERFACE => Ok(self.invoke(cx, insn, InvokeType::INTERFACE, false)),
			Opcode::INVOKE_SUPER => Ok(self.invoke(cx, insn, InvokeType::SUPER, false)),
			Opcode::INVOKE_VIRTUAL => Ok(self.invoke(cx, insn, InvokeType::VIRTUAL, false)),
			Opcode::INVOKE_CUSTOM => Ok(self.invoke_custom(cx, insn, false)),
			Opcode::INVOKE_SPECIAL => Ok(self.invoke_special(cx, insn)),
			Opcode::INVOKE_POLYMORPHIC => Ok(self.invoke_polymorphic(cx, insn, false)),

			Opcode::INVOKE_DIRECT_RANGE => Ok(self.invoke(cx, insn, InvokeType::DIRECT, true)),
			Opcode::INVOKE_INTERFACE_RANGE => Ok(self.invoke(cx, insn, InvokeType::INTERFACE, true)),
			Opcode::INVOKE_SUPER_RANGE => Ok(self.invoke(cx, insn, InvokeType::SUPER, true)),
			Opcode::INVOKE_VIRTUAL_RANGE => Ok(self.invoke(cx, insn, InvokeType::VIRTUAL, true)),
			Opcode::INVOKE_CUSTOM_RANGE => Ok(self.invoke_custom(cx, insn, true)),
			Opcode::INVOKE_POLYMORPHIC_RANGE => Ok(self.invoke_polymorphic(cx, insn, true)),

			Opcode::NEW_INSTANCE => {
				let cls_type = arg_type::parse_string(&insn.get_index_as_type());
				let new_inst_insn = IndexInsnNode::new(cx, InsnType::NEW_INSTANCE, InsnIndex::Type(cls_type.clone()), 0);
				let res = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(cls_type));
				InsnNode::set_result(cx, new_inst_insn, Some(res));
				Ok(new_inst_insn)
			}

			Opcode::NEW_ARRAY => Ok(self.make_new_array(cx, insn)),

			Opcode::FILL_ARRAY_DATA => {
				let arg = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(arg_type::UNKNOWN_ARRAY.clone()));
				Ok(FillArrayInsn::new(cx, arg, insn.get_target()))
			}
			Opcode::FILL_ARRAY_DATA_PAYLOAD => {
				// JAVA: Objects.requireNonNull(insn.getPayload())
				let _payload = insn.get_payload().expect("NPE: Objects.requireNonNull(insn.getPayload())");
				// JAVA: return new FillArrayData((IArrayPayload) payload);
				todo!(
					"InsnDecoder.java:454: (IArrayPayload) payload needs a checked cast from Shared<dyn ICustomPayload> \
					 to an IArrayPayload; Shared::downcast takes a concrete type and the only implementor \
					 DexArrayPayload lives in jadx-dex-input (not a jadx-core dependency); then \
					 FillArrayData::new_i_array_payload(cx, payload)"
				)
			}

			Opcode::FILLED_NEW_ARRAY => Ok(self.filled_new_array(cx, insn, false)),
			Opcode::FILLED_NEW_ARRAY_RANGE => Ok(self.filled_new_array(cx, insn, true)),

			Opcode::PACKED_SWITCH => Ok(self.make_switch(cx, insn, true)),
			Opcode::SPARSE_SWITCH => Ok(self.make_switch(cx, insn, false)),

			Opcode::PACKED_SWITCH_PAYLOAD | Opcode::SPARSE_SWITCH_PAYLOAD => {
				// JAVA: (ISwitchPayload) insn.getPayload(): a null cast passes, then the SwitchData
				// constructor dereferences it (NPE).
				let payload = insn.get_payload().map(|p| cast_switch_payload(&p));
				let payload = payload.expect("NPE: SwitchData(null payload)");
				let guard = payload.get();
				Ok(SwitchData::new(cx, &*guard))
			}

			Opcode::MONITOR_ENTER => {
				let arg = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(arg_type::UNKNOWN_OBJECT.clone()));
				Ok(self.insn_insn_type_register_arg_insn_arg(cx, InsnType::MONITOR_ENTER, None, arg))
			}

			Opcode::MONITOR_EXIT => {
				let arg = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(arg_type::UNKNOWN_OBJECT.clone()));
				Ok(self.insn_insn_type_register_arg_insn_arg(cx, InsnType::MONITOR_EXIT, None, arg))
			}

			#[allow(unreachable_patterns)]
			_ => {
				// JAVA: throw new DecodeException("Unknown instruction: '" + insn + '\'');
				let insn_str: JStr = todo!(
					"InsnDecoder.java:479: `\"\" + insn` needs InsnData.toString(), but the InsnData trait \
					 declares no to_jstring (only DexInsnData has an inherent one)"
				);
				let mut msg = JStrBuilder::new();
				msg.append_str("Unknown instruction: '").append(&insn_str).append_char('\'' as u16);
				Err(decode_exception::new_string(msg.build()))
			}
		}
	}

	/// Java `private SwitchInsn makeSwitch(InsnData insn, boolean packed)`.
	fn make_switch(&self, cx: &mut Ctx<'_>, insn: &dyn InsnData, packed: bool) -> InsnId {
		let arg = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(arg_type::NARROW_INTEGRAL.clone()));
		let sw_insn = SwitchInsn::new(cx, arg, insn.get_target(), packed);
		let payload = insn.get_payload();
		if let Some(payload) = payload {
			let sw_payload = cast_switch_payload(&payload);
			let data = {
				let guard = sw_payload.get();
				SwitchData::new(cx, &*guard)
			};
			SwitchInsn::attach_switch_data(cx, sw_insn, data, insn.get_target());
		}
		cx.root.arenas.methods[self.method].add_a_flag(AFlag::COMPUTE_POST_DOM);
		code_features_attr::add(cx.root, self.method, CodeFeature::SWITCH);
		sw_insn
	}

	/// Java `private InsnNode makeNewArray(InsnData insn)`.
	fn make_new_array(&self, cx: &mut Ctx<'_>, insn: &dyn InsnData) -> InsnId {
		let index_type = arg_type::parse_string(&insn.get_index_as_type());
		// NEW_ARRAY literal = dimensions to wrap the operand by: 0 if it is already the full array type
		// (dalvik new-array, java multianewarray), 1 for newarray/anewarray (operand is the element type)
		let dim = insn.get_literal() as i32;
		let arr_type = if dim == 0 { index_type } else { arg_type::array_arg_type_int(&index_type, dim) };
		let regs_count = insn.get_regs_count();
		let new_arr = NewArrayNode::new(cx, arr_type.clone(), regs_count.wrapping_sub(1));
		let res = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(arr_type));
		InsnNode::set_result(cx, new_arr, Some(res));
		let mut i = 1;
		while i < regs_count {
			let arg = insn_arg::type_immutable_reg_insn_data_int_arg_type(cx, insn, i, Some(arg_type::INT.clone()));
			InsnNode::add_arg(cx, new_arr, arg);
			i += 1;
		}
		code_features_attr::add(cx.root, self.method, CodeFeature::NEW_ARRAY);
		new_arr
	}

	/// Java `private ArgType tryResolveFieldType(FieldInfo igetFld)`.
	fn try_resolve_field_type(&self, cx: &mut Ctx<'_>, iget_fld: FieldInfoId) -> ArgType {
		let field_node = cx.root.resolve_field(iget_fld);
		if let Some(field_node) = field_node {
			return FieldNode::get_type(cx.root, field_node);
		}
		FieldInfo::get_type(cx.root, iget_fld)
	}

	/// Java `private InsnNode filledNewArray(InsnData insn, boolean isRange)`.
	fn filled_new_array(&self, cx: &mut Ctx<'_>, insn: &dyn InsnData, is_range: bool) -> InsnId {
		let arr_type = arg_type::parse_string(&insn.get_index_as_type());
		let el_type = arr_type.get_array_element();
		// JAVA: elType.isPrimitive() dereferences elType (NPE when the type is not an array)
		let el_type: ArgType = el_type.expect("NPE: filledNewArray elType is null");
		let type_immutable = el_type.is_primitive();
		let regs_count = insn.get_regs_count();
		let mut regs: Vec<ArgId> = Vec::with_capacity(usize::try_from(regs_count).expect("NegativeArraySizeException"));
		if is_range {
			let mut r = insn.get_reg(0);
			let mut i = 0;
			while i < regs_count {
				regs.push(insn_arg::reg_int_arg_type_boolean(cx, r, Some(el_type.clone()), type_immutable));
				r = r.wrapping_add(1);
				i += 1;
			}
		} else {
			let mut i = 0;
			while i < regs_count {
				let reg_num = insn.get_reg(i);
				regs.push(insn_arg::reg_int_arg_type_boolean(cx, reg_num, Some(el_type.clone()), type_immutable));
				i += 1;
			}
		}
		let node = FilledNewArrayNode::new(cx, el_type, regs.len() as i32);
		// node.setResult(resReg == -1 ? null : InsnArg.reg(resReg, arrType));
		for arg in regs {
			InsnNode::add_arg(cx, node, arg);
		}
		node
	}

	/// Java `private InsnNode cmp(InsnData insn, InsnType itype, ArgType argType)`.
	fn cmp(&self, cx: &mut Ctx<'_>, insn: &dyn InsnData, itype: InsnType, arg_type: &ArgType) -> InsnId {
		let inode = InsnNode::new_insn_type_int(cx, itype, 2);
		let res = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(arg_type::INT.clone()));
		InsnNode::set_result(cx, inode, Some(res));
		let a = insn_arg::reg_insn_data_int_arg_type(cx, insn, 1, Some(arg_type.clone()));
		InsnNode::add_arg(cx, inode, a);
		let b = insn_arg::reg_insn_data_int_arg_type(cx, insn, 2, Some(arg_type.clone()));
		InsnNode::add_arg(cx, inode, b);
		inode
	}

	/// Java `private InsnNode cast(InsnData insn, ArgType from, ArgType to)`.
	fn cast(&self, cx: &mut Ctx<'_>, insn: &dyn InsnData, from: &ArgType, to: &ArgType) -> InsnId {
		let inode = IndexInsnNode::new(cx, InsnType::CAST, InsnIndex::Type(to.clone()), 1);
		let res = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(to.clone()));
		InsnNode::set_result(cx, inode, Some(res));
		let arg = insn_arg::reg_insn_data_int_arg_type(cx, insn, 1, Some(from.clone()));
		InsnNode::add_arg(cx, inode, arg);
		inode
	}

	/// Java `private InsnNode invokeCustom(InsnData insn, boolean isRange)`.
	fn invoke_custom(&self, cx: &mut Ctx<'_>, insn: &dyn InsnData, is_range: bool) -> InsnId {
		invoke_custom_builder::build(cx, self.method, insn, is_range)
	}

	/// Java `private InsnNode invokePolymorphic(InsnData insn, boolean isRange)`.
	fn invoke_polymorphic(&self, cx: &mut Ctx<'_>, insn: &dyn InsnData, is_range: bool) -> InsnId {
		let mth_ref = insn_data_utils::get_method_ref(insn);
		let Some(mth_ref) = mth_ref else {
			// JAVA: "Failed to load method reference for insn: " + insn
			let insn_str: JStr = todo!(
				"InsnDecoder.java:586: `\"\" + insn` needs InsnData.toString(), but the InsnData trait \
				 declares no to_jstring (only DexInsnData has an inherent one)"
			);
			let mut msg = JStrBuilder::new();
			msg.append_str("Failed to load method reference for insn: ").append(&insn_str);
			throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
		};
		let call_mth = method_info::from_ref(cx.root, &mut *mth_ref.get());
		let proto: Box<dyn IMethodProto> = insn.get_index_as_proto(insn.get_target());

		// expand call args
		let args = utils::collection_map(proto.get_arg_types(), |t| arg_type::parse_string(t));
		let return_type = arg_type::parse_string(&proto.get_return_type());
		let decl_class = MethodInfo::get_decl_class(cx.root, call_mth);
		let name = MethodInfo::get_name(cx.root, call_mth);
		let effective_call_mth = method_info::from_details(cx.root, decl_class, name, args, return_type);
		InvokePolymorphicNode::new_method_info_insn_data_i_method_proto_method_info_boolean(
			cx,
			effective_call_mth,
			insn,
			proto,
			call_mth,
			is_range,
		)
	}

	/// Java `private InsnNode invokeSpecial(InsnData insn)`.
	fn invoke_special(&self, cx: &mut Ctx<'_>, insn: &dyn InsnData) -> InsnId {
		let mth_ref = insn_data_utils::get_method_ref(insn);
		let Some(mth_ref) = mth_ref else {
			// JAVA: "Failed to load method reference for insn: " + insn
			let insn_str: JStr = todo!(
				"InsnDecoder.java:603: `\"\" + insn` needs InsnData.toString(), but the InsnData trait \
				 declares no to_jstring (only DexInsnData has an inherent one)"
			);
			let mut msg = JStrBuilder::new();
			msg.append_str("Failed to load method reference for insn: ").append(&insn_str);
			throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
		};
		let mth_info = method_info::from_ref(cx.root, &mut *mth_ref.get());
		// convert 'special' to 'direct/super' same as dx
		let type_: InvokeType;
		let is_constructor = MethodInfo::is_constructor(cx.root, mth_info);
		let same_cls = is_constructor || {
			let parent_class = MethodNode::get_parent_class(cx.root, self.method);
			let parent_cls_info = ClassNode::get_class_info(cx.root, parent_class);
			// JAVA: Objects.equals(mthInfo.getDeclClass(), parentClass.getClassInfo()); declClass is
			// never null (OWNERSHIP.tsv MethodInfo.declClass)
			ClassInfo::java_equals(cx.root, MethodInfo::get_decl_class(cx.root, mth_info), Some(parent_cls_info))
		};
		if same_cls {
			type_ = InvokeType::DIRECT;
		} else {
			type_ = InvokeType::SUPER;
		}
		InvokeNode::new_method_info_insn_data_invoke_type_boolean(cx, mth_info, insn, type_, false)
	}

	/// Java `private InsnNode invoke(InsnData insn, InvokeType type, boolean isRange)`.
	fn invoke(&self, cx: &mut Ctx<'_>, insn: &dyn InsnData, type_: InvokeType, is_range: bool) -> InsnId {
		let mth_ref = insn_data_utils::get_method_ref(insn);
		let Some(mth_ref) = mth_ref else {
			// JAVA: "Failed to load method reference for insn: " + insn
			let insn_str: JStr = todo!(
				"InsnDecoder.java:619: `\"\" + insn` needs InsnData.toString(), but the InsnData trait \
				 declares no to_jstring (only DexInsnData has an inherent one)"
			);
			let mut msg = JStrBuilder::new();
			msg.append_str("Failed to load method reference for insn: ").append(&insn_str);
			throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
		};
		let mth_info = method_info::from_ref(cx.root, &mut *mth_ref.get());
		InvokeNode::new_method_info_insn_data_invoke_type_boolean(cx, mth_info, insn, type_, is_range)
	}

	/// Java `private InsnNode arrayGet(InsnData insn, ArgType argType)`.
	fn array_get_insn_data_arg_type(&self, cx: &mut Ctx<'_>, insn: &dyn InsnData, arg_type: &ArgType) -> InsnId {
		self.array_get_insn_data_arg_type_arg_type(cx, insn, arg_type, arg_type)
	}

	/// Java `private InsnNode arrayGet(InsnData insn, ArgType arrElemType, ArgType resType)`.
	fn array_get_insn_data_arg_type_arg_type(
		&self,
		cx: &mut Ctx<'_>,
		insn: &dyn InsnData,
		arr_elem_type: &ArgType,
		res_type: &ArgType,
	) -> InsnId {
		let inode = InsnNode::new_insn_type_int(cx, InsnType::AGET, 2);
		let res = insn_arg::type_immutable_if_known_reg(cx, insn, 0, Some(res_type.clone()));
		InsnNode::set_result(cx, inode, Some(res));
		let arr = insn_arg::type_immutable_if_known_reg(cx, insn, 1, Some(arg_type::array_arg_type(arr_elem_type)));
		InsnNode::add_arg(cx, inode, arr);
		let index = insn_arg::reg_insn_data_int_arg_type(cx, insn, 2, Some(arg_type::NARROW_INTEGRAL.clone()));
		InsnNode::add_arg(cx, inode, index);
		inode
	}

	/// Java `private InsnNode arrayPut(InsnData insn, ArgType argType)`.
	fn array_put_insn_data_arg_type(&self, cx: &mut Ctx<'_>, insn: &dyn InsnData, arg_type: &ArgType) -> InsnId {
		self.array_put_insn_data_arg_type_arg_type(cx, insn, arg_type, arg_type)
	}

	/// Java `private InsnNode arrayPut(InsnData insn, ArgType arrElemType, ArgType argType)`.
	fn array_put_insn_data_arg_type_arg_type(
		&self,
		cx: &mut Ctx<'_>,
		insn: &dyn InsnData,
		arr_elem_type: &ArgType,
		arg_type: &ArgType,
	) -> InsnId {
		let inode = InsnNode::new_insn_type_int(cx, InsnType::APUT, 3);
		let arr = insn_arg::type_immutable_if_known_reg(cx, insn, 1, Some(arg_type::array_arg_type(arr_elem_type)));
		InsnNode::add_arg(cx, inode, arr);
		let index = insn_arg::reg_insn_data_int_arg_type(cx, insn, 2, Some(arg_type::NARROW_INTEGRAL.clone()));
		InsnNode::add_arg(cx, inode, index);
		let val = insn_arg::type_immutable_if_known_reg(cx, insn, 0, Some(arg_type.clone()));
		InsnNode::add_arg(cx, inode, val);
		inode
	}

	/// Java `private InsnNode arith(InsnData insn, ArithOp op, ArgType type)`.
	fn arith(&self, cx: &mut Ctx<'_>, insn: &dyn InsnData, op: ArithOp, type_: &ArgType) -> InsnId {
		arith_node::build(cx, insn, op, type_)
	}

	/// Java `private InsnNode arithLit(InsnData insn, ArithOp op, ArgType type)`.
	fn arith_lit(&self, cx: &mut Ctx<'_>, insn: &dyn InsnData, op: ArithOp, type_: &ArgType) -> InsnId {
		arith_node::build_lit(cx, insn, op, type_)
	}

	/// Java `private InsnNode neg(InsnData insn, ArgType type)`.
	fn neg(&self, cx: &mut Ctx<'_>, insn: &dyn InsnData, type_: &ArgType) -> InsnId {
		let inode = InsnNode::new_insn_type_int(cx, InsnType::NEG, 1);
		let res = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(type_.clone()));
		InsnNode::set_result(cx, inode, Some(res));
		let arg = insn_arg::reg_insn_data_int_arg_type(cx, insn, 1, Some(type_.clone()));
		InsnNode::add_arg(cx, inode, arg);
		inode
	}

	/// Java `private InsnNode not(InsnData insn, ArgType type)`.
	fn not(&self, cx: &mut Ctx<'_>, insn: &dyn InsnData, type_: &ArgType) -> InsnId {
		let inode = InsnNode::new_insn_type_int(cx, InsnType::NOT, 1);
		let res = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(type_.clone()));
		InsnNode::set_result(cx, inode, Some(res));
		let arg = insn_arg::reg_insn_data_int_arg_type(cx, insn, 1, Some(type_.clone()));
		InsnNode::add_arg(cx, inode, arg);
		inode
	}

	/// Java `private InsnNode insn(InsnType type, RegisterArg res)`.
	fn insn_insn_type_register_arg(&self, cx: &mut Ctx<'_>, type_: InsnType, res: Option<ArgId>) -> InsnId {
		let node = InsnNode::new_insn_type_int(cx, type_, 0);
		InsnNode::set_result(cx, node, res);
		node
	}

	/// Java `private InsnNode insn(InsnType type, RegisterArg res, InsnArg arg)`.
	fn insn_insn_type_register_arg_insn_arg(
		&self,
		cx: &mut Ctx<'_>,
		type_: InsnType,
		res: Option<ArgId>,
		arg: ArgId,
	) -> InsnId {
		let node = InsnNode::new_insn_type_int(cx, type_, 1);
		InsnNode::set_result(cx, node, res);
		InsnNode::add_arg(cx, node, arg);
		node
	}
}
