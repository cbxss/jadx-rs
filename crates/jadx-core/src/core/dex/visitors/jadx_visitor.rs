// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/JadxVisitor.java

use crate::java::JStr;

/// Java `@Retention(RetentionPolicy.RUNTIME) @Target(ElementType.TYPE) public @interface JadxVisitor`.
///
/// Annotation type describing the dependencies of a jadx visitor (`IDexTreeVisitor`). Each visitor
/// class carries one of these as metadata; the only reader in jadx is
/// `JadxVisitorsOrderTest.java` (`passClass.getAnnotation(JadxVisitor.class)`), which checks the
/// pass order. Java annotations are not instantiated by jadx code, so the Rust side represents one
/// instance per use site as a plain value.
///
/// Elements:
/// - `name()` (required, `String`) → `name`.
/// - `desc()` (`String`, default `""`) → `desc`. The Java default is supplied by the caller of
///   `new` (no constructor exists for annotations).
/// - `runAfter()` / `runBefore()` (`Class<? extends IDexTreeVisitor>[]`, default `{}`): not
///   represented yet, see `run_after` / `run_before` below.
///
/// Identity equality (TYPES.tsv `annotation`, `identity`): no `PartialEq` is derived.
pub struct JadxVisitor {
	name: JStr,
	desc: JStr,
}

impl JadxVisitor {
	/// Creates one annotation instance with its elements given explicitly
	/// (`@JadxVisitor(name = ..., desc = ...)`). `runAfter` / `runBefore` are left at their Java
	/// default `{}`, which is also what `new` produces for them.
	pub fn new(name: JStr, desc: JStr) -> JadxVisitor {
		JadxVisitor { name, desc }
	}

	/// Java `String name()`: visitor short name (identifier).
	pub fn name(&self) -> &JStr {
		&self.name
	}

	/// Java `String desc() default ""`: detailed visitor description.
	pub fn desc(&self) -> &JStr {
		&self.desc
	}

	/// Java `Class<? extends IDexTreeVisitor>[] runAfter() default {}`: this visitor must be run
	/// after the listed visitors.
	pub fn run_after(&self) -> ! {
		todo!(
			"JadxVisitor.java:27: Class<? extends IDexTreeVisitor>[] element has no Rust class-token type \
			 in TYPES.tsv or crate::java; needs a representation of IDexTreeVisitor implementor classes"
		)
	}

	/// Java `Class<? extends IDexTreeVisitor>[] runBefore() default {}`: this visitor must be run
	/// before the listed visitors.
	pub fn run_before(&self) -> ! {
		todo!(
			"JadxVisitor.java:32:Class<? extends IDexTreeVisitor>[] element has no Rust class-token type \
			 in TYPES.tsv or crate::java; needs a representation of IDexTreeVisitor implementor classes"
		)
	}
}
