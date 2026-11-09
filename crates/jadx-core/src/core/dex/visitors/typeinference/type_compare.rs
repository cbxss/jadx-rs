// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeCompare.java

use crate::core::clsp::clsp_graph::ClsLookup;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::instructions::args::arg_type::{self, ArgType, WildcardBound};
use crate::core::dex::instructions::args::primitive_type::PrimitiveType;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::typeinference::type_compare_enum::TypeCompareEnum;
use crate::core::dex::visitors::typeinference::type_compare_enum::TypeCompareEnum::{
	CONFLICT, CONFLICT_BY_GENERIC, EQUAL, NARROW, NARROW_BY_GENERIC, UNKNOWN, WIDER, WIDER_BY_GENERIC,
};
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::utils::is_empty_collection;
use crate::ir::{ClassId, ClassInfoId};
use crate::java::JList;
use crate::jthrow;

/// Java `Comparator<ArgType>` held by `TypeCompare`. The comparator reads the enclosing
/// `TypeCompare` (inner class `TypeCompare.this`) and its `root`, both passed at call time.
/// `Send + Sync` so `Shared<TypeCompare>` (and its owners) stay `Sync` (PORTING.md Decision 1);
/// the closures capture nothing.
type ArgTypeCmp = Box<dyn Fn(&TypeCompare, &RootNode, &ArgType, &ArgType) -> i32 + Send + Sync>;

pub struct TypeCompare {
	// JAVA: private final RootNode root; — OWNERSHIP.tsv TypeCompare.root `/*&RootNode param*/`:
	// passed as `root: &RootNode` to every method that reads it.
	comparator: ArgTypeCmp,
	reversed_comparator: ArgTypeCmp,
}

impl TypeCompare {
	// JAVA: public TypeCompare(RootNode root)
	pub fn new() -> TypeCompare {
		// JAVA: this.root = root; — root is a call-time parameter (OWNERSHIP.tsv `/*&RootNode param*/`),
		// so the constructor takes none (TypeUpdate is built before RootNode exists).
		let comparator: ArgTypeCmp = Box::new(|tc, root, a, b| ArgTypeComparator.compare(tc, root, a, b));
		// JAVA: comparator.reversed() = Collections.reverseOrder(comparator): compare(b, a)
		let inner: ArgTypeCmp = Box::new(|tc, root, a, b| ArgTypeComparator.compare(tc, root, a, b));
		let reversed_comparator: ArgTypeCmp = Box::new(move |tc, root, a, b| inner(tc, root, b, a));
		TypeCompare { comparator, reversed_comparator }
	}

	pub fn compare_types_class_node_class_node(&self, root: &RootNode, first: ClassId, second: ClassId) -> TypeCompareEnum {
		self.compare_objects(root, &ClassNode::get_type(root, first), &ClassNode::get_type(root, second))
	}

	pub fn compare_types_class_info_class_info(
		&self,
		root: &RootNode,
		first: ClassInfoId,
		second: ClassInfoId,
	) -> TypeCompareEnum {
		self.compare_objects(root, &ClassInfo::get_type(root, first), &ClassInfo::get_type(root, second))
	}

	pub fn compare_objects(&self, root: &RootNode, first: &ArgType, second: &ArgType) -> TypeCompareEnum {
		if first.same(second) || first == second {
			return TypeCompareEnum::EQUAL;
		}
		self.compare_objects_no_pre_check(root, first, second)
	}

	/// Compare two type and return result for first argument (narrow, wider or conflict)
	pub fn compare_types_arg_type_arg_type(&self, root: &RootNode, first: &ArgType, second: &ArgType) -> TypeCompareEnum {
		if first.same(second) || first == second {
			return TypeCompareEnum::EQUAL;
		}
		let first_known = first.is_type_known();
		let second_known = second.is_type_known();
		if first_known != second_known {
			if first_known {
				return self.compare_with_unknown(first, second);
			} else {
				return self.compare_with_unknown(second, first).invert();
			}
		}
		let first_array = first.is_array();
		let second_array = second.is_array();
		if first_array != second_array {
			if first_array {
				return self.compare_array_with_other_type(first, second);
			} else {
				return self.compare_array_with_other_type(second, first).invert();
			}
		}
		if first_array
		/* && secondArray */
		{
			// both arrays
			return self.compare_types_arg_type_arg_type(
				root,
				&first.get_array_element().expect("NPE: ArgType.getArrayElement()"),
				&second.get_array_element().expect("NPE: ArgType.getArrayElement()"),
			);
		}
		if !first_known
		/* && !secondKnown */
		{
			let variant_len = (first.get_possible_types().len() as i32).cmp(&(second.get_possible_types().len() as i32));
			return if variant_len == std::cmp::Ordering::Greater { WIDER } else { NARROW };
		}
		let first_primitive = first.is_primitive();
		let second_primitive = second.is_primitive();

		let first_obj = first.is_object();
		let second_obj = second.is_object();
		if first_obj && second_obj {
			return self.compare_objects_no_pre_check(root, first, second);
		} else {
			// primitive types conflicts with objects
			if first_obj && second_primitive {
				return CONFLICT;
			}
			if first_primitive && second_obj {
				return CONFLICT;
			}
		}
		if first_primitive && second_primitive {
			return self.compare_primitives(
				first.get_primitive_type().expect("NPE: ArgType.getPrimitiveType()"),
				second.get_primitive_type().expect("NPE: ArgType.getPrimitiveType()"),
			);
		}

		tracing::warn!("Type compare function not complete, can't compare {} and {}", first, second);
		TypeCompareEnum::CONFLICT
	}

	fn compare_array_with_other_type(&self, _array: &ArgType, other: &ArgType) -> TypeCompareEnum {
		if !other.is_type_known() {
			if other.contains(PrimitiveType::ARRAY) {
				return NARROW;
			}
			return CONFLICT;
		}
		if other.is_object() {
			if *other == *arg_type::OBJECT {
				return NARROW;
			}
			return CONFLICT;
		}
		if other.is_primitive() {
			return CONFLICT;
		}
		jthrow!(JADX_RUNTIME_EXCEPTION, "Unprocessed type: {} in array compare", other);
	}

	fn compare_with_unknown(&self, known: &ArgType, unknown: &ArgType) -> TypeCompareEnum {
		if unknown.same(&arg_type::UNKNOWN) {
			return NARROW;
		}
		if unknown.same(&arg_type::UNKNOWN_OBJECT) && (known.is_object() || known.is_array()) {
			return NARROW;
		}
		if *known == *arg_type::OBJECT && unknown.is_array() {
			return WIDER;
		}
		let known_primitive: PrimitiveType;
		if known.is_primitive() {
			known_primitive = known.get_primitive_type().expect("NPE: ArgType.getPrimitiveType()");
		} else if known.is_array() {
			known_primitive = PrimitiveType::ARRAY;
		} else {
			known_primitive = PrimitiveType::OBJECT;
		}
		let possible_types: &[PrimitiveType] = unknown.get_possible_types();
		for &possible_type in possible_types {
			if possible_type == known_primitive {
				return NARROW;
			}
		}
		CONFLICT
	}

	fn compare_objects_no_pre_check(&self, root: &RootNode, first: &ArgType, second: &ArgType) -> TypeCompareEnum {
		let objects_equals = first.get_object() == second.get_object();
		let first_generic_type = first.is_generic_type();
		let second_generic_type = second.is_generic_type();
		if first_generic_type && second_generic_type && !objects_equals {
			return CONFLICT;
		}
		let first_generic = first.is_generic();
		let second_generic = second.is_generic();

		if first_generic_type || second_generic_type {
			let first_wildcard_type: Option<ArgType> = first.get_wildcard_type();
			let second_wildcard_type: Option<ArgType> = second.get_wildcard_type();
			if first_wildcard_type.is_some() || second_wildcard_type.is_some() {
				if first_wildcard_type.is_some()
					&& second_generic_type
					&& first.get_wildcard_bound() == Some(WildcardBound::UNBOUND)
				{
					return CONFLICT;
				}
				if first_generic_type
					&& second_wildcard_type.is_some()
					&& second.get_wildcard_bound() == Some(WildcardBound::UNBOUND)
				{
					return CONFLICT;
				}
			}
			if first_generic_type {
				return self.compare_generic_type_with_object(root, first, second);
			} else {
				return self.compare_generic_type_with_object(root, second, first).invert();
			}
		}
		if objects_equals {
			if first_generic != second_generic {
				return if first_generic { NARROW_BY_GENERIC } else { WIDER_BY_GENERIC };
			}
			// both generics on same object
			if first.get_wildcard_bound().is_some() && second.get_wildcard_bound().is_some() {
				// both wildcards
				return self.compare_wildcard_types(root, first, second);
			}
			let first_generic_types: Option<&JList<ArgType>> = first.get_generic_types();
			let second_generic_types: Option<&JList<ArgType>> = second.get_generic_types();
			if is_empty_collection(first_generic_types.map(|l| &l[..]))
				|| is_empty_collection(second_generic_types.map(|l| &l[..]))
			{
				// check outer types
				let first_outer_type: Option<ArgType> = first.get_outer_type();
				let second_outer_type: Option<ArgType> = second.get_outer_type();
				if let (Some(first_outer_type), Some(second_outer_type)) = (&first_outer_type, &second_outer_type) {
					return self.compare_types_arg_type_arg_type(root, first_outer_type, second_outer_type);
				}
			} else {
				let first_generic_types = first_generic_types.expect("checked non-empty");
				let second_generic_types = second_generic_types.expect("checked non-empty");
				// compare generics arrays
				let len = first_generic_types.len();
				if len == second_generic_types.len() {
					for i in 0..len {
						let res = self.compare_types_arg_type_arg_type(root, &first_generic_types[i], &second_generic_types[i]);
						if res != EQUAL {
							return res;
						}
					}
				}
			}
		}
		let first_is_obj_cls = *first == *arg_type::OBJECT;
		if first_is_obj_cls || *second == *arg_type::OBJECT {
			return if first_is_obj_cls { WIDER } else { NARROW };
		}
		// JAVA: isInstanceOf(root, first, second) -> NARROW; isInstanceOf(root, second, first)
		// -> WIDER; !isClsKnown(first) || !isClsKnown(second) -> UNKNOWN. Same tests in the
		// same order; the `nameMap` lookups they share (pure reads, the map cannot change in
		// between) are made once per type (PORTING.md 30, K3).
		if *first == *second {
			return NARROW;
		}
		// Both names are looked up up front. Java skips the second lookup when `isImplements` finds
		// no first class, or when `!isClsKnown(first)` short-circuits; the extra lookup is a pure
		// read of `nameMap` (always set by this phase), so results and output are unchanged. Both
		// types are object types here (`getObject()` above would have thrown otherwise).
		let first_obj = first.is_object();
		let second_obj = second.is_object();
		let first_cls =
			if first_obj { root.get_clsp().lookup_cls(first.get_object_ref(), first.object_name_java_hash()) } else { ClsLookup::NONE };
		let second_cls =
			if second_obj { root.get_clsp().lookup_cls(second.get_object_ref(), second.object_name_java_hash()) } else { ClsLookup::NONE };
		if first_obj && second_obj && root.get_clsp().is_implements_looked_up(first_cls, second_cls, second.get_object_ref()) {
			return NARROW;
		}
		if *second == *first {
			return WIDER;
		}
		if second_obj && first_obj && root.get_clsp().is_implements_looked_up(second_cls, first_cls, first.get_object_ref()) {
			return WIDER;
		}
		if !(first_obj && first_cls.is_known()) || !(second_obj && second_cls.is_known()) {
			return UNKNOWN;
		}
		TypeCompareEnum::CONFLICT
	}

	fn compare_wildcard_types(&self, root: &RootNode, first: &ArgType, second: &ArgType) -> TypeCompareEnum {
		let first_wildcard_bound: Option<WildcardBound> = first.get_wildcard_bound();
		let second_wildcard_bound: Option<WildcardBound> = second.get_wildcard_bound();
		if first_wildcard_bound == Some(WildcardBound::UNBOUND) {
			return WIDER;
		}
		if second_wildcard_bound == Some(WildcardBound::UNBOUND) {
			return NARROW;
		}
		let wildcard_compare = self.compare_types_arg_type_arg_type(
			root,
			&first.get_wildcard_type().expect("NPE: ArgType.getWildcardType()"),
			&second.get_wildcard_type().expect("NPE: ArgType.getWildcardType()"),
		);
		if first_wildcard_bound == second_wildcard_bound {
			return wildcard_compare;
		}
		CONFLICT
	}

	fn compare_generic_type_with_object(&self, root: &RootNode, generic_type: &ArgType, obj_type: &ArgType) -> TypeCompareEnum {
		if obj_type.is_generic_type() {
			return self.compare_type_variables(root, generic_type, obj_type);
		}
		if obj_type.is_wildcard() {
			return CONFLICT_BY_GENERIC;
		}
		let root_object = *obj_type == *arg_type::OBJECT;
		let extend_types: JList<ArgType> = generic_type.get_extend_types();
		if extend_types.is_empty() {
			return if root_object { NARROW } else { CONFLICT };
		}
		if extend_types.contains(obj_type) || root_object {
			return NARROW;
		}
		for extend_type in extend_types.iter() {
			let res = self.compare_objects_no_pre_check(root, extend_type, obj_type);
			if !res.is_narrow() {
				return res;
			}
		}
		NARROW
	}

	fn compare_type_variables(&self, root: &RootNode, first: &ArgType, second: &ArgType) -> TypeCompareEnum {
		if first.get_object() == second.get_object() {
			let first_extend_types = self.remove_object(first.get_extend_types());
			let second_extend_types = self.remove_object(second.get_extend_types());
			if first_extend_types == second_extend_types {
				return EQUAL;
			}
			let first_ext_size = first_extend_types.len();
			let second_ext_size = second_extend_types.len();
			if first_ext_size == 0 {
				return WIDER;
			}
			if second_ext_size == 0 {
				return NARROW;
			}
			if first_ext_size == 1 && second_ext_size == 1 {
				return self.compare_types_arg_type_arg_type(root, &first_extend_types[0], &second_extend_types[0]);
			}
		}
		CONFLICT
	}

	fn remove_object(&self, extend_types: JList<ArgType>) -> JList<ArgType> {
		if extend_types.contains(&*arg_type::OBJECT) {
			if extend_types.len() == 1 {
				return JList::empty_list();
			}
			// JAVA: new ArrayList<>(extendTypes)
			let mut result: JList<ArgType> = JList::from(extend_types.to_vec());
			// JAVA: result.remove(ArgType.OBJECT) — removes the first element equal to OBJECT
			result.remove_first(|t| *t == *arg_type::OBJECT);
			return result;
		}
		extend_types
	}

	fn compare_primitives(&self, type1: PrimitiveType, type2: PrimitiveType) -> TypeCompareEnum {
		if type1 == PrimitiveType::BOOLEAN || type2 == PrimitiveType::BOOLEAN {
			return if type1 == type2 { EQUAL } else { CONFLICT };
		}

		if type1 == PrimitiveType::VOID || type2 == PrimitiveType::VOID {
			return if type1 == type2 { EQUAL } else { CONFLICT };
		}

		if type1 == PrimitiveType::BYTE && type2 == PrimitiveType::CHAR {
			return WIDER;
		}

		if type1 == PrimitiveType::SHORT && type2 == PrimitiveType::CHAR {
			return WIDER;
		}

		let type1_width = self.get_type_width(type1);
		let type2_width = self.get_type_width(type2);
		if type1_width > type2_width {
			WIDER
		} else if type1_width < type2_width {
			NARROW
		} else {
			EQUAL
		}
	}

	fn get_type_width(&self, type_: PrimitiveType) -> i8 {
		match type_ {
			PrimitiveType::BYTE => 0,
			PrimitiveType::SHORT => 1,
			PrimitiveType::CHAR => 2,
			PrimitiveType::INT => 3,
			PrimitiveType::LONG => 4,
			PrimitiveType::FLOAT => 5,
			PrimitiveType::DOUBLE => 6,
			PrimitiveType::BOOLEAN | PrimitiveType::OBJECT | PrimitiveType::ARRAY | PrimitiveType::VOID => {
				jthrow!(JADX_RUNTIME_EXCEPTION, "Type {} should not be here", type_)
			}
		}
		// JAVA: throw new JadxRuntimeException("Unhandled type: " + type); — unreachable, match is exhaustive
	}

	/// Java `getComparator()`: `Comparator<ArgType>`; `compare(a, b)` → `cmp(root, a, b)`.
	/// The order is not a consistent total order (CONFLICT is -2 both ways; UNKNOWN /
	/// CONFLICT_BY_GENERIC are 0): callers must reproduce Java's `List.sort` (TimSort) and
	/// `Stream.max` (`maxBy`: keep the first on ties) exactly, not Rust's `sort_by` / `max_by`.
	pub fn get_comparator(&self) -> impl Fn(&RootNode, &ArgType, &ArgType) -> i32 + '_ {
		move |root, a, b| (self.comparator)(self, root, a, b)
	}

	/// Java `getReversedComparator()`: `Comparator<ArgType>`; `compare(a, b)` → `cmp(root, a, b)`.
	/// Same caveat as `get_comparator`.
	pub fn get_reversed_comparator(&self) -> impl Fn(&RootNode, &ArgType, &ArgType) -> i32 + '_ {
		move |root, a, b| (self.reversed_comparator)(self, root, a, b)
	}
}

/// Java `private final class ArgTypeComparator implements Comparator<ArgType>` (inner class:
/// `TypeCompare.this` is passed as `tc`).
struct ArgTypeComparator;

impl ArgTypeComparator {
	fn compare(&self, tc: &TypeCompare, root: &RootNode, a: &ArgType, b: &ArgType) -> i32 {
		let result = tc.compare_types_arg_type_arg_type(root, a, b);
		match result {
			CONFLICT => -2,

			WIDER | WIDER_BY_GENERIC => -1,

			NARROW | NARROW_BY_GENERIC => 1,

			EQUAL | _ => 0,
		}
	}
}
