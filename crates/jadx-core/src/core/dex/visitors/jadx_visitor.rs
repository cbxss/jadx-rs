// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/JadxVisitor.java

use crate::java::{JClass, JStr};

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
/// - `runAfter()` / `runBefore()` (`Class<? extends IDexTreeVisitor>[]`, default `{}`) →
///   `&'static [JClass]` (PORTING "`Foo.class` as a value"); `new` leaves them at `{}`, set them
///   with `with_run_after` / `with_run_before`.
///
/// Identity equality (TYPES.tsv `annotation`, `identity`): no `PartialEq` is derived.
pub struct JadxVisitor {
	name: JStr,
	desc: JStr,
	run_after: &'static [JClass],
	run_before: &'static [JClass],
}

impl JadxVisitor {
	/// Creates one annotation instance with its elements given explicitly
	/// (`@JadxVisitor(name = ..., desc = ...)`). `runAfter` / `runBefore` are left at their Java
	/// default `{}`.
	pub fn new(name: JStr, desc: JStr) -> JadxVisitor {
		JadxVisitor { name, desc, run_after: &[], run_before: &[] }
	}

	/// Sets the `runAfter = { A.class, ... }` element.
	pub fn with_run_after(mut self, run_after: &'static [JClass]) -> JadxVisitor {
		self.run_after = run_after;
		self
	}

	/// Sets the `runBefore = { A.class, ... }` element.
	pub fn with_run_before(mut self, run_before: &'static [JClass]) -> JadxVisitor {
		self.run_before = run_before;
		self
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
	pub fn run_after(&self) -> &'static [JClass] {
		self.run_after
	}

	/// Java `Class<? extends IDexTreeVisitor>[] runBefore() default {}`: this visitor must be run
	/// before the listed visitors.
	pub fn run_before(&self) -> &'static [JClass] {
		self.run_before
	}
}
