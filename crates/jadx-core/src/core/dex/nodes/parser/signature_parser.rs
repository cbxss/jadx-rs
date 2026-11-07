// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/parser/SignatureParser.java

use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;
use jadx_input_api::api::plugins::input::data::attributes::types::signature_attr::SignatureAttr;

use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::instructions::args::arg_type::{self, ArgType, WildcardBound};
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::java::exceptions::{throw, ILLEGAL_ARGUMENT_EXCEPTION};
use crate::java::{JavaThrowable, JList, JStr, JStrBuilder};

// JAVA: private static final Logger LOG = LoggerFactory.getLogger(SignatureParser.class);
// (unused in Java; `tracing` needs no logger field)

const STOP_CHAR: u16 = 0;

/// Java `public class SignatureParser` (TYPES.tsv: value, identity).
pub struct SignatureParser {
	sign: JStr,
	end: i32,
	pos: i32,
	mark: i32,
}

impl SignatureParser {
	/// Java `public SignatureParser(String signature)`.
	pub fn new(signature: JStr) -> SignatureParser {
		let end = signature.len_utf16() as i32;
		SignatureParser { sign: signature, end, pos: -1, mark: 0 }
	}

	/// Java `@Nullable public static SignatureParser fromNode(IAttributeNode node)`.
	pub fn from_node<N: IAttributeNode>(node: &N) -> Option<SignatureParser> {
		let signature = Self::get_signature_i_attribute_node(node);
		let signature = match signature {
			None => return None,
			Some(s) => s,
		};
		Some(SignatureParser::new(signature))
	}

	/// Java `@Nullable public static String getSignature(IAttributeNode node)`.
	pub fn get_signature_i_attribute_node<N: IAttributeNode>(node: &N) -> Option<JStr> {
		let attr = node.get::<SignatureAttr>(&jadx_attr_type::SIGNATURE);
		let attr = match attr {
			None => return None,
			Some(a) => a,
		};
		// JAVA: `attr.getSignature()`, which can be null
		attr.get().get_signature().cloned()
	}

	fn next(&mut self) -> u16 {
		self.pos = self.pos.wrapping_add(1);
		if self.pos >= self.end {
			return STOP_CHAR;
		}
		self.sign.char_at(self.pos)
	}

	fn look_ahead(&self, ch: u16) -> bool {
		let next = self.pos.wrapping_add(1);
		next < self.end && self.sign.char_at(next) == ch
	}

	fn mark(&mut self) {
		self.mark = self.pos;
	}

	/// Exclusive slice.
	///
	/// @return string from 'mark' to current position (not including current character)
	fn slice(&self) -> JStr {
		let start = if self.mark == -1 { 0 } else { self.mark };
		if start >= self.pos {
			return JStr::from("");
		}
		self.sign.substring(start, self.pos)
	}

	/// Inclusive slice (includes current character)
	fn inclusive_slice(&self) -> JStr {
		let mut start = self.mark;
		if start == -1 {
			start = 0;
		}
		let last = self.pos.wrapping_add(1);
		if start >= last {
			return JStr::from("");
		}
		self.sign.substring(start, last)
	}

	fn skip_until(&mut self, until_char: u16) -> bool {
		let start_pos = self.pos;
		loop {
			if self.look_ahead(until_char) {
				return true;
			}
			let ch = self.next();
			if ch == STOP_CHAR {
				self.pos = start_pos;
				return false;
			}
		}
	}

	fn consume(&mut self, exp: u16) {
		let c = self.next();
		if exp != c {
			let mut sb = JStrBuilder::new();
			sb.append_str("Consume wrong char: '")
				.append_char(c)
				.append_str("' != '")
				.append_char(exp)
				.append_str("', sign: ")
				.append(&self.debug_string());
			throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()));
		}
	}

	fn try_consume(&mut self, exp: u16) -> bool {
		if self.look_ahead(exp) {
			self.next();
			return true;
		}
		false
	}

	/// Java `@Nullable public String consumeUntil(char lastChar)`.
	pub fn consume_until(&mut self, last_char: u16) -> Option<JStr> {
		self.mark();
		if self.skip_until(last_char) { Some(self.inclusive_slice()) } else { None }
	}

	/// Java `public ArgType consumeType()`; Java returns null at end of signature.
	pub fn consume_type(&mut self) -> Option<ArgType> {
		let ch = self.next();
		match ch {
			0x4c /* 'L' */ => {
				let obj = self.consume_object_type(false);
				if let Some(obj) = obj {
					return Some(obj);
				}
			}
			0x54 /* 'T' */ => {
				self.next();
				self.mark();
				let type_var_name = self.consume_until(b';' as u16);
				if let Some(type_var_name) = type_var_name {
					self.consume(b';' as u16);
					if type_var_name.contains(&JStr::from(")")) {
						let mut sb = JStrBuilder::new();
						sb.append_str("Bad name for type variable: ").append(&type_var_name);
						throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()));
					}
					return Some(arg_type::generic_type_string(&type_var_name));
				}
			}

			0x5b /* '[' */ => {
				// JAVA: ArgType.array(consumeType()) with a null element type; ArgType.array is
				// @NotNull, so a null here is a Java NPE inside ArrayArg.
				let elem = self.consume_type().expect("NPE: ArgType.array(null)");
				return Some(arg_type::array_arg_type(&elem));
			}

			STOP_CHAR => {
				return None;
			}

			_ => {
				// primitive type (one char)
				let type_ = arg_type::parse_char(ch);
				// JAVA: type != null always true — ArgType.parse(char) throws instead of returning null
				return Some(type_);
			}
		}
		let mut sb = JStrBuilder::new();
		sb.append_str("Can't parse type: ")
			.append(&self.debug_string())
			.append_str(", unexpected: ")
			.append_char(ch);
		throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()));
	}

	/// Java `public List<ArgType> consumeTypeList()`.
	pub fn consume_type_list(&mut self) -> JList<ArgType> {
		let mut list: Option<JList<ArgType>> = None;
		loop {
			let type_ = self.consume_type();
			let type_ = match type_ {
				None => break,
				Some(t) => t,
			};
			if list.is_none() {
				list = Some(JList::new());
			}
			list.as_mut().unwrap().add(type_);
		}
		match list {
			None => JList::empty_list(),
			Some(list) => list,
		}
	}

	fn consume_object_type(&mut self, inner_type: bool) -> Option<ArgType> {
		self.mark();
		let mut ch: u16;
		loop {
			if inner_type && self.look_ahead(b'.' as u16) {
				// stop before next nested inner class
				return Some(arg_type::object(&self.inclusive_slice()));
			}
			ch = self.next();
			if ch == STOP_CHAR {
				return None;
			}
			if !(ch != b'<' as u16 && ch != b';' as u16) {
				break;
			}
		}

		if ch == b';' as u16 {
			let obj: JStr = if inner_type {
				self.slice().replace(&JStr::from("/"), &JStr::from("."))
			} else {
				self.inclusive_slice()
			};
			return Some(arg_type::object(&obj));
		}
		// generic type start ('<')
		let mut obj = self.slice();
		if !inner_type {
			obj = obj.concat(&JStr::from(";"));
		} else {
			obj = obj.replace(&JStr::from("/"), &JStr::from("."));
		}
		let type_vars = self.consume_generic_args();
		self.consume(b'>' as u16);

		let mut generic_type = arg_type::generic_string_list(&obj, type_vars);
		if !self.look_ahead(b'.' as u16) {
			self.consume(b';' as u16);
			return Some(generic_type);
		}
		self.consume(b'.' as u16);
		self.next();
		// type parsing not completed, proceed to inner class
		let inner = self.consume_object_type(true);
		let mut inner = match inner {
			None => {
				let mut sb = JStrBuilder::new();
				sb.append_str("No inner type found: ").append(&self.debug_string());
				throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()));
			}
			Some(i) => i,
		};
		// for every nested inner type create nested type object
		while self.look_ahead(b'.' as u16) {
			generic_type = arg_type::outer_generic(&generic_type, &inner);
			self.consume(b'.' as u16);
			self.next();
			let next_inner = self.consume_object_type(true);
			inner = match next_inner {
				None => {
					let mut sb = JStrBuilder::new();
					sb.append_str("Unexpected inner type found: ").append(&self.debug_string());
					throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()));
				}
				Some(i) => i,
			};
		}
		Some(arg_type::outer_generic(&generic_type, &inner))
	}

	fn consume_generic_args(&mut self) -> JList<ArgType> {
		let mut list: JList<ArgType> = JList::new();
		let mut type_: Option<ArgType>;
		loop {
			if self.look_ahead(b'*' as u16) {
				self.next();
				type_ = Some(arg_type::wildcard());
			} else if self.look_ahead(b'+' as u16) {
				self.next();
				// JAVA: ArgType.wildcard(null, ..) would NPE in WildcardType's constructor
				let obj = self.consume_type().expect("NPE: ArgType.wildcard(null, EXTENDS)");
				type_ = Some(arg_type::wildcard_arg_type_wildcard_bound(&obj, WildcardBound::EXTENDS));
			} else if self.look_ahead(b'-' as u16) {
				self.next();
				// JAVA: ArgType.wildcard(null, ..) would NPE in WildcardType's constructor
				let obj = self.consume_type().expect("NPE: ArgType.wildcard(null, SUPER)");
				type_ = Some(arg_type::wildcard_arg_type_wildcard_bound(&obj, WildcardBound::SUPER));
			} else {
				type_ = self.consume_type();
			}
			if let Some(t) = &type_ {
				list.add(t.clone());
			}
			if !(type_.is_some() && !self.look_ahead(b'>' as u16)) {
				break;
			}
		}
		list
	}

	/// Map of generic types names to extends classes.
	///
	/// Example: "&lt;T:Ljava/lang/Exception;:Ljava/lang/Object;&gt;"
	pub fn consume_generic_type_parameters(&mut self) -> JList<ArgType> {
		if !self.look_ahead(b'<' as u16) {
			return JList::empty_list();
		}
		let mut list: JList<ArgType> = JList::new();
		self.consume(b'<' as u16);
		loop {
			if self.look_ahead(b'>' as u16) || self.next() == STOP_CHAR {
				break;
			}
			let id = self.consume_until(b':' as u16);
			let id = match id {
				None => throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, "Failed to parse generic types map")),
				Some(id) => id,
			};
			self.consume(b':' as u16);
			self.try_consume(b':' as u16);
			let types = self.consume_extends_types_list();
			list.add(arg_type::generic_type_string_list(&id, types));
		}
		self.consume(b'>' as u16);
		list
	}

	/// List of types separated by ':' last type is 'java.lang.Object'.
	///
	/// Example: "Ljava/lang/Exception;:Ljava/lang/Object;"
	fn consume_extends_types_list(&mut self) -> JList<ArgType> {
		let mut types: JList<ArgType> = JList::empty_list();
		let mut next: bool;
		loop {
			let arg_type = self.consume_type();
			let arg_type = match arg_type {
				None => throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, "Unexpected end of signature")),
				Some(t) => t,
			};
			if arg_type != *arg_type::OBJECT {
				if types.is_empty() {
					types = JList::new();
				}
				types.add(arg_type);
			}
			next = self.look_ahead(b':' as u16);
			if next {
				self.consume(b':' as u16);
			}
			if !next {
				break;
			}
		}
		types
	}

	/// Java `public List<ArgType> consumeMethodArgs(int argsCount)`.
	pub fn consume_method_args(&mut self, args_count: i32) -> JList<ArgType> {
		self.consume(b'(' as u16);
		if self.look_ahead(b')' as u16) {
			self.consume(b')' as u16);
			return JList::empty_list();
		}
		if args_count < 0 {
			// JAVA: new ArrayList<>(negative) throws IllegalArgumentException
			let mut sb = JStrBuilder::new();
			sb.append_str("Illegal Capacity: ").append_str(&args_count.to_string());
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, sb.build()));
		}
		let mut args: JList<ArgType> = JList::with_capacity(args_count as usize);
		let limit = args_count.wrapping_add(10); // just prevent endless loop, args count can be different for synthetic methods
		loop {
			let type_ = self.consume_type();
			let type_ = match type_ {
				None => throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, "Unexpected end of signature")),
				Some(t) => t,
			};
			args.add(type_);
			if args.len() as i32 > limit {
				let mut sb = JStrBuilder::new();
				sb.append_str("Arguments count limit reached: ").append_str(&args.len().to_string());
				throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()));
			}
			if self.look_ahead(b')' as u16) {
				break;
			}
		}
		self.consume(b')' as u16);
		args
	}

	#[allow(dead_code)]
	fn merge_signature(list: &[JStr]) -> JStr {
		if list.len() == 1 {
			return list[0].clone();
		}
		let mut sb = JStrBuilder::new();
		for s in list {
			sb.append(s);
		}
		sb.build()
	}

	/// Java `public String getSignature()`.
	pub fn get_signature(&self) -> &JStr {
		&self.sign
	}

	fn debug_string(&self) -> JStr {
		if self.pos >= self.sign.len_utf16() as i32 {
			return self.sign.clone();
		}
		let mut sb = JStrBuilder::new();
		sb.append(&self.sign)
			.append_str(" at position ")
			.append_str(&self.pos.to_string())
			.append_str(" ('")
			.append_char(self.sign.char_at(self.pos))
			.append_str("')");
		sb.build()
	}

	/// Java `toString()`.
	pub fn to_jstring(&self) -> JStr {
		if self.pos == -1 {
			return self.sign.clone();
		}
		let mut sb = JStrBuilder::new();
		sb.append(&self.sign.substring(0, self.mark))
			.append_char(b'{' as u16)
			.append(&self.sign.substring(self.mark, self.pos))
			.append_char(b'}' as u16)
			.append(&self.sign.substring_from(self.pos));
		sb.build()
	}
}

crate::java_to_string_no_cx!(SignatureParser);
