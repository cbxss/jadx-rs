// Ported from jadx-cli/src/main/java/jadx/cli/config/JadxConfigExclude.java

/// Java `@Retention(RUNTIME) @Target(FIELD) public @interface JadxConfigExclude {}`.
///
/// A marker annotation with no elements, applied to fields. Its users in jadx:
/// the field annotation on 15 fields of `JadxCLIArgs.java`, one field of
/// `JadxGUIArgs.java`, and fields of `JadxSettings.java` (jadx-gui), where
/// `f.getAnnotation(JadxConfigExclude.class) != null` is read reflectively by
/// the exclusion strategies. The presence check in `JadxConfigAdapter.java`
/// is read the same way. The Rust side carries the marker as this unit type;
/// per-field presence has no Rust representation yet (see guide_gaps).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct JadxConfigExclude;
