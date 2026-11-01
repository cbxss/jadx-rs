// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/insns/custom/ICustomPayload.java

use std::any::Any;

use jadx_java::shared::Shared;

use crate::api::plugins::input::data::i_method_ref::IMethodRef;
use crate::api::plugins::input::insns::custom::i_array_payload::IArrayPayload;

/// Java `public interface ICustomPayload`.
///
/// The Java interface declares no members (no methods, fields or constants).
///
/// Representation: TYPES.tsv gives scope `value`, equality `identity` and an empty Rust column, so
/// PORTING.md Resolved question 9 applies and a held value is `Shared<dyn ICustomPayload>`
/// (`DexInsnData.payload` is `Option<Shared<dyn ICustomPayload>>`). The trait is the `dyn` type of
/// that handle. `Any` is a supertrait so `Shared::downcast::<Concrete>(|a| a)` can express Java's
/// casts (`(ISwitchPayload) payload`, `(IMethodRef) payload`, `(ICallSite) payload`) by checking
/// the concrete implementor. A null cast yields `None` (the caller maps the `Option`).
///
/// Implementors in Rust scope: `CallSite`, `DexMethodRef`, `DexArrayPayload`, `SwitchPayload`.
/// Out of scope: `JavaMethodRef` (jadx-java-input) and `CachedMethodRef` (jadx-gui).
///
/// `Send + Sync` because `Shared<dyn ICustomPayload>` is held on its own (insn data, decoders,
/// visitors), matching the `Send + Sync` bounds on `IMethodProto` and `IMethodRef`.
pub trait ICustomPayload: Any + Send + Sync {
    /// Interface-cast hook for Java `(IArrayPayload) payload`. Not a Java member: Rust cannot cast a
    /// `dyn ICustomPayload` to another trait object, so implementors of `IArrayPayload` override
    /// this to return `Some(self)`. `None` means the Java cast would throw `ClassCastException`.
    fn as_array_payload(&self) -> Option<&dyn IArrayPayload> {
        None
    }

    /// Interface-cast hook for Java `(IMethodRef) payload`. Not a Java member: implementors of
    /// `IMethodRef` override this to upcast `this` (the handle to `self`) to
    /// `Shared<dyn IMethodRef>`. `None` means the Java cast would throw `ClassCastException`.
    fn as_method_ref(&self, this: &Shared<dyn ICustomPayload>) -> Option<Shared<dyn IMethodRef>> {
        let _ = this;
        None
    }
}
