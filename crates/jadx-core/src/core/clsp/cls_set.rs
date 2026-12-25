// Ported from jadx-core/src/main/java/jadx/core/clsp/ClsSet.java

//! Classes list for import into classpath graph.

use std::path::Path;

use crate::core::clsp::clsp_class::ClspClass;
use crate::core::clsp::clsp_class_source::{self, ClspClassSource};
use crate::core::clsp::clsp_method::ClspMethod;
use crate::core::dex::info::class_info::{self, ClassInfo};
use crate::core::dex::info::method_info::{self, MethodInfo};
use crate::core::dex::instructions::args::arg_type::{self, ArgType, WildcardBound};
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::exceptions::decode_exception;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::files::file_utils;
use crate::ir::{ClassId, ClassInfoId, ClspClassId, ClspMethodId, MethodId};
use crate::java::exceptions::{EOF_EXCEPTION, ILLEGAL_ARGUMENT_EXCEPTION, NEGATIVE_ARRAY_SIZE_EXCEPTION};
use crate::java::nio::file::JPath;
use crate::java::io::{self, BufferedOutputStream, Charset, DataOutputStream, OutputStream};
use crate::java::lang::{aget, System};
use crate::java::util::{HashMap, JavaEnum};
use crate::java::{JList, JResult, JStr, JavaThrowable};
use crate::jthrow;

const CLST_EXTENSION: &str = ".jcst";
/// JAVA: `"core" + CLST_EXTENSION`
#[allow(dead_code)]
const CLST_FILENAME: &str = "core.jcst";

/// JAVA: `"/clst/" + CLST_FILENAME`
const CLST_PATH: &str = "/clst/core.jcst";

const JADX_CLS_SET_HEADER: &str = "jadx-cst";
const VERSION: i32 = 5;

/// JAVA: `private static final String STRING_CHARSET = "US-ASCII";` (used as a charset name)
const STRING_CHARSET: Charset = Charset::US_ASCII;

/// JAVA: `private static final ArgType[] EMPTY_ARGTYPE_ARRAY = new ArgType[0];`
fn empty_argtype_array() -> Box<[ArgType]> {
	Box::new([])
}

/// JAVA: `private static final ArgType[] OBJECT_ARGTYPE_ARRAY = new ArgType[] { ArgType.OBJECT };`
/// A fresh box holding the shared `ArgType.OBJECT` handle (OWNERSHIP.tsv `ClspClass.parents` is an
/// owned `Option<Box<[ArgType]>>`); see `is_object_argtype_array` for the identity check.
fn object_argtype_array() -> Box<[ArgType]> {
	Box::new([arg_type::OBJECT.clone()])
}

/// JAVA: `arr == OBJECT_ARGTYPE_ARRAY` (array identity). `ClspClass.parents` is an owned box
/// (OWNERSHIP.tsv), so the identity is replaced by a content check: one element that is the
/// `ArgType.OBJECT` instance. `makeParentsArray` returns the singleton in exactly that case. The one
/// difference: a `.jcst` parents array written with count 1 and element `java.lang.Object`
/// (`ArgType.object` returns the OBJECT singleton) is a distinct array in Java, so re-saving it
/// writes `1, OBJECT` where this writes -2. `save` itself never writes that form, and jadx never
/// saves a ClsSet built by `load` (load: ClspGraph; save: ConvertToClsSet after `loadFrom`), so no
/// current call path observes it (reported as a divergence note).
fn is_object_argtype_array(arr: &[ArgType]) -> bool {
	arr.len() == 1 && arr[0].same(&arg_type::OBJECT)
}

/// Java `ClsSet` (TYPES.tsv: value class). The `root` field is a `&RootNode` parameter
/// (OWNERSHIP.tsv `/*&RootNode param*/`).
pub struct ClsSet {
	android_api_level: i32,

	/// Not Java: the `.jcst` file, kept because the methods of a class are read from it on first
	/// use (`load_methods`).
	file: &'static [u8],

	/// JAVA: `ClspClass[] classes` — null until loaded; elements are null until filled (a throw
	/// mid-fill leaves the partly filled array, as in Java).
	classes: Option<Box<[Option<ClspClassId>]>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(non_camel_case_types, clippy::upper_case_acronyms)]
enum TypeEnum {
	WILDCARD,
	GENERIC,
	GENERIC_TYPE_VARIABLE,
	OUTER_GENERIC,
	OBJECT,
	ARRAY,
	PRIMITIVE,
}

impl JavaEnum for TypeEnum {
	const VALUES: &'static [Self] = &[
		TypeEnum::WILDCARD,
		TypeEnum::GENERIC,
		TypeEnum::GENERIC_TYPE_VARIABLE,
		TypeEnum::OUTER_GENERIC,
		TypeEnum::OBJECT,
		TypeEnum::ARRAY,
		TypeEnum::PRIMITIVE,
	];

	fn ordinal(self) -> usize {
		self as usize
	}
}

impl TypeEnum {
	#[allow(dead_code)]
	fn name(self) -> &'static str {
		match self {
			TypeEnum::WILDCARD => "WILDCARD",
			TypeEnum::GENERIC => "GENERIC",
			TypeEnum::GENERIC_TYPE_VARIABLE => "GENERIC_TYPE_VARIABLE",
			TypeEnum::OUTER_GENERIC => "OUTER_GENERIC",
			TypeEnum::OBJECT => "OBJECT",
			TypeEnum::ARRAY => "ARRAY",
			TypeEnum::PRIMITIVE => "PRIMITIVE",
		}
	}
}

impl ClsSet {
	pub fn new(_root: &RootNode) -> ClsSet {
		// JAVA: this.root = root; — root is passed to each method instead
		ClsSet { android_api_level: 0, file: &[], classes: None }
	}

	fn classes(&self) -> &[Option<ClspClassId>] {
		self.classes.as_deref().expect("NPE: ClsSet.classes")
	}

	/// JAVA: `classes[idx]` dereferenced (a null element → NPE).
	fn class_at(&self, idx: usize) -> ClspClassId {
		self.classes()[idx].expect("NPE: ClsSet.classes element")
	}

	pub fn load_from_clst_file(&mut self, root: &mut RootNode) -> JResult<()> {
		let start_time: i64 = System::current_time_millis();
		{
			// JAVA: try (InputStream input = ClsSet.class.getResourceAsStream(CLST_PATH)) {
			let input: Option<&'static [u8]> = crate::resources::get_resource_bytes("jadx.core.clsp.ClsSet", CLST_PATH);
			match input {
				None => {
					jthrow!(JADX_RUNTIME_EXCEPTION, "Can't load classpath file: {}", CLST_PATH);
				}
				Some(input) => {
					self.load(root, input)?;
				}
			}
		}
		if tracing::enabled!(tracing::Level::DEBUG) {
			let time: i64 = System::current_time_millis().wrapping_sub(start_time);
			let methods_count: i32 = self
				.classes()
				.iter()
				.map(|&clsp_class| {
					let clsp_class = clsp_class.expect("NPE: ClsSet.classes element");
					ClspClass::get_methods_count(root, clsp_class)
				})
				.fold(0i32, |a, b| a.wrapping_add(b));
			tracing::debug!(
				"Clst file loaded in {}ms, android api: {}, classes: {}, methods: {}",
				time,
				self.android_api_level,
				self.classes().len(),
				methods_count
			);
		}
		Ok(())
	}

	pub fn load_from(&mut self, root: &mut RootNode) {
		let list: Vec<ClassId> = root.get_classes_boolean(true).to_vec();
		let mut names: HashMap<JStr, ClspClassId> = HashMap::with_capacity(list.len());
		let mut k: i32 = 0;
		for &cls in &list {
			let cls_type: ArgType = ClassInfo::get_type(root, ClassNode::get_class_info(root, cls)).clone();
			let cls_raw_name: JStr = cls_type.get_object();
			// JAVA: cls.load(); — ClassNode::load takes `cx` (it touches the unit's bodies), so the
			// unit holding `cls` is checked out through RootNode::with_class_unit.
			root.with_class_unit(cls, |cx| ClassNode::load(cx, cls));

			let source: ClspClassSource = get_clsp_class_source(root, cls);
			let acc_flags: i32 = ClassNode::get_access_flags(root, cls).raw_value();
			let n_class: ClspClassId = root.arenas.clsp_classes.alloc(ClspClass::new(cls_type, k, acc_flags, source));
			if names.insert(cls_raw_name.clone(), n_class).is_some() {
				jthrow!(JADX_RUNTIME_EXCEPTION, "Duplicate class: {}", cls_raw_name);
			}
			k = k.wrapping_add(1);
			let type_parameters: Vec<ArgType> = ClassNode::get_generic_type_parameters(root, cls).to_vec();
			ClspClass::set_type_parameters(root, n_class, type_parameters);
			let methods: Vec<ClspMethodId> = self.get_methods_details(root, cls);
			ClspClass::set_methods(root, n_class, &methods);
		}
		self.classes = Some(vec![None; k as usize].into_boxed_slice());
		k = 0;
		for &cls in &list {
			let n_class: Option<ClspClassId> = get_cls_class_node_map(root, cls, &names);
			let n_class: ClspClassId = match n_class {
				None => {
					jthrow!(JADX_RUNTIME_EXCEPTION, "Missing class: {}", ClassNode::to_jstring(root, cls));
				}
				Some(n_class) => n_class,
			};
			let parents: Box<[ArgType]> = make_parents_array(root, cls);
			ClspClass::set_parents(root, n_class, Some(parents));
			self.classes.as_mut().expect("NPE: ClsSet.classes")[k as usize] = Some(n_class);
			k = k.wrapping_add(1);
		}
	}

	fn get_methods_details(&self, root: &mut RootNode, cls: ClassId) -> Vec<ClspMethodId> {
		let methods_list: Vec<MethodId> = ClassNode::get_methods(root, cls).to_vec();
		let mut methods: Vec<ClspMethodId> = Vec::with_capacity(methods_list.len());
		for &mth in &methods_list {
			self.process_method_details(root, mth, &mut methods);
		}
		methods
	}

	fn process_method_details(&self, root: &mut RootNode, mth: MethodId, methods: &mut Vec<ClspMethodId>) {
		let access_flags = MethodNode::get_access_flags(root, mth);
		if access_flags.is_private() || access_flags.is_synthetic() || access_flags.is_bridge() {
			return;
		}
		let clsp_method = ClspMethod::new(
			MethodNode::get_method_info(root, mth),
			MethodNode::get_arg_types(root, mth).to_vec(),
			MethodNode::get_return_type(root, mth),
			MethodNode::get_type_parameters(root, mth).to_vec(),
			MethodNode::get_throws(root, mth).into_items(),
			access_flags.raw_value(),
		);
		let clsp_method: ClspMethodId = root.arenas.clsp_methods.alloc(clsp_method);
		methods.push(clsp_method);
	}

	pub fn save_path(&self, root: &RootNode, path: &Path) -> JResult<()> {
		file_utils::make_dirs_for_file_path(path);
		// JAVA: path.getFileName().toString() — getFileName() is null for a root path (NPE)
		let output_name: JStr = path.get_file_name().expect("NPE: Path.getFileName() returned null").to_jstring();
		if output_name.ends_with(&JStr::from(CLST_EXTENSION)) {
			// try (BufferedOutputStream outputStream = new BufferedOutputStream(Files.newOutputStream(path))) {
			let mut output_stream = BufferedOutputStream::new(crate::java::nio::files::new_output_stream(path)?);
			let r = self.save_output_stream(root, &mut output_stream);
			// try-with-resources close (flushes the buffer); a body failure wins.
			let c = OutputStream::close(&mut output_stream);
			r?;
			c?;
		} else {
			jthrow!(JADX_RUNTIME_EXCEPTION, "Unknown file format: {}", output_name);
		}
		Ok(())
	}

	fn save_output_stream(&self, root: &RootNode, output: &mut dyn OutputStream) -> JResult<()> {
		let mut out: DataOutputStream<&mut dyn OutputStream> = DataOutputStream::new(output);
		{
			out.write_bytes(&JStr::from(JADX_CLS_SET_HEADER))?;
			out.write_byte(VERSION)?;
			out.write_int(self.android_api_level)?;

			let classes: &[Option<ClspClassId>] = self.classes();
			let mut names: HashMap<JStr, ClspClassId> = HashMap::with_capacity(classes.len());
			out.write_int(classes.len() as i32)?;
			for &cls in classes {
				let cls: ClspClassId = cls.expect("NPE: ClsSet.classes element");
				out.write_int(ClspClass::get_acc_flags(root, cls))?;
				write_unsigned_byte(&mut out, ClspClass::get_source(root, cls).ordinal() as i32)?;
				let cls_name: JStr = ClspClass::get_name(root, cls);
				write_string(&mut out, &cls_name)?;
				names.insert(cls_name, cls);
			}
			for &cls in classes {
				let cls: ClspClassId = cls.expect("NPE: ClsSet.classes element");
				write_arg_types_array(root, &mut out, ClspClass::get_parents(root, cls), &names)?;
				write_arg_types_list(root, &mut out, ClspClass::get_type_parameters(root, cls), &names)?;
				let methods: JList<ClspMethodId> = ClspClass::get_sorted_methods_list(root, cls);
				out.write_short(methods.len() as i32)?;
				for &method in methods.iter() {
					write_method(root, &mut out, method, &names)?;
				}
			}
			let methods_count: i32 = classes
				.iter()
				.map(|&c| ClspClass::get_methods_map(root, c.expect("NPE: ClsSet.classes element")).len() as i32)
				.fold(0i32, |a, b| a.wrapping_add(b));
			tracing::info!("Classes: {}, methods: {}, file size: {} bytes", classes.len(), methods_count, out.size());
			Ok(())
		}
	}

	fn load(&mut self, root: &mut RootNode, input: &'static [u8]) -> JResult<()> {
		self.file = input;
		// JAVA: try (DataInputStream in = new DataInputStream(new BufferedInputStream(input))) {
		let mut in_ = ClstReader { file: input, pos: 0 };
		let header_len = JADX_CLS_SET_HEADER.len().min(input.len());
		let header = in_.read_bytes(header_len)?;
		if header != JADX_CLS_SET_HEADER.as_bytes() {
			return Err(decode_exception::new_string(JStr::from("Wrong jadx class set header")));
		}
		let version: i32 = in_.read_byte()? as i32;
		if version != VERSION {
			return Err(decode_exception::new_string(JStr::from(format!(
				"Wrong jadx class set version, got: {}, expect: {}",
				version, VERSION
			))));
		}
		self.android_api_level = in_.read_int()?;
		let cls_count: i32 = in_.read_int()?;
		// JAVA: classes = new ClspClass[clsCount];
		if cls_count < 0 {
			jthrow!(NEGATIVE_ARRAY_SIZE_EXCEPTION, "{}", cls_count);
		}
		self.classes = Some(vec![None; cls_count as usize].into_boxed_slice());
		for i in 0..cls_count {
			let acc_flags: i32 = in_.read_int()?;
			let cls_source: ClspClassSource = read_cls_source(&mut in_)?;
			let name: JStr = in_.read_string()?;
			let clsp_class = ClspClass::new(arg_type::object(&name), i, acc_flags, cls_source);
			let n_class: ClspClassId = root.arenas.clsp_classes.alloc(clsp_class);
			self.classes.as_mut().expect("NPE: ClsSet.classes")[i as usize] = Some(n_class);
		}
		for i in 0..cls_count {
			let n_class: ClspClassId = self.class_at(i as usize);
			let parents: Option<Box<[ArgType]>> = self.read_arg_types_array(root, &mut in_)?;
			ClspClass::set_parents(root, n_class, parents);
			let type_parameters: Vec<ArgType> = self.read_arg_types_list(root, &mut in_)?;
			ClspClass::set_type_parameters(root, n_class, type_parameters);
			// Not Java: the methods stay in the file until `load_methods`.
			let methods_pos = in_.pos;
			let count = skip_cls_methods(&mut in_)?;
			if count != 0 {
				ClspClass::set_methods_in_file(root, n_class, methods_pos as u32, count);
			}
		}
		Ok(())
	}

	/// Not Java: the second half of `load` for one class, `readClsMethods` and `setMethods`, with
	/// `methods_pos` from `ClspClass::set_methods_in_file`. Java reads the methods of every class
	/// at once; most of them are never looked at.
	pub fn load_methods(&self, root: &mut RootNode, n_class: ClspClassId, methods_pos: u32) -> JResult<()> {
		let mut in_ = ClstReader { file: self.file, pos: methods_pos as usize };
		let cls_type: ArgType = ClspClass::get_cls_type(root, n_class);
		let cls_info = class_info::from_type(root, &cls_type);
		let methods: Vec<ClspMethodId> = self.read_cls_methods(root, &mut in_, cls_info)?;
		ClspClass::set_methods(root, n_class, &methods);
		Ok(())
	}

	fn read_cls_methods(
		&self,
		root: &mut RootNode,
		in_: &mut ClstReader,
		cls_info: ClassInfoId,
	) -> JResult<Vec<ClspMethodId>> {
		let m_count: i32 = in_.read_short()? as i32;
		if m_count < 0 {
			// JAVA: new ArrayList<>(mCount) with a negative capacity
			jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Illegal Capacity: {}", m_count);
		}
		let mut methods: Vec<ClspMethodId> = Vec::with_capacity(m_count as usize);
		for _j in 0..m_count {
			let method = self.read_method(root, in_, cls_info)?;
			methods.push(method);
		}
		Ok(methods)
	}

	fn read_method(
		&self,
		root: &mut RootNode,
		in_: &mut ClstReader,
		cls_info: ClassInfoId,
	) -> JResult<ClspMethodId> {
		let name: JStr = in_.read_string()?;
		let arg_types: Vec<ArgType> = self.read_arg_types_list(root, in_)?;
		let ret_type: Option<ArgType> = self.read_arg_type(root, in_)?;
		let mut generic_arg_types: Vec<ArgType> = self.read_arg_types_list(root, in_)?;
		if generic_arg_types.is_empty() || generic_arg_types == arg_types {
			generic_arg_types = arg_types.clone();
		}
		let mut generic_ret_type: Option<ArgType> = self.read_arg_type(root, in_)?;
		// JAVA: Objects.equals(genericRetType, retType)
		if generic_ret_type == ret_type {
			generic_ret_type = ret_type.clone();
		}
		let type_parameters: Vec<ArgType> = self.read_arg_types_list(root, in_)?;
		let acc_flags: i32 = in_.read_int()?;
		let throw_list: Vec<ArgType> = self.read_arg_types_list(root, in_)?;
		// JAVA: method types are never written as null (writeMethod passes non-null types)
		let ret_type: ArgType = ret_type.expect("NPE: ClsSet.readMethod retType");
		let method_info = method_info::from_details(root, cls_info, name, JList::from(arg_types), ret_type);
		let clsp_method = ClspMethod::new(
			method_info,
			generic_arg_types,
			generic_ret_type.expect("NPE: ClsSet.readMethod genericRetType"),
			type_parameters,
			throw_list,
			acc_flags,
		);
		Ok(root.arenas.clsp_methods.alloc(clsp_method))
	}

	fn read_arg_types_list(&self, root: &RootNode, in_: &mut ClstReader) -> JResult<Vec<ArgType>> {
		let count: i32 = in_.read_byte()? as i32;
		if count == 0 {
			return Ok(Vec::new());
		}
		if count < 0 {
			// JAVA: new ArrayList<>(count) with a negative capacity
			jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Illegal Capacity: {}", count);
		}
		let mut list: Vec<ArgType> = Vec::with_capacity(count as usize);
		for _i in 0..count {
			// JAVA: a null element would be stored; the writer never emits -1 for list elements
			list.push(self.read_arg_type(root, in_)?.expect("NPE: ClsSet.readArgTypesList null element"));
		}
		Ok(list)
	}

	fn read_arg_types_array(&self, root: &RootNode, in_: &mut ClstReader) -> JResult<Option<Box<[ArgType]>>> {
		let count: i32 = in_.read_byte()? as i32;
		match count {
			-1 => Ok(None),
			-2 => Ok(Some(object_argtype_array())),
			0 => Ok(Some(empty_argtype_array())),
			_ => {
				if count < 0 {
					// JAVA: new ArgType[count]
					jthrow!(NEGATIVE_ARRAY_SIZE_EXCEPTION, "{}", count);
				}
				let mut arr: Vec<ArgType> = Vec::with_capacity(count as usize);
				for _i in 0..count {
					// JAVA: a null element would be stored; the writer never emits -1 for parents
					arr.push(self.read_arg_type(root, in_)?.expect("NPE: ClsSet.readArgTypesArray null element"));
				}
				Ok(Some(arr.into_boxed_slice()))
			}
		}
	}

	fn read_arg_type(&self, root: &RootNode, in_: &mut ClstReader) -> JResult<Option<ArgType>> {
		let ordinal: i32 = in_.read_byte()? as i32;
		if ordinal == -1 {
			return Ok(None);
		}
		// JAVA: `TypeEnum.values()[ordinal]` (ClsSet.java:413), an array: out of range (either
		// direction) throws ArrayIndexOutOfBoundsException.
		match *aget(TypeEnum::VALUES, ordinal) {
			TypeEnum::WILDCARD => {
				let bound: WildcardBound = WildcardBound::get_by_num(in_.read_byte()? as i32);
				if bound == WildcardBound::UNBOUND {
					return Ok(Some(arg_type::WILDCARD.clone()));
				}
				let obj_type: Option<ArgType> = self.read_arg_type(root, in_)?;
				Ok(Some(arg_type::wildcard_arg_type_wildcard_bound(
					&obj_type.expect("NPE: ClsSet.readArgType wildcard type"),
					bound,
				)))
			}

			TypeEnum::OUTER_GENERIC => {
				let outer_type: Option<ArgType> = self.read_arg_type(root, in_)?;
				let inner_type: Option<ArgType> = self.read_arg_type(root, in_)?;
				Ok(Some(arg_type::outer_generic(
					&outer_type.expect("NPE: ClsSet.readArgType outer type"),
					&inner_type.expect("NPE: ClsSet.readArgType inner type"),
				)))
			}

			TypeEnum::GENERIC => {
				let idx: i32 = in_.read_int()?;
				let cls_type: ArgType = ClspClass::get_cls_type(root, self.class_at(idx as usize));
				let generics: Vec<ArgType> = self.read_arg_types_list(root, in_)?;
				Ok(Some(arg_type::generic_arg_type_list(&cls_type, JList::from(generics))))
			}

			TypeEnum::GENERIC_TYPE_VARIABLE => {
				let type_var: JStr = in_.read_string()?;
				let extend_types: Vec<ArgType> = self.read_arg_types_list(root, in_)?;
				Ok(Some(arg_type::generic_type_string_list(&type_var, JList::from(extend_types))))
			}

			TypeEnum::OBJECT => {
				let idx: i32 = in_.read_int()?;
				Ok(Some(ClspClass::get_cls_type(root, self.class_at(idx as usize))))
			}

			TypeEnum::ARRAY => {
				let elem: Option<ArgType> = self.read_arg_type(root, in_)?;
				// JAVA: Objects.requireNonNull(readArgType(in))
				Ok(Some(arg_type::array_arg_type(&elem.expect("NPE: Objects.requireNonNull"))))
			}

			TypeEnum::PRIMITIVE => {
				// JAVA: (char) in.readByte() — sign-extends
				let short_name: u16 = in_.read_byte()? as u16;
				Ok(Some(arg_type::parse_char(short_name)))
			} // JAVA: default: throw new JadxRuntimeException("Unsupported Arg Type: " + ordinal);
			  // unreachable — every TypeEnum constant has a case
		}
	}

	pub fn get_classes_count(&self) -> i32 {
		self.classes().len() as i32
	}

	pub fn add_to_map(&self, root: &RootNode, name_map: &mut HashMap<JStr, ClspClassId>) {
		for &cls in self.classes() {
			let cls: ClspClassId = cls.expect("NPE: ClsSet.classes element");
			name_map.insert(ClspClass::get_name(root, cls), cls);
		}
	}

	pub fn get_android_api_level(&self) -> i32 {
		self.android_api_level
	}

	pub fn set_android_api_level(&mut self, android_api_level: i32) {
		self.android_api_level = android_api_level;
	}
}

fn get_clsp_class_source(root: &RootNode, cls: ClassId) -> ClspClassSource {
	let input_file_name: JStr = ClassNode::get_cls_data(root, cls)
		.expect("NPE: ClassNode.getClsData()")
		.get_ref()
		.get_input_file_name();
	let idx: i32 = input_file_name.index_of_char(b':' as u16);
	let source_file: JStr = input_file_name.substring(0, idx);
	let source: ClspClassSource = clsp_class_source::get_clsp_class_source(&source_file);
	if source == ClspClassSource::APP {
		jthrow!(JADX_RUNTIME_EXCEPTION, "Unexpected input file: {}", input_file_name);
	}
	source
}

pub fn make_parents_array(root: &RootNode, cls: ClassId) -> Box<[ArgType]> {
	let super_class: Option<ArgType> = ClassNode::get_super_class(root, cls);
	let super_class: ArgType = match super_class {
		None => {
			// cls is java.lang.Object
			return empty_argtype_array();
		}
		Some(super_class) => super_class,
	};
	let interfaces: Vec<ArgType> = ClassNode::get_interfaces(root, cls).to_vec();
	let interfaces_count: usize = interfaces.len();
	if interfaces_count == 0 && super_class.same(&arg_type::OBJECT) {
		return object_argtype_array();
	}
	let mut parents: Vec<ArgType> = Vec::with_capacity(1 + interfaces_count);
	parents.push(super_class);
	for iface in interfaces {
		parents.push(iface);
	}
	parents.into_boxed_slice()
}

fn get_cls_class_node_map(root: &RootNode, cls: ClassId, names: &HashMap<JStr, ClspClassId>) -> Option<ClspClassId> {
	get_cls_string_map(&ClassNode::get_raw_name(root, cls), names)
}

fn get_cls_arg_type_map(cls_type: &ArgType, names: &HashMap<JStr, ClspClassId>) -> Option<ClspClassId> {
	get_cls_string_map(&cls_type.get_object(), names)
}

fn get_cls_string_map(full_name: &JStr, names: &HashMap<JStr, ClspClassId>) -> Option<ClspClassId> {
	let cls: Option<ClspClassId> = names.get(full_name).copied();
	if cls.is_none() {
		tracing::debug!("Class not found: {}", full_name);
	}
	cls
}

fn write_method<O: OutputStream>(
	root: &RootNode,
	out: &mut DataOutputStream<O>,
	method: ClspMethodId,
	names: &HashMap<JStr, ClspClassId>,
) -> JResult<()> {
	let method_info = ClspMethod::get_method_info(root, method);
	write_string(out, &MethodInfo::get_name(root, method_info))?;
	write_arg_types_list(root, out, MethodInfo::get_arguments_types(root, method_info), names)?;
	write_arg_type(root, out, Some(&MethodInfo::get_return_type(root, method_info)), names)?;

	let generic_args: &[ArgType] =
		if ClspMethod::contains_generic_args(root, method) { ClspMethod::get_arg_types(root, method) } else { &[] };
	write_arg_types_list(root, out, generic_args, names)?;
	write_arg_type(root, out, Some(&ClspMethod::get_return_type(root, method)), names)?;
	write_arg_types_list(root, out, ClspMethod::get_type_parameters(root, method), names)?;
	out.write_int(ClspMethod::get_raw_access_flags(root, method))?;
	write_arg_types_list(root, out, ClspMethod::get_throws(root, method), names)?;
	Ok(())
}

fn write_arg_types_list<O: OutputStream>(
	root: &RootNode,
	out: &mut DataOutputStream<O>,
	list: &[ArgType],
	names: &HashMap<JStr, ClspClassId>,
) -> JResult<()> {
	let size: i32 = list.len() as i32;
	write_unsigned_byte(out, size)?;
	if size != 0 {
		for type_ in list {
			write_arg_type(root, out, Some(type_), names)?;
		}
	}
	Ok(())
}

fn write_arg_types_array<O: OutputStream>(
	root: &RootNode,
	out: &mut DataOutputStream<O>,
	arr: Option<&[ArgType]>,
	names: &HashMap<JStr, ClspClassId>,
) -> JResult<()> {
	let arr: &[ArgType] = match arr {
		None => {
			out.write_byte(-1)?;
			return Ok(());
		}
		Some(arr) => arr,
	};
	if is_object_argtype_array(arr) {
		out.write_byte(-2)?;
		return Ok(());
	}
	let size: i32 = arr.len() as i32;
	out.write_byte(size)?;
	if size != 0 {
		for type_ in arr {
			write_arg_type(root, out, Some(type_), names)?;
		}
	}
	Ok(())
}

fn write_arg_type<O: OutputStream>(
	root: &RootNode,
	out: &mut DataOutputStream<O>,
	arg_type: Option<&ArgType>,
	names: &HashMap<JStr, ClspClassId>,
) -> JResult<()> {
	let arg_type: &ArgType = match arg_type {
		None => {
			out.write_byte(-1)?;
			return Ok(());
		}
		Some(arg_type) => arg_type,
	};
	if arg_type.is_primitive() {
		out.write_byte(TypeEnum::PRIMITIVE.ordinal() as i32)?;
		let short_name: JStr = arg_type.get_primitive_type().expect("NPE: getPrimitiveType()").get_short_name();
		out.write_byte(short_name.char_at(0) as i32)?;
	} else if let Some(outer_type) = arg_type.get_outer_type() {
		out.write_byte(TypeEnum::OUTER_GENERIC.ordinal() as i32)?;
		write_arg_type(root, out, Some(&outer_type), names)?;
		write_arg_type(root, out, arg_type.get_inner_type().as_ref(), names)?;
	} else if let Some(wildcard_type) = arg_type.get_wildcard_type() {
		out.write_byte(TypeEnum::WILDCARD.ordinal() as i32)?;
		let bound: WildcardBound = arg_type.get_wildcard_bound().expect("NPE: getWildcardBound()");
		out.write_byte(bound.get_num())?;
		if bound != WildcardBound::UNBOUND {
			write_arg_type(root, out, Some(&wildcard_type), names)?;
		}
	} else if arg_type.is_generic() {
		out.write_byte(TypeEnum::GENERIC.ordinal() as i32)?;
		let cls = get_cls_arg_type_map(arg_type, names).expect("NPE: ClsSet.getCls returned null");
		out.write_int(ClspClass::get_id(root, cls))?;
		let generic_types: &JList<ArgType> = arg_type.get_generic_types().expect("NPE: getGenericTypes()");
		write_arg_types_list(root, out, generic_types, names)?;
	} else if arg_type.is_generic_type() {
		out.write_byte(TypeEnum::GENERIC_TYPE_VARIABLE.ordinal() as i32)?;
		write_string(out, &arg_type.get_object())?;
		let extend_types: JList<ArgType> = arg_type.get_extend_types();
		write_arg_types_list(root, out, &extend_types, names)?;
	} else if arg_type.is_object() {
		out.write_byte(TypeEnum::OBJECT.ordinal() as i32)?;
		let cls = get_cls_arg_type_map(arg_type, names).expect("NPE: ClsSet.getCls returned null");
		out.write_int(ClspClass::get_id(root, cls))?;
	} else if arg_type.is_array() {
		out.write_byte(TypeEnum::ARRAY.ordinal() as i32)?;
		write_arg_type(root, out, arg_type.get_array_element().as_ref(), names)?;
	} else {
		jthrow!(JADX_RUNTIME_EXCEPTION, "Cannot save type: {}", arg_type.to_jstring());
	}
	Ok(())
}

fn read_cls_source(in_: &mut ClstReader) -> JResult<ClspClassSource> {
	let source: i32 = read_unsigned_byte(in_)?;
	let clsp_class_sources: &[ClspClassSource] = ClspClassSource::VALUES;
	if source < 0 || source > clsp_class_sources.len() as i32 {
		return Err(decode_exception::new_string(JStr::from(format!("Wrong jadx source identifier: {}", source))));
	}
	// JAVA: `clspClassSources[source]` (ClsSet.java:344), an array: source == length passes the
	// check above and throws ArrayIndexOutOfBoundsException.
	Ok(*aget(clsp_class_sources, source))
}

fn write_string<O: OutputStream>(out: &mut DataOutputStream<O>, name: &JStr) -> JResult<()> {
	let bytes: Vec<i8> = io::get_bytes(name, STRING_CHARSET);
	let len: i32 = bytes.len() as i32;
	if len >= 0xFF {
		jthrow!(JADX_RUNTIME_EXCEPTION, "String is too long: {}", name);
	}
	write_unsigned_byte(out, bytes.len() as i32)?;
	out.write_byte_arr(&bytes)?;
	Ok(())
}

fn write_unsigned_byte<O: OutputStream>(out: &mut DataOutputStream<O>, value: i32) -> JResult<()> {
	if value < 0 || value >= 0xFF {
		jthrow!(JADX_RUNTIME_EXCEPTION, "Unsigned byte value is too big: {}", value);
	}
	out.write_byte(value)?;
	Ok(())
}

fn read_unsigned_byte(in_: &mut ClstReader) -> JResult<i32> {
	Ok((in_.read_byte()? as i32) & 0xFF)
}

/// The part of `DataInputStream` that `ClsSet` uses, over the bytes of the file.
struct ClstReader {
	file: &'static [u8],
	pos: usize,
}

impl ClstReader {
	#[inline]
	fn read_bytes(&mut self, len: usize) -> JResult<&'static [u8]> {
		match self.file.get(self.pos..self.pos + len) {
			Some(bytes) => {
				self.pos += len;
				Ok(bytes)
			}
			None => Err(JavaThrowable::without_message(&EOF_EXCEPTION)),
		}
	}

	#[inline]
	fn read_byte(&mut self) -> JResult<i8> {
		Ok(self.read_bytes(1)?[0] as i8)
	}

	#[inline]
	fn read_short(&mut self) -> JResult<i16> {
		let b = self.read_bytes(2)?;
		Ok(i16::from_be_bytes([b[0], b[1]]))
	}

	#[inline]
	fn read_int(&mut self) -> JResult<i32> {
		let b = self.read_bytes(4)?;
		Ok(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
	}

	/// Java `readString(DataInputStream)`.
	fn read_string(&mut self) -> JResult<JStr> {
		let len: i32 = read_unsigned_byte(self)?;
		let bytes = self.read_bytes(len as usize)?;
		if bytes.is_ascii() {
			// ASCII is UTF-8 with the same characters
			return Ok(JStr::from(std::str::from_utf8(bytes).expect("ASCII")));
		}
		let bytes: Vec<i8> = bytes.iter().map(|&b| b as i8).collect();
		Ok(io::new_string(&bytes, STRING_CHARSET))
	}

	#[inline]
	fn skip(&mut self, len: usize) -> JResult<()> {
		self.read_bytes(len).map(|_| ())
	}
}

/// Not Java: moves over what `read_cls_methods` reads, and returns the number of methods.
fn skip_cls_methods(in_: &mut ClstReader) -> JResult<i32> {
	let m_count: i32 = in_.read_short()? as i32;
	for _ in 0..m_count {
		skip_string(in_)?; // name
		skip_arg_types_list(in_)?; // argument types
		skip_arg_type(in_)?; // return type
		skip_arg_types_list(in_)?; // generic argument types
		skip_arg_type(in_)?; // generic return type
		skip_arg_types_list(in_)?; // type parameters
		in_.skip(4)?; // access flags
		skip_arg_types_list(in_)?; // throws
	}
	Ok(m_count)
}

fn skip_string(in_: &mut ClstReader) -> JResult<()> {
	let len = read_unsigned_byte(in_)?;
	in_.skip(len as usize)
}

fn skip_arg_types_list(in_: &mut ClstReader) -> JResult<()> {
	let count = in_.read_byte()?;
	for _ in 0..count {
		skip_arg_type(in_)?;
	}
	Ok(())
}

/// Moves over what `read_arg_type` reads.
fn skip_arg_type(in_: &mut ClstReader) -> JResult<()> {
	let ordinal: i32 = in_.read_byte()? as i32;
	if ordinal == -1 {
		return Ok(());
	}
	match *aget(TypeEnum::VALUES, ordinal) {
		TypeEnum::WILDCARD => {
			if WildcardBound::get_by_num(in_.read_byte()? as i32) != WildcardBound::UNBOUND {
				skip_arg_type(in_)?;
			}
		}
		TypeEnum::GENERIC => {
			in_.skip(4)?;
			skip_arg_types_list(in_)?;
		}
		TypeEnum::GENERIC_TYPE_VARIABLE => {
			skip_string(in_)?;
			skip_arg_types_list(in_)?;
		}
		TypeEnum::OUTER_GENERIC => {
			skip_arg_type(in_)?;
			skip_arg_type(in_)?;
		}
		TypeEnum::OBJECT => in_.skip(4)?,
		TypeEnum::ARRAY => skip_arg_type(in_)?,
		TypeEnum::PRIMITIVE => in_.skip(1)?,
	}
	Ok(())
}
