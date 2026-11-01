// Ported from jadx-core/src/main/java/jadx/core/utils/GsonUtils.java

//! `public class GsonUtils`: Gson builder helpers and the `InterfaceReplace` adapter.
//!
//! Every Gson item here (`Gson`, `GsonBuilder`, `Strictness`, `JsonElement`, `JsonSerializer`,
//! `JsonDeserializer`, `JsonSerializationContext`, `JsonDeserializationContext`,
//! `JsonParseException`) comes from the external `com.google.gson` library. None has a row in
//! `TYPES.tsv`, and `crate::java` has no binding for them, so no Rust signature can name them
//! (PORTING.md "Resolved questions" 1: `todo!` when the type is not in `TYPES.tsv`; no guessed
//! APIs). The items that depend on them are therefore not declared yet: each Java member is kept
//! as a comment with its Java signature and body, at the position it has in Java, so the Gson
//! binding can add the Rust item in the same place. `buildGson` / `defaultGsonBuilder` now use
//! the `crate::java::ext::gson` binding (`Gson`, `GsonBuilder`, `Strictness`). `java.lang.reflect.Type` is external in the
//! same way.
//!
//! `Class<T>` follows the codebase convention (`base_plugin_options_builder.rs`): it only fixes the
//! type parameter, so it is `PhantomData<T>`. Java passes a `Class` by reference and never
//! consumes it, so the handle is `Copy` and identity-free.

use std::marker::PhantomData;

use crate::java::ext::gson::{Gson, GsonBuilder, Strictness};

/// `public static Gson buildGson() { return defaultGsonBuilder().create(); }`
pub fn build_gson() -> Gson {
	default_gson_builder().create()
}

/// `public static GsonBuilder defaultGsonBuilder()`:
/// ```java
/// return new GsonBuilder()
///     .disableJdkUnsafe()
///     .disableInnerClassSerialization()
///     .setStrictness(Strictness.STRICT)
///     .setPrettyPrinting();
/// ```
pub fn default_gson_builder() -> GsonBuilder {
	let mut b = GsonBuilder::new();
	b.disable_jdk_unsafe()
		.disable_inner_class_serialization()
		.set_strictness(Strictness::STRICT)
		.set_pretty_printing();
	b
}

/// `public static <T> InterfaceReplace<T> interfaceReplace(Class<T> replaceCls)`:
/// `return new InterfaceReplace<>(replaceCls);`
pub fn interface_replace<T>(replace_cls: PhantomData<T>) -> InterfaceReplace<T> {
	InterfaceReplace::new(replace_cls)
}

/// `public static final class InterfaceReplace<T> implements JsonSerializer<T>, JsonDeserializer<T>`.
///
/// Binding decision (open): Java's `InterfaceReplace` is an open implementation of Gson's two
/// interfaces, so once the Gson binding exists it becomes `impl JsonSerializer<T> for
/// InterfaceReplace<T>` and `impl JsonDeserializer<T> for InterfaceReplace<T>`, and the binding
/// must provide `registerTypeAdapter` / `registerTypeHierarchyAdapter` taking those traits:
/// `JadxProject.java:386-389` registers `interfaceReplace(JadxCodeComment.class)` and three other
/// adapters that way. Until then the two `@Override` methods are not declared (see below).
pub struct InterfaceReplace<T> {
	/// `private final Class<T> replaceCls;`
	replace_cls: PhantomData<T>,
}

impl<T> InterfaceReplace<T> {
	/// `private InterfaceReplace(Class<T> replaceCls) { this.replaceCls = replaceCls; }`
	fn new(replace_cls: PhantomData<T>) -> InterfaceReplace<T> {
		InterfaceReplace { replace_cls }
	}

	// JAVA: @Override public T deserialize(JsonElement json, Type typeOfT,
	//           JsonDeserializationContext context) throws JsonParseException {
	//           return context.deserialize(json, this.replaceCls);
	//       }
	//   `JsonParseException` is unchecked, so no `Result`. Needs the Gson binding (`JsonElement`,
	//   `Type`, `JsonDeserializationContext`): not declared yet.

	// JAVA: @Override public JsonElement serialize(T src, Type typeOfSrc,
	//           JsonSerializationContext context) {
	//           return context.serialize(src, this.replaceCls);
	//       }
	//   Needs the Gson binding (`JsonElement`, `Type`, `JsonSerializationContext`): not declared yet.
	//   When declared, `src` is `&T` (Java passes by reference; the caller keeps its object).
}
