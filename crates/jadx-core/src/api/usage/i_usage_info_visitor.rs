// Ported from jadx-core/src/main/java/jadx/api/usage/IUsageInfoVisitor.java

use crate::ir::{ClassId, FieldId, MethodId, MethodInfoId};
use crate::java::JList;

/// Java `public interface IUsageInfoVisitor`.
///
/// Interface with open implementors (visitors supplied by plugins and tests), so it is a `trait`
/// (PORTING.md: interface with open impls -> `trait`). TYPES.tsv: scope `value`, equality
/// `identity`, empty Rust column, so holders use `Shared<dyn IUsageInfoVisitor>` (PORTING.md
/// resolved question 9; see `IUsageInfoData::visit_usage_data`).
///
/// Implementors accumulate results, so the callbacks take `&mut self`. Callers reach the visitor
/// through its `Shared` handle (`visitor.get().visit_complete()`).
///
/// Node parameters are arena IDs: `ClassNode` -> `ClassId`, `MethodNode` -> `MethodId`,
/// `FieldNode` -> `FieldId`, and `MethodInfo` (root-scope) -> `MethodInfoId` (TYPES.tsv rust
/// column). `java.util.List<T>` parameters are `&JList<T>`: the visitor does not own them.
///
/// None of the callbacks needs the `RootNode` (they only receive IDs), so no root parameter.
pub trait IUsageInfoVisitor {
	/// Java `void visitClassDeps(ClassNode cls, List<ClassNode> deps)`.
	fn visit_class_deps(&mut self, cls: ClassId, deps: &JList<ClassId>);

	/// Java `void visitClassUsage(ClassNode cls, List<ClassNode> usage)`.
	fn visit_class_usage(&mut self, cls: ClassId, usage: &JList<ClassId>);

	/// Java `void visitClassUseInMethods(ClassNode cls, List<MethodNode> methods)`.
	fn visit_class_use_in_methods(&mut self, cls: ClassId, methods: &JList<MethodId>);

	/// Java `void visitFieldsUsage(FieldNode fld, List<MethodNode> methods)`.
	fn visit_fields_usage(&mut self, fld: FieldId, methods: &JList<MethodId>);

	/// Java `void visitMethodsUsage(MethodNode mth, List<MethodNode> methods)`.
	fn visit_methods_usage(&mut self, mth: MethodId, methods: &JList<MethodId>);

	/// Java `void visitMethodsUses(MethodNode mth, List<MethodNode> methods)`.
	fn visit_methods_uses(&mut self, mth: MethodId, methods: &JList<MethodId>);

	/// Java `void visitUnresolvedMethodsUsage(MethodNode mth, List<MethodInfo> methods)`.
	fn visit_unresolved_methods_usage(&mut self, mth: MethodId, methods: &JList<MethodInfoId>);

	/// Java `void visitIsSelfCall(MethodNode mth, boolean isSelfCall)`.
	fn visit_is_self_call(&mut self, mth: MethodId, is_self_call: bool);

	/// Java `void visitComplete()`.
	fn visit_complete(&mut self);
}
