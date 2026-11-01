// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/AttachCommentsVisitor.java

use crate::api::data::code_ref_type::CodeRefType;
use crate::api::data::i_code_comment::ICodeComment;
use crate::api::data::i_code_data::ICodeData;
use crate::api::data::i_java_code_ref::IJavaCodeRef;
use crate::api::data::i_java_node_ref::RefType;
use crate::core::codegen::utils::code_comment::CodeComment;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::i_code_data_update_listener::ICodeDataUpdateListener;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, InsnId, MethodId, Shared};
use crate::java::util::HashMap;
use crate::java::{JList, JResult, JStr};
use crate::jthrow;

/// Java `@JadxVisitor(name = "AttachComments", desc = "Attach user code comments",
/// runBefore = {ProcessInstructionsVisitor.class})` on the class.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runBefore = { ProcessInstructionsVisitor.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.ProcessInstructionsVisitor"),
	];
	JadxVisitor::new(JStr::from("AttachComments"), JStr::from("Attach user code comments"))
		.with_run_before(RUN_BEFORE)
}

/// Java `Map<String, List<ICodeComment>>` built by `Collectors.groupingBy` (a `HashMap` of
/// `ArrayList`s) or `Collections.emptyMap()`. Lookup-only, never iterated, so Java's `HashMap`
/// order does not matter.
type ClsCommentsMap = HashMap<JStr, JList<Shared<dyn ICodeComment>>>;

/// Java `public class AttachCommentsVisitor extends AbstractVisitor`.
///
/// `clsCommentsMap` is `Option<..>` (OWNERSHIP.tsv: null until `init`, null-checked in
/// `getCommentsData`). It sits in a `Shared` cell because `init` registers the bound method
/// reference `this::updateCommentsData` with `RootNode`: the listener and the visitor must update
/// and read the same field. `Clone` clones the handle, so a clone is the same Java object (`this`).
#[derive(Clone)]
pub struct AttachCommentsVisitor {
	cls_comments_map: Shared<Option<ClsCommentsMap>>,
}

crate::java_object!(AttachCommentsVisitor, "jadx.core.dex.visitors.AttachCommentsVisitor");

impl Default for AttachCommentsVisitor {
	fn default() -> Self {
		Self::new()
	}
}

impl AttachCommentsVisitor {
	/// Java implicit default constructor (`clsCommentsMap` starts null).
	pub fn new() -> AttachCommentsVisitor {
		AttachCommentsVisitor { cls_comments_map: Shared::new(None) }
	}

	/// Java `AbstractVisitor.toString()`: `return getName();`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}

	fn get_comments_data(&self, root: &RootNode, cls: ClassId) -> JList<Shared<dyn ICodeComment>> {
		// The Java method returns the map's internal list (or an empty list); the caller only
		// iterates it while nothing changes the map, so a copy of the handles is equivalent and
		// avoids holding the map guard across `applyComments`.
		let map = self.cls_comments_map.get();
		let Some(cls_comments_map) = map.as_ref() else {
			return JList::empty_list();
		};
		let cls_comments = cls_comments_map.get(&ClassInfo::get_raw_name(root, ClassNode::get_class_info(root, cls)));
		match cls_comments {
			None => JList::empty_list(),
			Some(cls_comments) => cls_comments.clone(),
		}
	}

	fn update_comments_data(&self, data: Option<Shared<dyn ICodeData>>) {
		match data {
			None => {
				// Collections.emptyMap()
				*self.cls_comments_map.get() = Some(HashMap::new());
			}
			Some(data) => {
				let data = data.get();
				let mut map: ClsCommentsMap = HashMap::new();
				for c in data.get_comments() {
					// .collect(Collectors.groupingBy(c -> c.getNodeRef().getDeclaringClass()))
					let key = c
						.get()
						.get_node_ref()
						.get_declaring_class()
						.expect("NPE: element cannot be mapped to a null key");
					map.compute_if_absent(key, |_| JList::new()).add(c.clone());
				}
				*self.cls_comments_map.get() = Some(map);
			}
		}
	}
}

impl IDexTreeVisitor for AttachCommentsVisitor {
	/// Java `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("AttachCommentsVisitor")
	}

	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		self.update_comments_data(root.get_args().get_code_data());
		// root.registerCodeDataUpdateListener(this::updateCommentsData);
		root.register_code_data_update_listener(Box::new(UpdateCommentsDataListener(self.clone())));
		Ok(())
	}

	fn visit_class_node(&mut self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		let cls_comments = self.get_comments_data(cx.root, cls);
		if !cls_comments.is_empty() {
			apply_comments(cx, cls, &cls_comments);
		}
		// cls.getInnerClasses().forEach(this::visit); the list is not modified by visiting, so a
		// snapshot of the IDs iterates the same elements.
		let inner_classes: Vec<ClassId> = ClassNode::get_inner_classes(cx.root, cls).to_vec();
		for inner in inner_classes {
			self.visit_class_node(cx, inner)?;
		}
		Ok(false)
	}

	/// Java `AbstractVisitor.visit(MethodNode)`: no op implementation.
	fn visit_method_node(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId) -> JResult<()> {
		// no op implementation
		Ok(())
	}
}

/// The listener object Java creates for the method reference `this::updateCommentsData`.
struct UpdateCommentsDataListener(AttachCommentsVisitor);

impl ICodeDataUpdateListener for UpdateCommentsDataListener {
	// The Java method reference `this::updateCommentsData` does not use the root; the `_root`
	// parameter only matches the trait signature.
	fn updated(&mut self, _root: &mut RootNode, code_data: Option<Shared<dyn ICodeData>>) {
		self.0.update_comments_data(code_data);
	}
}

fn apply_comments(cx: &mut Ctx<'_>, cls: ClassId, cls_comments: &JList<Shared<dyn ICodeComment>>) {
	for comment in cls_comments {
		let comment_guard = comment.get();
		let comment: &dyn ICodeComment = &*comment_guard;
		let node_ref = comment.get_node_ref();
		match node_ref.get_type().expect("NPE: switch on null RefType") {
			RefType::CLASS => {
				add_comment(Some(&mut cx.root.arenas.classes[cls]), comment);
			}

			RefType::FIELD => {
				let field_node = match node_ref.get_short_id() {
					Some(short_id) => ClassNode::search_field_by_short_id(cx.root, cls, &short_id),
					// JAVA: searchFieldByShortId(null) compares every short id with
					// `equals(null)`, which is false, so it returns null.
					None => None,
				};
				match field_node {
					None => {
						tracing::warn!("Field reference not found: {}", node_ref.to_jstring());
					}
					Some(field_node) => {
						add_comment(Some(&mut cx.root.arenas.fields[field_node]), comment);
					}
				}
			}

			RefType::METHOD => {
				let method_node = match node_ref.get_short_id() {
					Some(short_id) => ClassNode::search_method_by_short_id(cx.root, cls, &short_id),
					// JAVA: searchMethodByShortId(null) compares every short id with
					// `equals(null)`, which is false, so it returns null.
					None => None,
				};
				match method_node {
					None => {
						tracing::warn!("Method reference not found: {}", node_ref.to_jstring());
					}
					Some(method_node) => {
						let code_ref = comment.get_code_ref();
						match code_ref {
							None => {
								add_comment(Some(&mut cx.root.arenas.methods[method_node]), comment);
							}
							Some(code_ref) => {
								process_custom_attach(&mut cx.for_mth(method_node), method_node, code_ref, comment);
							}
						}
					}
				}
			}

			// Java switch has no case for PKG: no-op.
			RefType::PKG => {}
		}
	}
}

/// Java `private static InsnNode getInsnByOffset(MethodNode mth, int offset)`.
///
/// Java catches any `Exception` from `mth.getInstructions()[offset]`: a NullPointerException when
/// the instructions array is null, an ArrayIndexOutOfBoundsException when `offset` is out of range.
/// Both are checked explicitly here with the same warn and null result. An in-range gap in the
/// array is a Java `null` element, returned as `None` without a warning.
fn get_insn_by_offset(cx: &Ctx<'_>, mth: MethodId, offset: i32) -> Option<InsnId> {
	let insn = match MethodNode::get_instructions(cx, mth) {
		Some(insn_arr) if offset >= 0 && (offset as usize) < insn_arr.len() => Ok(insn_arr[offset as usize]),
		_ => Err(()),
	};
	match insn {
		Ok(insn) => insn,
		Err(()) => {
			tracing::warn!(
				"Insn reference not found in: {} with offset: {}",
				MethodNode::to_jstring(cx.root, mth),
				offset
			);
			None
		}
	}
}

fn process_custom_attach(cx: &mut Ctx<'_>, mth: MethodId, code_ref: &dyn IJavaCodeRef, comment: &dyn ICodeComment) {
	let attach_type = code_ref.get_attach_type().expect("NPE: switch on null CodeRefType");
	match attach_type {
		CodeRefType::INSN => {
			let insn = get_insn_by_offset(cx, mth, code_ref.get_index());
			match insn {
				Some(insn) => add_comment(Some(&mut cx.body_of_mut(mth).insns[insn]), comment),
				None => add_comment::<crate::core::dex::nodes::insn_node::InsnNode>(None, comment),
			}
		}
		_ => {
			jthrow!(JADX_RUNTIME_EXCEPTION, "Unexpected attach type: {}", attach_type.to_jstring());
		}
	}
}

/// Java `private static void addComment(@Nullable IAttributeNode node, ICodeComment comment)`.
/// Generic over the concrete node struct (the generic `addAttr` member is not callable on
/// `dyn IAttributeNode`).
fn add_comment<N: IAttributeNode>(node: Option<&mut N>, comment: &dyn ICodeComment) {
	let Some(node) = node else {
		return;
	};
	node.add_attr_i_jadx_attr_type_t(&a_type::CODE_COMMENTS, CodeComment::new_i_code_comment(comment));
}
