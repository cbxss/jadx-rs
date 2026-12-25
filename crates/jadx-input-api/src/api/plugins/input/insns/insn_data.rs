// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/insns/InsnData.java

use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::api::plugins::input::data::i_call_site::ICallSite;
use crate::api::plugins::input::data::i_field_ref::IFieldRef;
use crate::api::plugins::input::data::i_method_handle::IMethodHandle;
use crate::api::plugins::input::data::i_method_proto::IMethodProto;
use crate::api::plugins::input::data::i_method_ref::IMethodRef;
use crate::api::plugins::input::insns::custom::i_custom_payload::ICustomPayload;
use crate::api::plugins::input::insns::insn_index_type::InsnIndexType;
use crate::api::plugins::input::insns::opcode::Opcode;

/// Java `public interface InsnData`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity`, empty Rust column, implementor `DexInsnData`
/// (`jadx.plugins.input.dex.insns.DexInsnData`). Other Java implementors (in the Java input
/// plugin) are outside the Rust scope.
///
/// No fields and no constants. None of the members is overloaded in OVERLOADS.tsv, so each keeps
/// its plain snake_case name. No `cx`/`root` is needed: these are input-API data accessors.
///
/// Representation of the reference-typed returns follows the sibling input-API interfaces:
/// - identity interfaces with an empty Rust column (`ICallSite`, `IFieldRef`, `IMethodRef`,
///   `IMethodHandle`, `ICustomPayload`) are held as `Shared<dyn ..>` (PORTING.md resolved
///   question 9); a Java `null` is `Option<..>`, which applies to `getPayload()`
///   (`DexInsnData.payload` is `@Nullable` in OWNERSHIP.tsv) and to `getIndexAsProto()` /
///   `getIndexAsMethodHandle()` (the Java-input implementor `JavaInsnData` returns `null`).
/// - `IMethodProto` is `identity|java` and is owned by its holder (`InvokePolymorphicNode.proto`
///   is `IMethodProto` by value in OWNERSHIP.tsv), so `getIndexAsProto` returns `Option<Box<dyn IMethodProto>>`.
///
/// `decode()` fills the lazily decoded fields of the implementor, so it takes `&mut self`.
/// Callers holding a shared instance reach it through the owner.
pub trait InsnData {
	/// Java `void decode()`: decodes the instruction's fields from the raw code units.
	fn decode(&mut self);

	/// Java `int getOffset()`: offset within method.
	fn get_offset(&self) -> i32;

	/// Java `int getFileOffset()`: offset within dex file.
	fn get_file_offset(&self) -> i32;

	/// Java `Opcode getOpcode()`.
	fn get_opcode(&self) -> Opcode;

	/// Java `String getOpcodeMnemonic()`.
	fn get_opcode_mnemonic(&self) -> JStr;

	/// Java `byte[] getByteCode()`: the raw code units of the instruction. The in-scope
	/// implementor `DexInsnData` returns a freshly allocated array
	/// (`SectionReader.getByteCode` -> `Vec<i8>`), so this returns an owned `Vec<i8>`.
	fn get_byte_code(&self) -> Vec<i8>;

	/// Java `InsnIndexType getIndexType()`.
	fn get_index_type(&self) -> InsnIndexType;

	/// Java `int getRawOpcodeUnit()`.
	fn get_raw_opcode_unit(&self) -> i32;

	/// Java `int getRegsCount()`.
	fn get_regs_count(&self) -> i32;

	/// Java `int getReg(int argNum)`.
	fn get_reg(&self, arg_num: i32) -> i32;

	/// Workaround to set result reg without additional move-result insn
	///
	/// @return result reg number or -1 if not needed
	fn get_result_reg(&self) -> i32;

	/// Java `long getLiteral()`.
	fn get_literal(&self) -> i64;

	/// Java `int getTarget()`.
	fn get_target(&self) -> i32;

	/// Java `int getIndex()`.
	fn get_index(&self) -> i32;

	/// Not Java: a key for the constant pool entry `getIndex()` points to (the same key always
	/// means the same entry of the same input file), or `None` if the input can't give one. Lets a
	/// scan of all instructions resolve each entry once.
	fn get_index_key(&self) -> Option<u64> {
		None
	}

	/// Java `String getIndexAsString()`.
	fn get_index_as_string(&self) -> JStr;

	/// Java `String getIndexAsType()`.
	fn get_index_as_type(&self) -> JStr;

	/// Java `IFieldRef getIndexAsField()`.
	fn get_index_as_field(&self) -> Shared<dyn IFieldRef>;

	/// Java `IMethodRef getIndexAsMethod()`.
	fn get_index_as_method(&self) -> Shared<dyn IMethodRef>;

	/// Java `ICallSite getIndexAsCallSite()`.
	fn get_index_as_call_site(&self) -> Shared<dyn ICallSite>;

	/// Java `IMethodProto getIndexAsProto(int protoIndex)`: `None` where the implementor returns
	/// Java `null` (`JavaInsnData`); callers dereference with an NPE `expect` where Java does.
	fn get_index_as_proto(&self, proto_index: i32) -> Option<Box<dyn IMethodProto>>;

	/// Java `IMethodHandle getIndexAsMethodHandle()`: `None` where the implementor returns
	/// Java `null` (`JavaInsnData`).
	fn get_index_as_method_handle(&self) -> Option<Shared<dyn IMethodHandle>>;

	/// Java `ICustomPayload getPayload()`: `None` for instructions without a payload (Java `null`).
	fn get_payload(&self) -> Option<Shared<dyn ICustomPayload>>;

	/// Java `Object.toString()`, reached virtually through the interface (e.g. `"" + insn` in
	/// `ArithNode.build`/`buildLit` exception messages). Not declared in the Java interface; the
	/// in-scope implementor `DexInsnData` overrides `toString`, so this is a required method
	/// returning that exact text (PORTING.md: `toString()` -> `fn to_jstring(&self) -> JStr`).
	fn to_jstring(&self) -> JStr;
}
