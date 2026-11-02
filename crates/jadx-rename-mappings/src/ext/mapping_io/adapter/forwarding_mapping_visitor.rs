// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/adapter/ForwardingMappingVisitor.java
//! `public abstract class ForwardingMappingVisitor implements MappingVisitor`: every visit is
//! delegated unchanged to `next` (the `protected final MappingVisitor next` field).
//!
//! Java subclasses (`MappingSourceNsSwitch`, ...) extend it and override some methods; in Rust a
//! "subclass" embeds a `ForwardingMappingVisitor` (or just holds `next` itself) and forwards the
//! methods it does not override to it. The abstract class has no abstract methods, so the Rust
//! struct is directly usable as a pure pass-through visitor.
//!
//! The constructor's `Objects.requireNonNull(next, "null next")` is unreachable: `next` is a
//! `&mut dyn MappingVisitor`, which is never null.

use jadx_java::java::exceptions::JResult;
use jadx_java::java::util::EnumSet;
use jadx_java::java::JStr;

use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;

pub struct ForwardingMappingVisitor<'a> {
	/// `protected final MappingVisitor next`
	pub next: &'a mut dyn MappingVisitor,
}

impl<'a> ForwardingMappingVisitor<'a> {
	/// `protected ForwardingMappingVisitor(MappingVisitor next)`
	pub fn new(next: &'a mut dyn MappingVisitor) -> Self {
		ForwardingMappingVisitor { next }
	}
}

impl MappingVisitor for ForwardingMappingVisitor<'_> {
	fn get_flags(&self) -> EnumSet<MappingFlag> {
		self.next.get_flags()
	}

	fn reset(&mut self) {
		self.next.reset();
	}

	fn visit_header(&mut self) -> JResult<bool> {
		self.next.visit_header()
	}

	fn visit_namespaces(&mut self, src_namespace: &JStr, dst_namespaces: &[JStr]) -> JResult<()> {
		self.next.visit_namespaces(src_namespace, dst_namespaces)
	}

	fn visit_metadata(&mut self, key: &JStr, value: Option<&JStr>) -> JResult<()> {
		self.next.visit_metadata(key, value)
	}

	fn visit_content(&mut self) -> JResult<bool> {
		self.next.visit_content()
	}

	fn visit_class(&mut self, src_name: &JStr) -> JResult<bool> {
		self.next.visit_class(src_name)
	}

	fn visit_field(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		self.next.visit_field(src_name, src_desc)
	}

	fn visit_method(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		self.next.visit_method(src_name, src_desc)
	}

	fn visit_method_arg(&mut self, arg_position: i32, lv_index: i32, src_name: Option<&JStr>) -> JResult<bool> {
		self.next.visit_method_arg(arg_position, lv_index, src_name)
	}

	fn visit_method_var(
		&mut self,
		lvt_row_index: i32,
		lv_index: i32,
		start_op_idx: i32,
		end_op_idx: i32,
		src_name: Option<&JStr>,
	) -> JResult<bool> {
		self.next.visit_method_var(lvt_row_index, lv_index, start_op_idx, end_op_idx, src_name)
	}

	fn visit_end(&mut self) -> JResult<bool> {
		self.next.visit_end()
	}

	fn visit_dst_name(&mut self, target_kind: MappedElementKind, namespace: i32, name: &JStr) -> JResult<()> {
		self.next.visit_dst_name(target_kind, namespace, name)
	}

	fn visit_dst_desc(&mut self, target_kind: MappedElementKind, namespace: i32, desc: &JStr) -> JResult<()> {
		self.next.visit_dst_desc(target_kind, namespace, desc)
	}

	fn visit_element_content(&mut self, target_kind: MappedElementKind) -> JResult<bool> {
		self.next.visit_element_content(target_kind)
	}

	fn visit_comment(&mut self, target_kind: MappedElementKind, comment: &JStr) -> JResult<()> {
		self.next.visit_comment(target_kind, comment)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// Records every call and returns a scripted boolean, so the test can check that arguments
	/// and return values pass through untouched.
	struct Recorder {
		log: Vec<String>,
		ret: bool,
	}

	fn s(o: Option<&JStr>) -> String {
		o.map_or_else(|| "null".to_string(), |v| v.to_string())
	}

	impl MappingVisitor for Recorder {
		fn get_flags(&self) -> EnumSet<MappingFlag> {
			EnumSet::none_of()
		}
		fn reset(&mut self) {
			self.log.push("reset".into());
		}
		fn visit_header(&mut self) -> JResult<bool> {
			self.log.push("header".into());
			Ok(self.ret)
		}
		fn visit_namespaces(&mut self, src: &JStr, dst: &[JStr]) -> JResult<()> {
			let d: Vec<String> = dst.iter().map(|x| x.to_string()).collect();
			self.log.push(format!("namespaces {} [{}]", src, d.join(", ")));
			Ok(())
		}
		fn visit_metadata(&mut self, key: &JStr, value: Option<&JStr>) -> JResult<()> {
			self.log.push(format!("metadata {} {}", key, s(value)));
			Ok(())
		}
		fn visit_content(&mut self) -> JResult<bool> {
			self.log.push("content".into());
			Ok(self.ret)
		}
		fn visit_class(&mut self, n: &JStr) -> JResult<bool> {
			self.log.push(format!("class {}", n));
			Ok(self.ret)
		}
		fn visit_field(&mut self, n: &JStr, d: Option<&JStr>) -> JResult<bool> {
			self.log.push(format!("field {} {}", n, s(d)));
			Ok(self.ret)
		}
		fn visit_method(&mut self, n: &JStr, d: Option<&JStr>) -> JResult<bool> {
			self.log.push(format!("method {} {}", n, s(d)));
			Ok(self.ret)
		}
		fn visit_method_arg(&mut self, p: i32, lv: i32, n: Option<&JStr>) -> JResult<bool> {
			self.log.push(format!("arg {} {} {}", p, lv, s(n)));
			Ok(self.ret)
		}
		fn visit_method_var(&mut self, r: i32, lv: i32, st: i32, en: i32, n: Option<&JStr>) -> JResult<bool> {
			self.log.push(format!("var {} {} {} {} {}", r, lv, st, en, s(n)));
			Ok(self.ret)
		}
		fn visit_end(&mut self) -> JResult<bool> {
			self.log.push("end".into());
			Ok(self.ret)
		}
		fn visit_dst_name(&mut self, k: MappedElementKind, ns: i32, n: &JStr) -> JResult<()> {
			self.log.push(format!("dstName {} {} {}", k.name(), ns, n));
			Ok(())
		}
		fn visit_dst_desc(&mut self, k: MappedElementKind, ns: i32, d: &JStr) -> JResult<()> {
			self.log.push(format!("dstDesc {} {} {}", k.name(), ns, d));
			Ok(())
		}
		fn visit_element_content(&mut self, k: MappedElementKind) -> JResult<bool> {
			self.log.push(format!("elementContent {}", k.name()));
			Ok(self.ret)
		}
		fn visit_comment(&mut self, k: MappedElementKind, c: &JStr) -> JResult<()> {
			self.log.push(format!("comment {} {}", k.name(), c));
			Ok(())
		}
	}

	fn j(v: &str) -> JStr {
		JStr::from(v)
	}

	fn drive(v: &mut dyn MappingVisitor) -> Vec<bool> {
		let mut r = Vec::new();
		r.push(v.visit_header().unwrap());
		v.visit_namespaces(&j("a"), &[j("b"), j("c")]).unwrap();
		v.visit_metadata(&j("k"), Some(&j("v"))).unwrap();
		v.visit_metadata(&j("k2"), None).unwrap();
		r.push(v.visit_content().unwrap());
		r.push(v.visit_class(&j("pkg/A")).unwrap());
		v.visit_dst_name(MappedElementKind::Class, 0, &j("pkg/B")).unwrap();
		r.push(v.visit_element_content(MappedElementKind::Class).unwrap());
		v.visit_comment(MappedElementKind::Class, &j("cmt")).unwrap();
		r.push(v.visit_field(&j("f"), Some(&j("I"))).unwrap());
		r.push(v.visit_field(&j("g"), None).unwrap());
		v.visit_dst_desc(MappedElementKind::Field, 1, &j("J")).unwrap();
		r.push(v.visit_method(&j("m"), Some(&j("()V"))).unwrap());
		r.push(v.visit_method_arg(1, 2, Some(&j("p"))).unwrap());
		r.push(v.visit_method_arg(3, -1, None).unwrap());
		r.push(v.visit_method_var(4, 5, 6, 7, Some(&j("lv"))).unwrap());
		r.push(v.visit_method_var(-1, 0, -1, -1, None).unwrap());
		r.push(v.visit_end().unwrap());
		v.reset();
		r
	}

	#[test]
	fn forwards_every_visit_unchanged() {
		for ret in [true, false] {
			let mut direct = Recorder { log: Vec::new(), ret };
			let direct_ret = drive(&mut direct);

			let mut next = Recorder { log: Vec::new(), ret };
			let fwd_ret = {
				let mut fwd = ForwardingMappingVisitor::new(&mut next);
				drive(&mut fwd)
			};
			assert_eq!(fwd_ret, direct_ret);
			assert!(fwd_ret.iter().all(|&b| b == ret));
			assert_eq!(next.log, direct.log);
			assert_eq!(next.log.len(), 19);
			assert_eq!(next.log[1], "namespaces a [b, c]");
			assert_eq!(next.log[3], "metadata k2 null");
			assert_eq!(next.log[18], "reset");
		}
	}

	#[test]
	fn forwards_flags() {
		let mut next = Recorder { log: Vec::new(), ret: true };
		let fwd = ForwardingMappingVisitor::new(&mut next);
		assert!(fwd.get_flags().is_empty());
	}
}
