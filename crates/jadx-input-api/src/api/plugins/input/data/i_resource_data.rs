// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/IResourceData.java

/// Java `public interface IResourceData`.
///
/// The Java interface declares no members (no methods, fields or constants). TYPES.tsv: scope
/// `value`, equality `identity`, empty Rust column. PORTING.md rule 9 (Handles the tables leave
/// implicit): an interface with `identity` equality and an empty Rust column is used as
/// `Shared<dyn IResourceData>`. The empty trait below exists only as the `dyn` target for that
/// handle; it is not a new trait for open implementors (none exist here, and no Java code
/// references this interface).
pub trait IResourceData {}
