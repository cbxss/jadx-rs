// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/MappingVisitor.java
//! `net.fabricmc.mappingio.MappingVisitor` (PORTING.md resolved question 19n).
//!
//! Visitation order, as documented by the library:
//! `visitHeader -> visitNamespaces -> visitMetadata* -> visitContent ->
//! visitClass -> visitDstName* -> visitDstDesc* -> visitElementContent -> visitComment? ->
//! [field/method subtrees, each visitX -> visitDstName* -> visitDstDesc* -> visitElementContent ->
//! visitComment? -> (method args/vars)] -> visitEnd`.
//!
//! The visitation of an element's children/content is skipped when the corresponding
//! `visit*` returns false. Every `throws IOException` method returns `JResult`; the Java
//! interface defaults (checked against the 0.8.0 jar with `javap -c -p`) are the trait defaults.

use jadx_java::java::exceptions::{throw, JavaThrowable, UNSUPPORTED_OPERATION_EXCEPTION};
use jadx_java::java::util::EnumSet;
use jadx_java::java::{JResult, JStr};

use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;

// Default bodies keep the Java parameter names (no-op defaults ignore them).
#[allow(unused_variables)]
pub trait MappingVisitor {
	/// Java default: `MappingFlag.NONE` (an empty set).
	fn get_flags(&self) -> EnumSet<MappingFlag> {
		EnumSet::none_of()
	}

	/// Reset the visitor including any chained visitors to allow for another independent
	/// visitation (the one after visitEnd=true). Java default:
	/// `throw new UnsupportedOperationException()` (null message).
	fn reset(&mut self) {
		throw(JavaThrowable::without_message(&UNSUPPORTED_OPERATION_EXCEPTION))
	}

	/// Determine whether the header (namespaces, metadata if part of the header) should be
	/// visited. Java default: true.
	fn visit_header(&mut self) -> JResult<bool> {
		Ok(true)
	}

	fn visit_namespaces(&mut self, src_namespace: &JStr, dst_namespaces: &[JStr]) -> JResult<()>;

	/// Java default: no-op.
	fn visit_metadata(&mut self, key: &JStr, value: Option<&JStr>) -> JResult<()> {
		Ok(())
	}

	/// Determine whether the mapping content (classes and anything below, metadata if not
	/// part of the header) should be visited. Java default: true.
	fn visit_content(&mut self) -> JResult<bool> {
		Ok(true)
	}

	fn visit_class(&mut self, src_name: &JStr) -> JResult<bool>;

	fn visit_field(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool>;

	fn visit_method(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool>;

	fn visit_method_arg(&mut self, arg_position: i32, lv_index: i32, src_name: Option<&JStr>) -> JResult<bool>;

	fn visit_method_var(
		&mut self,
		lvt_row_index: i32,
		lv_index: i32,
		start_op_idx: i32,
		end_op_idx: i32,
		src_name: Option<&JStr>,
	) -> JResult<bool>;

	/// Finish the visitation pass. Returns true if the visitation pass is final, false if
	/// it should be started over. Java default: true.
	fn visit_end(&mut self) -> JResult<bool> {
		Ok(true)
	}

	/// Destination name for the current element.
	fn visit_dst_name(&mut self, target_kind: MappedElementKind, namespace: i32, name: &JStr) -> JResult<()>;

	/// Destination descriptor for the current element. Java default: no-op.
	fn visit_dst_desc(&mut self, target_kind: MappedElementKind, namespace: i32, desc: &JStr) -> JResult<()> {
		Ok(())
	}

	/// Determine whether the element content (comment, sub-elements) should be visited.
	/// Java default: true.
	fn visit_element_content(&mut self, target_kind: MappedElementKind) -> JResult<bool> {
		Ok(true)
	}

	/// Comment for the specified element (last content-visited or any parent).
	fn visit_comment(&mut self, target_kind: MappedElementKind, comment: &JStr) -> JResult<()>;
}

#[cfg(test)]
mod tests {
	use super::*;
	use jadx_java::java::exceptions::java_try;

	fn opt(s: Option<&JStr>) -> Option<String> {
		s.map(|s| s.to_string())
	}

	/// Implements only the abstract methods of the Java interface, recording each call.
	#[derive(Default)]
	struct Recorder {
		log: Vec<String>,
	}

	impl MappingVisitor for Recorder {
		fn visit_namespaces(&mut self, src_namespace: &JStr, dst_namespaces: &[JStr]) -> JResult<()> {
			let dst: Vec<String> = dst_namespaces.iter().map(|s| s.to_string()).collect();
			self.log.push(format!("ns {} {:?}", src_namespace, dst));
			Ok(())
		}

		fn visit_class(&mut self, src_name: &JStr) -> JResult<bool> {
			self.log.push(format!("class {}", src_name));
			Ok(true)
		}

		fn visit_field(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
			self.log.push(format!("field {} {:?}", src_name, opt(src_desc)));
			Ok(false)
		}

		fn visit_method(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
			self.log.push(format!("method {} {:?}", src_name, opt(src_desc)));
			Ok(true)
		}

		fn visit_method_arg(&mut self, arg_position: i32, lv_index: i32, src_name: Option<&JStr>) -> JResult<bool> {
			self.log.push(format!("arg {} {} {:?}", arg_position, lv_index, opt(src_name)));
			Ok(true)
		}

		fn visit_method_var(
			&mut self,
			lvt_row_index: i32,
			lv_index: i32,
			start_op_idx: i32,
			end_op_idx: i32,
			src_name: Option<&JStr>,
		) -> JResult<bool> {
			self.log.push(format!(
				"var {} {} {} {} {:?}",
				lvt_row_index,
				lv_index,
				start_op_idx,
				end_op_idx,
				opt(src_name)
			));
			Ok(true)
		}

		fn visit_dst_name(&mut self, target_kind: MappedElementKind, namespace: i32, name: &JStr) -> JResult<()> {
			self.log.push(format!("dst {:?} {} {}", target_kind, namespace, name));
			Ok(())
		}

		fn visit_comment(&mut self, target_kind: MappedElementKind, comment: &JStr) -> JResult<()> {
			self.log.push(format!("comment {:?} {}", target_kind, comment));
			Ok(())
		}
	}

	#[test]
	fn defaults_match_java_interface() {
		let mut v = Recorder::default();
		assert!(v.get_flags().is_empty());
		assert!(v.visit_header().unwrap());
		v.visit_metadata(&JStr::from("k"), Some(&JStr::from("v"))).unwrap();
		v.visit_metadata(&JStr::from("k"), None).unwrap();
		assert!(v.visit_content().unwrap());
		assert!(v.visit_end().unwrap());
		v.visit_dst_desc(MappedElementKind::Field, 0, &JStr::from("I")).unwrap();
		for kind in [
			MappedElementKind::Class,
			MappedElementKind::Field,
			MappedElementKind::Method,
			MappedElementKind::MethodArg,
			MappedElementKind::MethodVar,
		] {
			assert!(v.visit_element_content(kind).unwrap());
		}
		// The defaults record nothing (no-op bodies).
		assert!(v.log.is_empty());
	}

	#[test]
	fn default_reset_throws_unsupported_operation_without_message() {
		let mut v = Recorder::default();
		let err = java_try(|| {
			v.reset();
			Ok(())
		})
		.unwrap_err();
		assert!(err.is_instance_of(&UNSUPPORTED_OPERATION_EXCEPTION));
		assert!(err.get_message().is_none());
	}

	#[test]
	fn usable_as_trait_object() {
		let mut rec = Recorder::default();
		{
			let v: &mut dyn MappingVisitor = &mut rec;
			if v.visit_header().unwrap() {
				v.visit_namespaces(&JStr::from("official"), &[JStr::from("named")]).unwrap();
			}
			if v.visit_content().unwrap() && v.visit_class(&JStr::from("a")).unwrap() {
				v.visit_dst_name(MappedElementKind::Class, 0, &JStr::from("pkg/Foo")).unwrap();
				if v.visit_element_content(MappedElementKind::Class).unwrap() {
					v.visit_comment(MappedElementKind::Class, &JStr::from("doc")).unwrap();
				}
				assert!(!v.visit_field(&JStr::from("b"), Some(&JStr::from("I"))).unwrap());
				if v.visit_method(&JStr::from("c"), None).unwrap() {
					v.visit_method_arg(0, 1, None).unwrap();
					v.visit_method_var(0, 2, 3, 4, Some(&JStr::from("x"))).unwrap();
				}
			}
			assert!(v.visit_end().unwrap());
		}
		assert_eq!(
			rec.log,
			vec![
				"ns official [\"named\"]",
				"class a",
				"dst Class 0 pkg/Foo",
				"comment Class doc",
				"field b Some(\"I\")",
				"method c None",
				"arg 0 1 None",
				"var 0 2 3 4 Some(\"x\")",
			]
		);
	}
}
