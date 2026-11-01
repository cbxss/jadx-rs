// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/insns/custom/ICustomPayload.java

use std::any::Any;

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
pub trait ICustomPayload: Any + Send + Sync {}
