# Porting guide (v2.3)

Goal: **the same jadx, in Rust.** A mechanical, file-by-file port of skylot/jadx @
`6b3116f0c42c2d34feee7babd26af93e6ed128bf` (local: `~/Code/jadx`). Do not redesign. Refactor
toward idiomatic Rust only after the port passes the test suite.

Status: **v2.3** (v2.2 + 7 approved rules from phase 3/4 gaps: resolved questions 11–17, "Identity
hash and class names", "External libraries"). v2.2 was frozen for phase 3 after 3 prep reviews, a 3-file trial and port cluster 1 (36
files, ported and re-ported; its `todo!`s and reviewer notes drove "Resolved questions"). From here
the port runs in large batches that do **not** stop for guide gaps: an unresolved question is a
`todo!("…")` plus a `guide_gaps` note, and the batch moves on. Cross-file API mismatches are not
chased during phase 3 — `cargo check` finds them in phase 4.

## Phases (the Bun pattern)

1. **Prep** — this guide, the tables (`OWNERSHIP.tsv`, `TYPES.tsv`, `OVERLOADS.tsv`), and the
   hand-written shared core (`crate::java`, `crate::ir`). Done.
2. **Trial** — 3 files through the loop. Done; lessons are in this v2.
3. **Port everything** — every row of `port-map.tsv`, run as a workflow in batches of ~200 files
   (leaves first). Per file: one implementer, two adversarial reviewers, one fixer; files under 80
   Java lines use the small model. *The implementer doesn't review; the
   reviewer doesn't implement.* Reviewers see the Java source, the Rust file and this guide — never
   the implementer's reasoning. **No `cargo` in this phase**; files need not compile yet.
4. **Compile** — `cargo check` errors are the work queue, grouped by module.
5. **Test ladder** — `jadx-rs --version` → one trivial DEX → jadx's own tests (`tests/inputs/`;
   assertions run by jadx's Java tests with Rust output swapped in), a batch at a time → diff
   against Java jadx on real APKs. One number: tests passing vs `tests/java-baseline.tsv`
   (Java: 1011 pass / 7 fail). No test is skipped or deleted.

## Files and names

- `port-map.tsv`: every in-scope Java file → its Rust file, leaves-first order. One Java file → one
  Rust file; nested classes stay in it. First line: `// Ported from <java path>`.
- Paths: a Java type in `jadx/core/dex/info/AccessInfo.java` is
  `crate::core::dex::info::access_info::AccessInfo` (Rust path from `port-map.tsv`, minus
  `crates/<crate>/src/` and `.rs`). Other crates: `jadx_input_api::…`, `jadx_dex_input::…`.
- Names: types keep the Java name; members are snake_case of the Java name (`getSVar` →
  `get_s_var`); constants keep `UPPER_CASE`. **Overloads: use `OVERLOADS.tsv`** (`add(AFlag)` →
  `add_a_flag`); a name not listed there is not overloaded and keeps its plain snake_case name.
  Overloaded constructors: `new_<params>` from the same table; a single constructor is `new`.
- Scope v1: jadx-input-api, jadx-zip, jadx-dex-input, jadx-core, jadx-cli; plus the jadx-cli
  runtime plugins jadx-java-input, jadx-xapk-input, jadx-apkm-input, jadx-apks-input,
  jadx-kotlin-metadata, jadx-kotlin-source-debug-extension (resolved question 19); jadx-commons
  jadx-analysis (`--call-graph`, 28 m).

## Shared core API (frozen — use, never re-invent)

`crate::java` and `crate::ir` are hand-written, tested, and the only place these concepts exist.
`java` and `Shared` live in the `jadx-java` crate (every crate depends on it): jadx-core reaches
them as `crate::java::…` / `crate::ir::Shared` / `crate::jthrow!`; the other crates (input-api,
zip, dex-input, cli) as `jadx_java::java::…` / `jadx_java::shared::Shared` / `jadx_java::jthrow!`.
A ported file never defines its own string, error, collection, ID or arena type. If something you
need is missing, write `todo!("needs crate::java::<X>: <what>")` and list it in your report.

| Concept | Use |
|---|---|
| `String` | `JStr` (UTF-16, lone surrogates kept). `java_cmp`, `java_hash`, `len_utf16`, `char_at`, `code_point_at`, `substring`, `index_of*`, `starts_with`, `replace`, `concat`. Native `str` order/len/slicing is forbidden on Java strings |
| `StringBuilder`, string `+` | `JStrBuilder` (`append(&JStr)`, `append_str(&str)` for literals/numbers, `append_char`) |
| `ArrayList` / `List` field | `JList<T>` (modCount; reads via slice deref; `==` is `List.equals`; `into_items()` / `into_iter()` move elements out without `Clone`) |
| `Collections.emptyList()` / `singletonList(e)` / `unmodifiableList(l)`, `List.of`, `toList()` | `JList::empty_list()` / `singleton_list(e)` / `unmodifiable(v)` — mutators throw UOE exactly like the JDK |
| boxed primitive or `String` held as `Object` (`Map<Object, ..>` keys, `Object value` params) | `java::JavaBoxed` (wrapper `equals`/`hashCode`/`toString`); `instanceof Integer` → `matches!` |
| `ConcurrentHashMap` | `java::util::ConcurrentHashMap` (lookup like Java; iterating into output needs a `DIVERGENCES.md` entry) |
| for-each over a list the body may modify (directly or via calls) | `ArrayListItr` pattern in `java/list.rs` (Java's skip/CME behavior); re-read the list from its owner each step |
| `HashMap` / `HashSet` | `java::util::HashMap` / `HashSet` — Java's iteration order. Keys implement `JavaHash` |
| `hashCode` helpers | `JavaHash`, `hash::list_hash`, `hash::objects_hash`; an enum's / arena node's identity `hashCode()` folded into another hash → `hash::identity_hash_stand_in(ordinal_or_index)`; a non-arena object's → `ObjectIdentity` (next rows) |
| `getClass().getName()` / `getSimpleName()` / `"" + getClass()` | `java::object::JavaObject` (`java_class_name()` = Java binary name, `java_simple_name()`); `java::object::class_to_string(name)` = `"class " + name`. Implement with `java_object!(Type, "jadx.pkg.Outer$Inner");` next to the struct. Closed kinds: `fn java_class_name(&self) -> &'static str` on the `XKind` enum, one arm per subclass |
| `Object.toString()` / `Object.hashCode()` / `System.identityHashCode` on a **non-arena** object | non-Java field `java_identity: java::object::ObjectIdentity` + `java_object!(Type, "fq.Name", identity = java_identity);`; `toString` → `object::object_to_string(self)`, `hashCode()` → `self.java_identity_hash()` |
| `Foo.class` as a value (annotation elements, map keys, `==`; not reflection) | `java::lang::JClass::of("<fqcn>")` (`Copy`, `==` = `Class` identity, `get_name()`, `get_simple_name()`); `Class<..>[]` → `&'static [JClass]` |
| `"" + s` / `String.valueOf(s)` on a nullable string | `JStrBuilder::append_nullable(Option<&JStr>)` / `jstr::value_of_nullable` (`"null"`) |
| `LinkedHashMap` / `LinkedHashSet` | `java::util::LinkedHashMap` / `LinkedHashSet` (`shift_remove` for Java `remove`) |
| `EnumSet` | `java::util::EnumSet<E>` with `E: JavaEnum` (ordinal order) |
| `IdentityHashMap` | `java::util::IdentityMap` (insertion order; Java's is nondeterministic) |
| `TreeMap` / `TreeSet` | `BTreeMap` / `BTreeSet` with a key wrapper whose `Ord` is the Java comparator |
| `Double/Float.toString`, `Integer/Long.toHexString` | `java::fmt::*` (verified against JDK 25) |
| exceptions | `java::exceptions` (below) |
| object IDs, arenas | `ir::ids::*`, `ir::Arena` (`alloc`, `alloc_with`, `get`, `get_mut`, `get2_mut`) |
| body ID held outside its body | `ir::BodyRef<I> { mth, epoch, id }` — check `epoch` on use |
| aliased mutable non-node object (attributes, `VarNode`, value types compared with `==`) | `ir::Shared<T>` (`jadx_java::shared`): `get()` = exclusive guard (writes, `&mut self` calls), `get_ref()` = shared guard, may nest (reads, `&self` calls); a conflicting access panics `re-entrant Shared access` (never deadlocks). `ptr_eq` = Java `==`, `identity()`; attributes are `AttrRef<T>` |
| static type change of a `Shared` object (`IJadxAttribute a = commentsAttr;`, `(T) attr`, `instanceof`) | `s.upcast(\|a\| a as _)` / `s.downcast::<T>(\|a\| a)` / `s.is::<T>()` — same object, `ptr_eq` holds; downcast/`is` never borrow (type recorded at `new`), so they work while a guard is held |
| Java `this` passed as a handle / back-reference | `Shared::new_cyclic(\|this\| X { this_ref: this.clone(), .. })` + field `WeakShared<Self>`; `self.this_ref.upgrade()` (`try_upgrade()` → `Option`). Resolved question 13 |
| getter whose `_mut` twin returns a live list or a fresh copy depending on the subclass | `java::list::ListMut<'_, T>` (`Live` / `Fresh` / `Unmodifiable`). Resolved question 15 |
| root objects (`ClassNode`, `ClassInfo`, `MethodInfo`, `FieldInfo`, …) | `root.arenas.<x>s` (`RootArenas` in `ir/context.rs`): `alloc` = `new`, `[id]` = deref |
| method context | `ir::context::Ctx` (spec in `ir/context.rs`) |
| `toString` of a generic `T` / `dyn` value (`AttrList<T>`, `Utils.listToString`, `"" + obj`, log `{}`) | three tiers in `ir::context`: `JavaToStringNoCx` (`x.java_to_string_no_cx()`), `JavaToStringRoot` (`x.java_to_string_root(root)`), `JavaToString` (`x.java_to_string(cx)`); lower tiers lift automatically. Resolved question 11 |
| Java collection / map `toString` (`"[a, b]"`, `"{k=v, k=v}"`) | `java::fmt::collection_to_string(iter, f)` / `java::fmt::map_to_string(iter, fk, fv)`; never hand-rolled |
| attribute objects in `AttributeStorage` | `AttrRef<dyn ir::context::Attr>` (`to_attr_string_cx(cx)`; input-API attrs join via `input_attrs!` in `attribute_storage.rs`). Resolved question 17 |

## Calling convention

- Methods of **body- or unit-scope** classes (`TYPES.tsv` scope `body`, `body-value`, `unit`) and
  any method that touches a body or unit take `cx: &Ctx` / `cx: &mut Ctx` first. Instance methods
  of arena objects are associated functions taking the object's ID:
  `SsaVar::use_(cx, this: SsaVarId, arg: ArgId)`. Read the object via `cx.body().ssa_vars[this]`.
- Methods of **root-scope** classes that touch only root data take `root: &RootNode` /
  `&mut RootNode` (+ `this: ClassId` etc.). If they touch bodies/units, they take `cx`.
- **Value** classes use `&self` / `&mut self`, plus `cx` or `root` only if they read IR.
- Java `static` methods → free functions in the module, same parameter rules.
- Never hold a borrow of a body/arena object across a call; re-fetch by ID after it (Java callers
  observe later mutations through the same reference).

## Exceptions

- Java method declares `throws X` (checked) → returns `JResult<T>`; `throw` → `return Err(..)`.
- Unchecked (`RuntimeException` and subclasses incl. `JadxRuntimeException`, `Error`s) →
  `jthrow!(CLASS, "fmt", ..)` / `exceptions::throw(..)`: unwinds. Never `Result` for these.
- Rust panics stand in for NPE (`Option` unwrap / `expect("NPE…")`), IndexOutOfBounds (indexing),
  ClassCast (`expect("ClassCastException…")`), ArithmeticException (division by zero).
- `try { … } catch (A | B e) { … }` → `match java_try(|| { …; Ok(v) }) { Ok(v) => …,
  Err(e) if e.is_instance_of(&A) || e.is_instance_of(&B) => …, Err(e) => return e.rethrow() }`.
  Catch only where Java catches.
- jadx exception classes are `pub static X: ThrowableClass` in their own ported file
  (`JadxRuntimeException.java` → `JADX_RUNTIME_EXCEPTION` with `parent: Some(&RUNTIME_EXCEPTION)`).
- `getClass().getSimpleName()` → the literal Java simple name; for exceptions `e.class.simple_name()`.

## Object graph and ownership

Arenas + typed IDs in four scopes. `OWNERSHIP.tsv` gives every field its Rust type and scope.

- **Root** — `RootNode` owns Class/Method/Field/Package nodes, interned Class/Method/FieldInfo and
  classpath (`Clsp*`) objects. Never-null Java fields are not `Option`. `ClassNode.deepUnload`
  reloads into the same slots (`DIVERGENCES.md`).
- **Unit** — top-level class + inner/anonymous/lambda classes (Java's lock, unload and codegen
  unit): owns one `MethodBody` per method and the `CodeVar`s (shared across bodies in the unit:
  `CodeVar.ssaVars: JList<BodyRef<SsaVarId>>`). Units are checked out of `RootNode`; re-entry into
  another class goes through `Ctx::with_unit`; re-entering the same unit is an error.
- **MethodBody** — blocks, insns, args, SSA vars, regions, containers, loops, handlers, try blocks,
  `IfCondition` (`CondId`), `Compare` (`CompareId`), plus the `MethodNode` fields between
  `load()`/`unload()`. Has an `epoch` bumped on unload/reload. Arena allocation is storage only:
  adding an object to a Java list (e.g. `MethodNode.sVars` in `makeNewSVar`) stays an explicit push.
- **Detached** — data that crosses units or survives unload holds root IDs only:
  `MethodInlineAttr`/`FieldInitInsnAttr` hold an owned `ir::InsnTree` (resolved question 17f).
  Same-unit refs from pinned/class attributes into a body are `BodyRef`.

Attributes: `AttributeStorage { flags: EnumSet<AFlag>, attributes: IdentityMap<AttrTypeKey,
AttrRef<..>> }`. Attribute objects are `AttrRef` handles: `copyAttributesFrom` clones handles (Java
aliasing), unload drops handles (freed when unreferenced, like GC). `AttrTypeKey` covers both the
input-API `JadxAttrType` and core `AType` keys. An insn copied into a *different* body whose
attributes hold body IDs: `todo!("cross-body attr copy: <AType>")` and report it.

Identity and equality:
- Java `==` on an arena node → ID equality. One `ArgId` can sit in two parents' lists
  (`wrapInsnIntoArg`); `parentInsn` = last attached. Never free on remove.
- Java `==` on a non-arena object (value type, `ArgType`, attributes) → `Shared::ptr_eq` /
  `ArgType::same`. Such types are `Shared<..>` handles (`TYPES.tsv`); a Java method that returns
  `this` returns a clone of the handle, so callers can still compare identity.
- Java `equals` on an arena object → `fn java_equals(cx, a, b) -> bool` with Java's exact logic.
  Collections keyed by Java `equals`/`hashCode`/`compareTo` (e.g. `LinkedHashSet<SSAVar>`,
  `sVars.remove(var)`) use a `XKey` value struct holding the fields Java's equals/hashCode read
  (only if those fields never change while keyed; otherwise report it).
- `ArgType` is `Arc<ArgTypeData>`; singletons are shared statics; `GenericType.extendTypes` is a
  cell (mutated through aliases), excluded from the hash.

## Identity hash and class names

- **Class names are literals**, never `std::any::type_name`, `{:?}` or Rust paths. Java's binary
  name: package + `$`-joined nesting (`jadx.core.dex.attributes.nodes.EnumMapAttr$KeyValueMap`).
  Anonymous classes are numbered as javac does, in source order within the top-level class
  (`IJadxAttrType.create()` → `…IJadxAttrType$1`, `create(String)` → `…$2`); a lambda is
  `<Outer>$$Lambda` (Java's per-run `/0x…` suffix dropped: `DIVERGENCES.md`).
- **Erased values.** A trait whose `dyn`/generic values have `getClass()`, `getSimpleName()` or an
  un-overridden `toString()` read at some Java site takes `JavaObject` as a supertrait: today
  `IJadxAttribute` (hence `Attr`), `IDexTreeVisitor`, `IRegionIterativeVisitor`, `IZipEntry`,
  `IZipParser`, `java::io::InputStream`, `java::io::Closeable`, `JadxPlugin`, `ICodeWriter`,
  `ICodeCache`, `IResTableParserProvider`, `IResContainerFactory`. Every implementor writes its own
  `java_object!` line (orphan rule: in its own crate). A trait default that Java leaves as
  `Object.toString()` (`IJadxAttribute.toAttrString`) defaults to `object_to_string(self)`.
- **`getSimpleName()` is not `getName()`.** `AbstractVisitor.getName()` →
  `abstract_visitor::get_name(self)` = `JStr::from(self.java_simple_name())`. Sites printing
  `visitor.getClass().getSimpleName()` (DepthTraversal, ProcessClass) call `java_simple_name()`,
  never `get_name()` (`MethodVisitor`, `DecompilePassWrapper` override `getName`). Sites printing
  `getClass().getName()` (DepthRegionTraversal) call `java_class_name()`.
- **Identity hash of non-arena objects.** An `ObjectIdentity` field only on types whose identity
  hash Java actually reads (un-overridden `toString` reached, `hashCode` compared or printed):
  currently `FallbackZipEntry`, `FallbackZipParser`, `ZipContent`, `RootNode`, `DebugModAttr`,
  `EnumMapAttr$KeyValueMap`. `ObjectIdentity::new()` in the constructor; non-zero; `Clone` makes a
  fresh identity (Java `clone()`); ignored by derived `PartialEq`/`Hash`. Never derive an identity
  hash from an address. `AttrTypeKey` (Copy) keeps the `i32` from `ObjectIdentity::new().hash()`.
  `InMemoryUsageInfoCache`: `root.hashCode()` → `root.java_identity_hash()`.

## Java → Rust patterns

| Java | Rust |
|---|---|
| class hierarchy + `instanceof` (`InsnNode` → `IfNode`, `PhiInsn`…) | one struct with base fields + `kind: XKind` enum for subclass data; `instanceof`/cast → `match`/`if let` |
| interface with open impls (`IDexTreeVisitor`, `ICodeWriter`) | `trait` |
| interface as closed sum (`IContainer`, `IRegion`, `InsnArg` kinds) | `enum` (`TYPES.tsv` rust column) |
| `null` | `Option<T>`; no sentinels |
| a Java null check on a field the table says is never null | keep the branch's shape: `// JAVA: <condition> unreachable — OWNERSHIP.tsv <class>.<field> non-null`; never silently drop a branch |
| `int long short byte char boolean float double` | `i32 i64 i16 i8 u16 bool f32 f64` |
| arithmetic | `wrapping_*` everywhere Java can overflow (`+ - * / %`, `Math.abs`, shifts with masked count); `>>>` = unsigned shift of the same width |
| `Float.compare` / `Float.equals` / `Double.*` | ported exactly (−0.0 < 0.0, NaN greatest); never `==`/`partial_cmp` |
| `toString()` | `fn to_jstring(&self or (cx, this)) -> JStr` with Java's exact text (it reaches output and comments); it takes `cx` if it renders other objects. `Display` only for root-free leaf types, delegating to `to_jstring`. Never format with `{:?}` into any string |
| `equals` / `hashCode` / `compareTo` | `PartialEq`+`Eq` / `JavaHash` / `Ord` with Java's logic for value types; `java_equals(cx, ..)` for arena types |
| `Collections.sort` / `List.sort` | stable `sort_by`; never `sort_unstable*` |
| `HashMap/HashSet` keyed by identity/enum hash and iterated into output | Java's order varies per run: `// JAVA-NONDET:` + `DIVERGENCES.md` entry |
| `Set.of` / `Map.of` (randomized per JVM) | lookup-only → plain set; iterated → `JAVA-NONDET` |
| `.distinct()` | keep first occurrence by Java `equals` |
| streams | iterators, same order of evaluation and short-circuiting |
| `ListIterator` / index loop with `remove(i)` | explicit index cursor on the live list, re-reading length every step |
| getter returning an internal list (live view) | return `&[T]` / `&JList<T>`; callers that mutate the owner meanwhile re-read it |
| caller-supplied list stored by reference (`new AttrList(type, list)`) | take ownership; if any caller relies on the aliasing, use `Shared<JList<T>>` |
| `static {}` initializer / static final constant | `const` if const-evaluable; else `pub static X: LazyLock<T>`; if `T` contains `Shared<dyn ..>` (not `Sync`) → `thread_local!` + accessor (resolved question 16). Checks that throw run at first use with Java's message |
| static mutable state | process-wide static, never a `RootNode` field (resolved question 16) |
| `synchronized` | drop (single-threaded); keep a `// JAVA: synchronized(<obj>)` comment |
| `StackOverflowError` catches | port Java's explicit depth limits; large-stack threads; never emulate the JVM depth |
| stack traces in output | first line `<fqcn>: <message>` exact; frames in one fixed form (`DIVERGENCES.md`) |
| `log.warn/debug(...)` | `tracing::warn!/debug!` with the same text ("External libraries") |
| branch guarded by a compile-time `false` constant (`Consts.DEBUG*`, class-local `static final boolean DEBUG = false`) | keep the `if`; body `// JAVA: <stmt>` + `unreachable!("DEBUG-only (<flag> = false): <File>.java:<line>")`; adds no parameters, not a `todo!` (resolved question 11) |

## Rules

- Keep names, member order, control flow, branch order, evaluation order and string literals.
  Don't skip branches, merge functions or "simplify".
- Unportable now → `todo!("<JavaFile>.java:<line>: <reason>")`. Never a guessed stub or a guessed
  API of another file: use the tables, this guide, and the Java source of the other type.
- Never copy saved Java jadx output into code; never special-case test inputs.
- If a workaround needs a paragraph of justification, the code is wrong.
- Git: commit only the files you changed, by path. No `git stash`, `reset`, `checkout`, `clean`,
  `rebase`.
- Cargo (phases 4–5 only): `CARGO_BUILD_JOBS=2 TMPDIR=$PWD/target/tmp`.

## Tables

Generated by `tools/ownership/run.sh` (JavaParser) — fix a rule or add a reasoned row to
`tools/ownership/overrides.tsv` and regenerate; never hand-edit:
- `OWNERSHIP.tsv` — every instance field: Rust type, scope, nullability reason, concrete Java
  collection, flags (`SORTED_NEEDS_JAVA_CMP`, `HASH_KEY_*IDENTITY*`, `ITERATED_JAVA_NONDET`,
  `OBJECT_TYPE` → make an enum of the stored types).
- `TYPES.tsv` — every class: scope, Rust type, effective equality across subtypes, implementors.
- `OVERLOADS.tsv` — Rust name of every overloaded Java method/constructor.

## Resolved questions (v2.1–v2.3)

Cluster 1 left `todo!`s for these; they are decided, not open:

1. **Calling another file is not guessing.** A member of another Java type — ported yet or not —
   is called by the name and signature this guide derives: snake_case (or `OVERLOADS.tsv`), the
   calling convention above, field types from `OWNERSHIP.tsv`, Rust type from `TYPES.tsv`.
   `root.get_info_storage()`, `MethodNode::get_arg_types(cx, mth)`, `ErrorsCounter::format_msg(..)`
   are all derivable. A Java getter whose result the caller mutates has a `_mut` twin
   (`get_info_storage_mut(&mut self)`). `todo!` only when the type itself isn't in `TYPES.tsv`.
2. **Subclass kinds.** A base class with subclasses is one struct with `kind: <Base>Kind`; variants
   are the subclass simple names (`InsnNodeKind::PhiInsn(PhiData)`), plus `<Base>Kind::<Base>` if
   the base is instantiable. `x instanceof PhiInsn` → `matches!(cx.body().insns[x].kind,
   InsnNodeKind::PhiInsn(..))`; `(PhiInsn) x` → the same `match`, other arms
   `panic!("ClassCastException: …")`. The ID stays the same (`InsnId`).
3. **Null that Java never passes.** `@NotNull` parameters and fields the table marks non-null are
   not `Option`, even if some hypothetical caller *could* pass null. Only a null that real Java
   code produces needs `Option` — then add an `overrides.tsv` row with the Java site and regenerate.
4. **`equals(Object o)`** on an arena type → `fn java_equals(cx, this: XId, o: <type callers
   pass>) -> bool`: for an `InsnArg` subclass that is `ArgId`, and the `instanceof` becomes a kind
   check. `Option<..>` only if a caller passes null. Value types: `PartialEq` as before.
5. **Subclass mechanics** (applies to rule 2 and to value types). The base struct has
   `pub(crate) kind: <Base>Kind` and `pub(crate) fn new_kind(kind, <base ctor params>) -> Base`
   (Java's `super(..)`). The **subclass file** holds the subclass constructor (`Sub::new(..) -> Base`,
   or the arena ID for arena types) and the bodies of its overrides as associated functions taking
   the base (`EmptyAttrStorage::contains(this: &AttributeStorage, ..)`). The **base file**'s method
   matches on the kind and delegates to the subclass function — an override body exists in exactly
   one place. A static singleton (`EmptyAttrStorage.INSTANCE`) on a value type → `pub fn instance()
   -> Base` returning a fresh value of that kind; `x == INSTANCE` → kind check. Valid because Java
   never mutates through the singleton (`AttrNode.initStorage` replaces it first).
6. **Lists returned by getters.** Internal list or `Collections.emptyList()` → `&[T]` (`&[]` for
   empty). A list living inside a `Shared` object (`AttrList` in attributes) → return the handle
   (`Option<AttrRef<AttrList<T>>>`, `None` for Java's empty list), never a snapshot; callers read via
   `get()` and don't hold the guard across calls. A new immutable list the caller stores or may
   mutate → `JList::empty_list()` / `singleton_list(e)`.
7. **Static init cycles** are ported in the order Java actually runs them. `ArgType` ↔
   `PrimitiveType`: `ArgType` always initializes first (the reverse order throws in
   `ArgType.UNKNOWN`), so `PrimitiveType.OBJECT/ARRAY.boxType` are null → `Option<ArgType>`
   (`OWNERSHIP.tsv` override). Statics → `LazyLock`, which must not re-enter itself.

8. **Enum implicit members.** Every Java enum implements `java::util::JavaEnum` (`VALUES` in
   declaration order, `ordinal()`); `values()` → `E::VALUES`, `ordinal()` → `e.ordinal()` (cast
   `as i32` where Java uses the int), `name()` → `fn name(self) -> &'static str` (the constant's
   Java name). No inherent duplicates of `VALUES`/`ordinal`. Constant fields → `match` accessors;
   non-`const` field values (e.g. an `ArgType`) → a `LazyLock` table indexed by ordinal.
9. **Handles the tables leave implicit.** `AttrTypeKey` (Rust type of `IJadxAttrType` /
   `JadxAttrType` / `AType`) is defined in `i_jadx_attr_type.rs` as
   `#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)] pub struct AttrTypeKey(u32)` with
   `pub fn new() -> AttrTypeKey` (fresh id from a global `AtomicU32`); each Java constant is a
   `LazyLock<AttrTypeKey>` static; `==` is identity. An interface with `identity` equality and an
   empty Rust column in `TYPES.tsv` (`IAnnotation`, …) is `Shared<dyn I>`.
10. **Unchecked generic casts** (`(T) map.get(key)` under erasure) →
    `downcast::<T>(..).expect("ClassCastException: …")`; panicking at the cast instead of at Java's
    later use is accepted (jadx never relies on heap pollution).
11. **toString tiers.** A type with a Java `toString` implements exactly one tier, the lowest its
    `to_jstring` needs; blanket impls lift NoCx → Root → Cx, so never implement two.
    - Reads only `self` → `java_to_string_no_cx!(T);`. Also covers `JStr`, the primitives,
      `JavaBoxed` (shared core), `ArgType`, and every enum (`to_jstring` = `name()` unless Java
      overrides it).
    - Reads root arenas only (`*Node`, `*Info`, `CodeNodeRef`, `NodeDeclareRef`, `VarRef`, …) →
      `java_to_string_root!(T);` next to `fn to_jstring(&self, root: &RootNode)`. Root IDs implement
      it by hand (`impl JavaToStringRoot for ClassId { … ClassNode::to_jstring(root, *self) }`).
    - Reads a body or unit → `impl JavaToString for T`. Generic wrappers (`AttrList<T>`, `Pair<T>`)
      implement this tier with `T: JavaToString`; `Shared<T>` forwards to `T`.
    - Call sites use the tier they have: with only `root` (or nothing), call the `_function`
      overload with the element's tier method
      (`utils::list_to_string_iterable_function(it, |t| t.java_to_string_no_cx())`).
    - An interface stringified anywhere takes the tier covering all implementors as a supertrait
      (`ITypeConstraint: JavaToString`, `ICodeAnnotation: JavaToStringRoot`, `IJadxEvent:
      JavaToStringRoot`). Ref-enum interfaces (`Container`, `BlockRef`, `CodeNodeRef`) implement it
      in the interface's file by matching on the variant. Exception: `ITypeBound` has no supertrait;
      its implementors' `toString()` call `getType()` (`&mut Ctx`: lazy root caches), so the trait
      carries `java_to_string_cx(&self, cx: &mut Ctx)` and `TypeBoundKey`/`TypeInfo` render with
      `&mut Ctx`.
    - Stringifying is data access: a method that renders takes the context its tier needs
      (`CodeMetadataStorage::to_jstring(&self, root)`, `IJadxEvents::send(&self, root, event)`).
    - Exception: compile-time-`false` debug branches (pattern table). `DEBUG_EVENTS`
      (`Jadx.isDevVersion()`) is a runtime value and does not qualify.
    - `IJadxAttribute.toAttrString` stays cx-free (rule 17a). A detached `InsnTree` renders with
      `InsnTree::to_jstring(&self, cx)` (Java's `InsnNode.toString()` over a scratch body,
      28 l).
12. **Multi-level subclasses with per-level fields** (`IfNode → GotoNode → TargetInsnNode →
    InsnNode`, `InvokeCustomNode → InvokeNode → BaseInvokeNode`, `LoopRegion → ConditionRegion →
    AbstractRegion`). Extends rules 2 and 5; the `<Base>Kind` enum stays flat.
    - **Data.** A field-bearing intermediate `C` is `pub struct C { <own fields> }` in its file.
      Each subclass payload embeds its nearest field-bearing ancestor as its **first field**, named
      snake_case (`goto_node: GotoNode`, `invoke_node: InvokeNode`), nesting as Java's chain does.
      Fieldless intermediates stay `pub struct C;` and are skipped. Abstract classes get no
      variant; concrete intermediates do (`InsnNodeKind::GotoNode(GotoNode)`).
    - **Cast / instanceof.** A class with subclasses defines `pub fn instance_of(kind: &<Base>Kind)
      -> bool` (itself + all descendants) and `pub(crate) fn data(cx, this) -> &C` / `data_mut`
      (Java `(C) x`: returns the embedded part; other variants `panic!("ClassCastException: …")`).
      Other files use `C::instance_of(..)`, never a hand-written variant list. Leaves keep
      `matches!`.
    - **Constructors.** The base's constructor is always `new_kind` (`InsnArg::new_kind`, never
      `InsnArg::new`). A field-bearing class with subclasses ports each constructor as
      `pub(crate) fn new_kind<_sfx>(make_kind: impl FnOnce(C) -> <Base>Kind, <params>) -> <Base>`
      (`_sfx` from `OVERLOADS.tsv`); if its chain touches `this` beyond field stores (`addArg`), it
      takes `cx`, allocates and returns the ID. `C::new<_sfx>(cx, ..)` = `new_kind<_sfx>(Kind::C,
      ..)` + alloc. Subclass ctor = `Parent::new_kind<_sfx>(|p| Kind::Sub(Sub { parent_field: p,
      .. }), <Java super(..) args>)`, alloc, rest of its body. A parent ctor calling a method a
      subclass overrides that reads subclass fields → `todo!` + report.
    - **Virtual methods.** In a class with subclasses `C::m` is the entry point: an exhaustive
      `match` (no `_` arm) sends each variant whose nearest override lies below `C` to it; the rest
      run `C`'s body, inline or as `C::m_base` when a subclass calls `super.m`. `super.m(..)` →
      `P::m_base` of the nearest ancestor with a body. Calling `S::m` for Java static type `S`
      always gives Java's dispatch.
13. **Self references** (`this` as a handle, `new X(this)`, re-entry). In this order:
    a. A `Shared` object that passes `this` on (stores it elsewhere, registers itself) has
       `this_ref: WeakShared<Self>` (`// JAVA: this`), built with `Shared::new_cyclic`; `this` →
       `self.this_ref.upgrade()` (`.upcast(|a| a as _)` for an interface view). Lock-free, so fine
       under its own guard. Never store a strong `Shared<Self>` (Arc cycle).
    b. A back-reference created in an owner's constructor (`new JadxPluginsData(decompiler,
       this)`): the owner is built with `new_cyclic`, the child's field is `WeakShared<Owner>`,
       upgraded on each use. Inside the closure the weak handle may be stored, never upgraded
       (that is Java reading an unconstructed object → NPE panic). Holders of the owner hold
       `Shared<Owner>` (`overrides.tsv` row if the table says by value).
    c. An arena/value object whose `final` field is initialized from an expression receiving
       `this` (`this.region = new Region(this)`): the field is `Option<T>`, `None` until Java's
       assignment line (`overrides.tsv` row citing it). Allocate `this`, evaluate, assign. Getters
       `.expect("NPE: <Class>.<field> read during construction")`.
    d. A field of `this` that takes `this` (`codeData.decode(this)`): clone the field's handle out
       first, then pass `self`.
    e. Re-entry through an alias: write through `get()`, read through `get_ref()`. An interface
       Java re-enters while its own method is on the stack (`ITypeUpdateCallback`,
       `IMethodData.disassembleMethod` → `printMethod(this)`) takes `&self`, keeps state in
       `Cell`/`RefCell`, and is called through `get_ref()`. Code under X's exclusive guard that
       needs X again receives the borrowed `self` as a parameter next to the handle
       (`ZipContent::new(zip_parser, zip_parser_now: &dyn IZipParser, entries)`), never a second
       `get`.
    f. `downcast` / `is` never lock: allowed while that object's guard is held.
    g. A getter returning a `Shared` field returns a clone of the handle upcast to the declared
       type, never `&dyn` (`fn get_pass(&self) -> Shared<dyn JadxPass>`).
    h. An object any Java callee stores (field or collection) is `Shared` from its `new`; `&mut dyn
       X` parameters only for objects no callee keeps (`ICodeReader::visit_instructions(&mut self,
       &mut dyn FnMut(&Shared<dyn InsnData>))`: one reused `Shared<DexInsnData>`, mutated through
       short `get()` guards, passed with no guard held).
14. **A Java null meeting a non-null Rust type.** Decide from the Java at the site:
    a. *Null only in the static type* (Java invariants make it non-null here: `RegisterArg.getType()`
       falls back to `UNKNOWN`) → `v.expect("NPE: <File>.java:<line>: <expr>")`. No table change.
    b. *Real null, only dereferenced* (a reachable Java path stores null — anything a DEX input can
       trigger counts — but every reader dereferences it or it is overwritten first) → field
       `Option<T>` via an `overrides.tsv` row citing the site; the setter takes `Option<T>`, the
       getter keeps its non-null signature and unwraps (`expect("NPE: BlockNode.doms")`).
       (`BlockNode.doms`, `ConstStringNode.str`.)
    c. *Real null, observed* (branched on, compared, rendered as `"null"`, used as a key, passed
       on) → `Option<T>` end to end: field (overrides row), getter, every signature it flows
       through, trait methods included (`ILocalVar::get_name/get_type -> Option<&JStr>`,
       `IAliasProvider::for_* -> Option<JStr>`, `RegDebugInfoAttr.name`, `JadxAnnotation.visibility`
       compared as `== Some(..)`). Render with `append_nullable`. A collection with a Java null key
       holds `Option<K>` (`JavaHash` for `None` = 0).
    A method returns `Option` iff it is `@Nullable`, has a reachable `return null`, or returns a
    case-b/c value unchanged; an interface/abstract method iff any implementor does or any caller
    null-checks it. Parameters: rule 3. Never a sentinel for null; never drop the null branch.
15. **Getter returning a live list or a fresh copy by subclass** (`IRegion.getSubBlocks`). The
    `_mut` twin returns `java::list::ListMut<'_, T>`: `Live(&mut Vec<T>)` where Java returns the
    field, `Fresh(Vec<T>)` for `new ArrayList` (mutations dropped with the temporary),
    `Unmodifiable(Vec<T>)` for `Collections.unmodifiableList` (every mutator throws UOE, even a
    no-op). JList-named mutators; reads via `Deref<Target = [T]>`. Hold it for one statement.
16. **Statics.**
    - A constant holding `Shared<dyn ..>` (incl. interface constants, `ICodeMetadata.EMPTY`) →
      `thread_local!` in that type's file + accessor named the lower-snake constant (`_const`
      suffix on a clash): `m.ptr_eq(&i_code_metadata::empty())`. `Sync` constants (incl.
      `Shared<Concrete>` with `Send + Sync` contents, `ArgType`) stay `LazyLock`.
    - Mutable static → process-wide (Java shares it across decompilers, never resets it):
      `static S_ERR_COUNTER: AtomicI32` (`x++` → `fetch_add(1, Relaxed)`); objects →
      `Mutex<T>` / `LazyLock<Mutex<T>>`, or `thread_local! { RefCell<T> }` if not `Send`.
    - Each static initializes on its own first use; Java's whole-class textual order matters only
      for side-effecting initializers that reach output → `DIVERGENCES.md`. Cycles: rule 7.
    - Reflection (`getAnnotation`, field reflection, JCommander) goes through "External
      libraries"; anything else reflective stays `todo!`.
17. **Attribute plumbing.**
    a. *Traits.* `IJadxAttribute: JavaObject + Any` (input-api): `get_attr_type`, `keep_loaded`,
       cx-free `to_attr_string` (default `object_to_string(self)`, Java's default). `ir::context::
       Attr: IJadxAttribute + Any + Send` has one required method, `to_attr_string_cx(&self, cx)`
       (Java `toAttrString()`, default body `toString()`). Core attribute classes implement
       `IJadxAttribute` with `get_attr_type` (+ `keep_loaded` for `PinnedAttribute`) only, never
       `to_attr_string`; their text goes in `impl Attr`. Input-API attributes implement
       `to_attr_string` (= `to_jstring`) in their crate; core joins them via the single
       `input_attrs!` list in `attribute_storage.rs`. Arena implementors (`MethodNode`,
       `ClspMethod`) use `to_attr_string(cx, this)`. A class with neither `toString` nor
       `toAttrString` (`DebugModAttr`) renders `Object.toString` (`// JAVA-NONDET`).
    b. *Types.* In jadx-core every attribute handle is `AttrRef<dyn Attr>` (TYPES.tsv
       `AttrRef<IJadxAttribute>` reads as this); `dyn IJadxAttribute` only in input-api, dex-input
       and the bridge. Typed → dyn: `x.upcast(|a| a as _)`.
    c. *Bridge.* `addAttrs(data.getAttributes())` →
       `add_attrs(&attribute_storage::from_input_attrs(data.get_attributes()))`: same allocation
       re-viewed as `dyn Attr` (`ptr_eq` holds, `get::<AnnotationsAttr>` downcasts).
    d. *Bounds* (identical in `IAttributeNode`, `AttrNode`, `forward_attribute_node!`,
       `AttributeStorage`): `get<T: Attr>(&self, &AttrTypeKey) -> Option<AttrRef<T>>`; list
       attributes `T: JavaToString + 'static` (never `where AttrList<T>: Attr`);
       `copy_attribute_from` / `rewrite_attribute_from` take no `T` and use
       `AttributeStorage::get_dyn(&self, &AttrTypeKey) -> Option<AttrRef<dyn Attr>>`; add/remove
       take `AttrRef<dyn Attr>` / `&AttrRef<dyn Attr>`.
    e. *AttrList.* `AttrList<T> { type_: AttrTypeKey, list: JList<T> }`. Read every `Vec<T>` that
       `OWNERSHIP.tsv` prints for a `java.util.List` field as `JList<T>` (generator fix pending).
       Elements that are attribute objects (`TRY_BLOCKS_LIST`, `EDGE_INSN`, `SPECIAL_EDGE`) are
       `AttrRef<X>`.
    f. *Detached insns.* `ir::InsnTree` is a deep copy of one insn with its args and wrapped insns
       (tree-local IDs). At the storing site (`new FieldInitInsnAttr(mth, insn)`,
       `markForInline`) → `InsnTree::copy_from(cx, insn)`. Plain reads of the root insn →
       `tree.root_insn()`. Every other call (codegen, `visitInsns`, `copyWithoutResult()`) → `let
       id = tree.copy_into(cx);` then the ordinary function on `id`. `copy_into` copies kind,
       flags, attribute handles, lines, offset; registers no SSA uses; keeps SSA-var IDs only when
       `cx.mth == tree.src_mth` and the epoch matches, else `todo!("cross-body attr copy:
       InsnTree sVar")`. A site that mutates the stored insn and reads it later → `todo!` + report.
    g. *Arena nodes as attribute values.* Only `AType.METHOD_DETAILS`: stored as
       `MethodDetailsAttr(MethodDetails)` (in `i_method_details.rs`); `n.addAttr(md)` →
       `n.add_attr_i_jadx_attribute(md.into_attr(&mut *cx.root))` (`Mth` / `Clsp` reuse the
       method's one attribute object from a root column, 26 B4); read →
       `n.get::<MethodDetailsAttr>(&a_type::METHOD_DETAILS).map(|a| a.get_ref().0.clone())`;
       `instanceof MethodNode` → `matches!(d, Some(MethodDetails::Mth(_)))`. Any other ID/ref-enum
       stored as an attribute: `<Iface>Attr(<RefEnum>)` in the interface's file.
18. **Pass/visitor re-entry.** Java re-enters pass objects while they are visiting: InlineMethods →
    `ProcessClass.forceProcess(other)` runs the whole pass list (InlineMethods included) on another
    class; MarkFinallyVisitor → `undoFinallyVisitor` → `processMethodUntilVisitor` reloads the
    current method and re-runs the passes before it; a plugin decompile pass may do either. Rust
    re-enters exactly like Java — no postponing, no fresh instances, no name caches:
    a. *Trait shape.* `IDexTreeVisitor::visit_class_node` / `visit_method_node` and
       `JadxDecompilePass::visit_class_node` / `visit_method_node` take `&self`; `get_name` takes
       `&self`. This replaces the `&mut self` ("a Java implementation may mutate its own state")
       doc on `jadx_decompile_pass.rs`: plugin state written in visits or listeners follows (c).
       `init(&mut self, root)` stays exclusive. Invariant: init runs only while no guard on that
       pass is held and never from inside a visit of that pass. It is *not* "before any visit":
       `runPreDecompileStage` inits pass N after passes 1..N-1 visited every class;
       `restartVisitors` re-runs it (every init again) after visits; `mergePasses` /
       `resetPasses` + `initPasses` re-init; `forceGenerateCodeForMode` inits fresh mode instances
       while the caller's `cx` holds a unit. So init may run more than once, interleaved with
       other passes' visits. A repeated init does exactly what the Java init does: it resets a
       visit-time cell only if the Java init assigns that field (`NonFinalResIdsVisitor` does not
       reset `nonFinalResIdsFlagRequired`: field initializer only), and it registers one more
       code-data listener per call, as Java does (`AttachCommentsVisitor`, `CodeRenameVisitor`);
       every listener writes the same `Shared` cell. MethodGen's fallback passes
       (`Jadx.getFallbackPassesList()`) are visited without init: Java fields set in init stay
       null there (a Rust "not ported, use `cx.root`" field hides that NPE; keep it hidden, no
       DIVERGENCES row needed). No `reentrant_instance`-style hooks.
    b. *Invocation.* Every visit goes through `pass.get_ref()` (shared, nestable):
       `depth_traversal::visit_*(&*pass.get_ref(), cx, ..)` in `ProcessClass::process`,
       `processMethodToVisitor`, `RootNode::runPreDecompileStage(ForClass)`, MethodGen's fallback
       reload. Wrappers forward the same way (`DecompilePassWrapper` → `decompile_pass.get_ref()`;
       `getName()` → `get_info().get_ref().get_name()`). `pass.get()` only for `init`. Names and
       `toString()` of passes are read through `get_ref()` at the point Java reads them (no cache).
    c. *State.* A field Java writes during a visit, or from a callback that can fire during one, is
       an interior cell scoped like the Java field (one per visitor object, shared by all nested
       runs). Cells must be `Sync`-capable (Decisions 1; Java shares pass objects across
       decompile threads and the GUI thread): scalar → `AtomicBool` / `AtomicI32` / ...
       (`Ordering::Relaxed`), any other value → `Shared<T>`. No `Cell` / `RefCell` in a pass
       struct. Guards on such a cell are taken for one read/write and dropped before any call
       that can process a class or method (`forceProcess`, `processMethodUntilVisitor`, plugin
       callbacks). Fields written only in the constructor or `init` stay plain fields. Java
       `RootNode root` fields set in `init` are not ported (`cx.root`).
       Stateful during visits (complete list, jadx @ pinned commit):
       - `NonFinalResIdsVisitor.nonFinalResIdsFlagRequired` → `AtomicBool`.
       - `AttachCommentsVisitor.clsCommentsMap`, `CodeRenameVisitor.clsRenamesMap` (rewritten by the
         code-data update listener) → `Shared<Option<Map>>`; visit reads through a short
         `get_ref()`, returning a clone of the class's list.
       - `CodeMappingsPass.clsRenamesMap` (plugin `jadx-rename-mappings`, a `JadxDecompilePass`;
         not yet ported) → `Shared<Option<Map>>`, same pattern as `CodeRenameVisitor` (listener
         `updateMappingsMap` writes, `visit(ClassNode)` reads; its `this::visit` recursion over
         inner classes is a plain `self.visit_class_node(..)` call on `&self`).
       - `DecompilePassWrapper.decompilePass` (plugin object; any plugin state is the plugin's
         cells) → `Shared<dyn JadxDecompilePass>` read via `get_ref()`.
       Init-only (plain fields, read in visits): `AttachMethodDetails.methodUtils`,
       `DeboxingVisitor.valueOfMths`, `EnumVisitor.enumValueOfMth/cloneMth`,
       `FixAccessModifiers.visibilityUtils/respectAccessModifiers`,
       `NonFinalResIdsVisitor.gradleInfoStorage`, `ProcessAnonymous.inlineAnonymousClasses`,
       `ProcessKotlinInternals.kotlinIntrinsicsCls/kotlinVarNameSourceMethods/hideInsns`,
       `ProcessMethodsForInline.inlineMethods`, `ShadowFieldVisitor.fixInfoMap`,
       `SimplifyVisitor.stringGetBytesMth`, `TypeInferenceVisitor.typeUpdate`,
       `FixTypesVisitor.typeUpdate/resolvers/typeInference` (`TypeUpdate` methods are `&self`).
       Constructor-final: `DotGraphVisitor`, `MethodVisitor` (`Box<dyn Fn>`, not `FnMut`),
       `DebugChecksPass`, `DumpRawVisitor`/`DumpRawFilterVisitor`, `PreparePassWrapper`. Every
       other pass is a unit struct.
       *Passing `this` to a region traversal.* `IRegionVisitor` / `IRegionIterativeVisitor` take
       `&mut self`. A pass that hands `this` to `DepthRegionTraversal` implements the region trait
       for `&Self` (state stays in the pass's cells) and passes `&mut &*self`, as
       `NonFinalResIdsVisitor` does (`impl IRegionIterativeVisitor for &NonFinalResIdsVisitor`).
       A fresh instance is allowed only for unit-struct passes (`SwitchOverStringVisitor`,
       `LoopRegionVisitor` today); never clone a stateful pass or build a new one for this.
    d. *Other guards on the path.* Nothing holds a `Shared` guard of `RootNode`-level objects
       (args, pass list, `TypeUpdate`) across a `visit_*` call; the pass list is cloned out of
       `root.getProcessClasses()` (handle snapshot) before running. The (c) guard rule also covers
       node attributes: attribute objects are `Shared` handles (`AttrRef`, Decisions 2), and a
       nested run can write the same attribute object (attributes on another class, on the top
       class, `keep_loaded` attributes that survive `unload`). No `AttrRef` guard (`get_ref()` or
       `get()`) on a class, method, field or root `AttributeStorage` attribute is held across a
       call that can process a class or method: read/copy what you need, drop the guard, then
       call. Only plain arena fields of class/method nodes need no guard.
    e. *Units.* `synchronized (cls.getClassInfo())` = `with_class_unit`: same unit → run on `cx`
       (a nested `process()` of a `PROCESS_STARTED` class is a no-op, as in Java); other unit →
       `Ctx::with_unit` parks the current unit (current method body included) and restores it on
       return or unwind, so A → B → A works. A visitor reading another class's method body
       (InlineMethods → `MarkMethodsForInline.process(callMth)`) runs that read on the callee's
       unit (`with_class_unit`), never `cx.body_of` of a method outside `cx.unit`.
    f. *Undo-finally reload.* `processMethodToVisitor` unloads/reloads `mth` in place
       (`unit.bodies[mth]` replaced, new epoch). The visitor that triggered it holds no body IDs
       across the call (MarkFinallyVisitor only adds a warn comment afterwards); DepthTraversal
       continues with the next method from its snapshot, as Java does.
    g. *Conflicts are port bugs, never Java exceptions.* A `re-entrant Shared access …` panic or a
       std `already borrowed` / `already mutably borrowed` (`BorrowError` / `BorrowMutError`)
       panic means a rule above was broken. It must not reach a Java catch block: otherwise
       `java_try` → `from_panic` makes it a `RUNTIME_EXCEPTION`, and DepthTraversal,
       `InlineMethods.processInvokeInsn`, `DecompilePassWrapper`, `ProcessClass.process` and
       MarkFinallyVisitor (which catches `Throwable` and then undoes/reloads) turn it into an
       ordinary-looking JADX error. `java_try` re-raises these panics with
       `std::panic::resume_unwind(payload)` before `from_panic` runs (mapping them to a
       `java.lang.Error` subclass is not enough: MarkFinallyVisitor's `catch (Throwable)` would
       still swallow it). The panic then crashes the run, so the test bridge catches broken guard
       discipline.
19. **Plugins and Kotlin sources.** The jadx-cli runtime plugins are ported like jadx-dex-input:
    crate `crates/<plugin dir name>` (jadx-java-input, jadx-xapk-input, jadx-apkm-input,
    jadx-apks-input, jadx-kotlin-metadata, jadx-kotlin-source-debug-extension,
    jadx-rename-mappings, jadx-aab-input), Rust path =
    package path minus `jadx/` (`jadx/plugins/kotlin/smap/model/SMAP.kt` →
    `crates/jadx-kotlin-source-debug-extension/src/plugins/kotlin/smap/model/smap.rs`, reached as
    `jadx_kotlin_source_debug_extension::plugins::kotlin::smap::model::smap::SMAP`). `lib.rs` has
    `register_services()` registering the plugin with `ServiceLoader::<dyn JadxPlugin>` exactly as
    jadx-dex-input's (Prep left the body commented out; the porter of `<X>InputPlugin` /
    `<X>Plugin` enables it). Binaries call each crate's `register_services()` once.
    The Java plugins (java-input, xapk-input, rename-mappings, aab-input) have `TYPES.tsv` /
    `OWNERSHIP.tsv` / `OVERLOADS.tsv` rows (OwnershipGen `MODULES`; the rename-mappings/aab-input
    rows were added to the existing tables without regenerating the hand-tuned rows: new rows
    appended, only the `implementors` cells of the 10 touched interface rows updated). The Kotlin files have none (JavaParser can't
    read Kotlin): decide types from the Kotlin declaration itself with the rules below — the
    declared nullability (`T?`) is the table's `nullable` column, `val` = final.

    a. *Files.* One `.kt` file → one Rust file (row in `port-map.tsv`), even with several
       top-level classes (`KotlinRenameResults.kt`, `SMAP.kt`). Top-level `fun` / `val` /
       `const val` → module-level `pub fn` / static / const. File-private (`private fun` at top
       level) → private fn.
    b. *Classes.* Primary constructor `class X(private val a: A, val b: B)` → struct fields in
       parameter order, then body properties in declaration order; one constructor → `new`.
       Property initializers and `init {}` blocks run in textual order inside `new` (Kotlin
       semantics; `ToStringParser`'s `init` reads `list` which is declared above it). Kotlin
       properties are accessed through their JVM accessors outside the file: `val name` →
       `get_name()`, `val isX: Boolean` → `is_x()`, `var` adds `set_<name>()` (`isX` → `set_x()`);
       `private set` → setter not `pub`. Inside the declaring file use the field directly.
    c. *`object X` / `companion object`.* `object` → module-level free functions and statics
       (`KotlinMetadataUtils.getAlias(cls)` → `kotlin_metadata_utils::get_alias(..)`); a unit
       struct only when the object is used as a value or implements an interface. Companion
       functions and primitive constants → associated items of the outer struct
       (`impl KotlinMetadataPlugin { pub fn .. }`, `pub const N: i32`). Rust has no associated
       statics, so a companion `const val S = "..."` (String) follows the Java `static final
       String` pattern of the port as a **module-level** `pub static S: LazyLock<JStr>` of the
       declaring file (exactly like jadx-dex-input's `PLUGIN_ID`; callers write
       `kotlin_metadata_plugin::PLUGIN_ID`, not `KotlinMetadataPlugin::PLUGIN_ID`).
       String templates in a `const val` (`"$PLUGIN_ID.fields"`) are built in the
       `LazyLock`. `@JvmStatic` changes nothing.
    d. *`data class`.* Struct + Kotlin's generated members by need: `equals` / `hashCode` over
       the primary-constructor properties in order (`PartialEq`/`Eq`; `JavaHash` = Kotlin's
       `31 * h + component.hashCode()` fold, starting from the first component's hash, nullable
       components hash 0). Components whose Java `equals` is info-based (TYPES.tsv equality
       `java`): `ClassNode` compares `clsInfo` (ClassNode.java:1000), `FieldNode` `fieldInfo`
       (FieldNode.java:148), `MethodNode` `mthInfo` (MethodNode.java:788). The root keeps one
       node per info, so the arena ID (`ClassId` / `FieldId` / `MethodId`) compare stands in for
       that `equals` (and their `hashCode` = the info's hash, through the node's `JavaHash`
       when a hash is folded). `RegisterArg.equals` compares `regNum` plus
       `Objects.equals(sVar)` (RegisterArg.java:206): an `ArgId` / handle derive or `ptr_eq`
       does **not** match it — compare through the ported `RegisterArg` `equals` (regNum + SSA
       var) and hash with its `hashCode` (`regNum`). `toString` = `X(a=1, b=null)` (only if it reaches
       a string). `var` components (`ApkmManifest.apkmVersion`) are mutable fields; `copy` /
       `componentN` → struct update / destructuring (`let MethodRename { mth, alias } = r;`).
       A data class read by Gson (`ApkmManifest`) implements `Reflect` + `Default` with the
       Kotlin default values (`apkmVersion = -1`), `@SerializedName` as in the Java DTOs.
    e. *Nulls.* `T?` → `Option<T>`; `?.` → `map` / `and_then`; `?:` → `unwrap_or` /
       `let Some(x) = .. else { return .. }` (right side evaluated only on `None`); `!!` →
       `.expect("NPE: <expr>")`; `requireNotNull(x) { msg }` / `require(c) { msg }` →
       `ILLEGAL_ARGUMENT_EXCEPTION` with `msg` (default message `"Required value was null."`);
       `checkNotNull` / `check` / `error(msg)` → `ILLEGAL_STATE_EXCEPTION`. Platform types (Java
       API results seen from Kotlin) follow the Rust signature of the Java API: `Option` there →
       Kotlin's null branch is live; non-null there → resolved question 14.
    f. *Casts.* `x is T` → `matches!` / `is::<T>()`; `x as? T` → `Option` (`if let`); `x as T`
       failing → `expect("ClassCastException…")`; smart casts → the `if let` binding.
    g. *`when`.* → `match` when every branch is a constant of the subject, otherwise an
       `if / else if` chain in branch order (subject evaluated once). `in a..b` / `until` /
       `!in` → explicit comparisons (`a <= x && x <= b`, `a <= x && x < b`).
    h. *`lateinit var`* → `Option<T>` field; a read before assignment →
       `.expect("UninitializedPropertyAccessException: lateinit property <name> has not been initialized")`.
    i. *Lambdas and inline functions.* Inline collection/scope functions (`forEach`, `map`,
       `mapNotNull`, `filter`, `let`, `run`, `also`, `apply`, `takeIf`, `takeUnless`, `use`,
       `buildMap`) are inlined code, not closures, when their body uses a non-local `return`:
       `return` inside them returns from the enclosing function → write a `for` loop / plain
       block; `return@forEach` → `continue`; `return@mapNotNull null` → `None` in a
       `filter_map` closure (or `continue` in a loop); `return@onEach` → skip the element.
       Receiver evaluated once (`x?.run { .. }` → `if let Some(x) = x { .. }`, `this` → `x`).
       Destructuring lambda parameters `{ (a, b) -> }` → patterns. Function references
       (`::visit`, `Utils::cleanObjectName`, `CommonFileUtils::safeDeleteFile`) → the Rust fn.
       `runCatching { }` → `java_try` (catches every Throwable; guard conflicts still re-raise,
       resolved question 18g); `.getOrNull()` → `.ok()`; `.onFailure { }` → `if let Err(e)`.
    j. *Exceptions.* Kotlin has no checked exceptions. A Kotlin override of a Java method keeps
       the Java signature (`JResult` iff the Java method declares `throws`). Elsewhere a
       `JResult` from a Java-ported callee that Kotlin lets propagate is rethrown as an unwind:
       `.unwrap_or_else(|e| exceptions::throw(e))`; a Kotlin `try/catch (e: Exception)` →
       `java_try` + `is_instance_of(&EXCEPTION)` like Java.
    k. *Collections* (Kotlin JVM = JDK classes): `listOf` / `emptyList` → `JList::empty_list` /
       unmodifiable; `mutableListOf` / `arrayListOf` → `JList` (a local that never escapes may be
       `Vec`); `mutableMapOf` / `linkedMapOf` / `buildMap` / `mapOf(..)` → `java::util::LinkedHashMap`
       (insertion order); `hashMapOf` → `java::util::HashMap`; `setOf` / `mutableSetOf` →
       `LinkedHashSet`. Collection operations are **eager per stage** (each `map` / `filter` /
       `onEach` finishes before the next starts and allocates a list): when a stage has side
       effects or can throw, collect between stages. `sortedBy` = stable sort; `binarySearch {
       cmp }` = Kotlin's algorithm (`mid = (low + high) ushr 1`, miss → `-(low + 1)`);
       `zip` stops at the shorter list; `first()` on empty → `NoSuchElementException`;
       `getOrNull(i)`, `firstOrNull`, `lastOrNull` → `get(i)` / `first()` / `last()` returning
       `Option`. Operator conventions: `x in c` / `!in` → `c.contains(x)` (Java `equals`; for
       `AFlag.DONT_RENAME !in node` the node's `contains(AFlag)`), `a[i]` → `get(i)` / `char_at(i)`,
       `+=` on a list → `add`.
    l. *Strings* (Kotlin `String` = `java.lang.String` → `JStr`). `==` → `JStr ==`; templates
       `"$a${b}"` → `JStrBuilder` with Java `String.valueOf` text (`"null"` for null).
       Kotlin-only functions keep Kotlin semantics, not their Java look-alikes:
       `trim()` removes `Char.isWhitespace` (Unicode `Character.isWhitespace || isSpaceChar`),
       not Java's `<= ' '`; `substringBefore/After(delim)` / `substringBeforeLast/AfterLast` return
       the whole string when the delimiter is missing; `replaceFirstChar { it.titlecase(Locale.ROOT) }`
       = `Character.toTitleCase` of the first UTF-16 unit (`java::lang::Character`); `toInt()` =
       `Integer::parse_int` (`NUMBER_FORMAT_EXCEPTION`); `isEmpty` / `isNotEmpty` = length 0;
       `replace(a, b)` (String args) = Java `replace`; `startsWith` / `endsWith` / `contains` as Java.
       Missing helpers go in `jadx_java::java::jstr` as `kt_<name>` free functions (one place),
       never inline re-implementations.
    m. *Misc.* Extension functions / properties → free functions with the receiver first
       (`fun ClassNode.getMetadata()` → `get_metadata(root, cls: ClassId)`; `inline val
       KmFunction.shortId` → `short_id(f: &KmFunction) -> Option<JStr>`); an extension declared in
       a companion → associated fn (`KmClassWrapper::get_wrapper(root, cls)`). Kotlin overloads
       (no `OVERLOADS.tsv` row) are named with OwnershipGen's rule by hand: a zero-parameter
       variant keeps the plain name, every other gets `_<snake param types>`
       (`getClassAlias(cls)` → `get_class_alias_class_node`, `getClassAlias(cls, annotation:
       Metadata)` → `get_class_alias_class_node_metadata`). Overrides of Java interfaces take the
       `OVERLOADS.tsv` name of the interface (`JadxDecompilePass.visit(MethodNode)` →
       `visit_method_node`). `Int?`, `Boolean?` → `Option<i32>` / `Option<bool>`; `IntArray` →
       `Vec<i32>`; `Array<String>` → `Vec<JStr>`; `Pair<A, B>` → `(A, B)`; `IntRange` → `(start,
       end_exclusive)` used through explicit comparisons. `LogExt`'s `T.LOG` →
       `tracing` with target = the Rust module of `T` (`module_path!()` there).
       `kotlin.math.max` → `std::cmp::max` on ints.
    n. *External libraries of the plugins.*
       - **kotlin-metadata-jvm 2.3.10** (`kotlin.metadata.*`, `kotlin.Metadata`): only the subset
         jadx-kotlin-metadata reads, hand-written in
         `crates/jadx-kotlin-metadata/src/ext/kotlin_metadata/` (re-exported from its `mod.rs`;
         ported files `use crate::ext::kotlin_metadata::{..}`). Files: `protobuf.rs` (wire-format
         reader: varint, zigzag, length-delimited, `parseDelimitedFrom`, unknown fields skipped),
         `bit_encoding.rs` (`BitEncoding.decodeBytes(d1)`: UTF-8 marker `"\u0000"` mode vs 8-to-7
         bit mode), `proto.rs` (the needed `descriptors.proto` / `jvm_descriptors.proto`
         messages: `Class`, `Function`, `Property`, `ValueParameter`, `Type`, `TypeTable`,
         `JvmMethodSignature`, `JvmFieldSignature`, `JvmPropertySignature`, `StringTableTypes`;
         proto2 defaults incl. `Class.flags = 6`, `Function.flags = 6`, `Property.flags = 518`;
         2.3.10 reads only `flags`, never `old_flags`), `jvm_name_resolver.rs` (`JvmNameResolver`: records, predefined
         strings, `INTERNAL_TO_CLASS_ID` / `DESC_TO_CLASS_ID`, substring/replaceChar ops,
         `getQualifiedClassName`), `flags.rs` (`Flags` bit fields; `IS_DATA`),
         `jvm.rs` (signatures + `JvmProtoBufUtil.getJvmMethodSignature` /
         `getJvmFieldSignature` with `ClassMapperLite` default type mapping when `desc` is
         absent), `km.rs`, `metadata.rs`, `kotlin_class_metadata.rs` (`readLenient`: version
         check, dispatch on `kind`, eager decoding, error wrapping). Reference: the
         kotlin-metadata-jvm 2.3.10 jar (`~/.gradle/caches/modules-2/files-2.1/org.jetbrains.kotlin/kotlin-metadata-jvm/2.3.10/`,
         `javap -c -p`) and the Kotlin repo sources at tag `v2.3.10`; exception messages and
         default values copied from there. API (implemented later; port against it now):
         ```rust
         // metadata.rs — kotlin.Metadata as built by kotlin.metadata.jvm `Metadata(..)`
         pub struct Metadata {
             pub kind: i32, pub metadata_version: Vec<i32>, pub data1: Vec<JStr>,
             pub data2: Vec<JStr>, pub extra_string: JStr, pub package_name: JStr, pub extra_int: i32,
         }
         impl Metadata {
             /// `Metadata(kind=, metadataVersion=, data1=, data2=, extraString=, packageName=, extraInt=)`;
             /// `None` → the annotation default (k 1, mv [], d1 [], d2 [], xs "", pn "", xi 0).
             pub fn new(kind: Option<i32>, metadata_version: Option<Vec<i32>>, data1: Option<Vec<JStr>>,
                 data2: Option<Vec<JStr>>, extra_string: Option<JStr>, package_name: Option<JStr>,
                 extra_int: Option<i32>) -> Metadata;
             pub fn get_data2(&self) -> &[JStr]; // `annotation.data2`
         }
         // kotlin_class_metadata.rs
         pub enum KotlinClassMetadata {
             Class(KotlinClassMetadataClass), FileFacade, SyntheticClass,
             MultiFileClassFacade, MultiFileClassPart, Unknown,
         }
         pub struct KotlinClassMetadataClass { pub km_class: KmClass }
         impl KotlinClassMetadataClass { pub fn get_km_class(&self) -> &KmClass; }
         impl KotlinClassMetadata {
             /// `KotlinClassMetadata.readLenient(m)`; malformed / unsupported data unwinds with
             /// `ILLEGAL_ARGUMENT_EXCEPTION` and Kotlin's message (and cause) — never `Result`.
             pub fn read_lenient(annotation_data: Metadata) -> KotlinClassMetadata;
         }
         // km.rs — only what the plugin reads; lists in proto order
         pub struct KmClass {
             pub flags: i32, pub name: JStr, pub companion_object: Option<JStr>,
             pub functions: Vec<KmFunction>, pub properties: Vec<KmProperty>,
         }
         impl KmClass {
             pub fn is_data(&self) -> bool;                 // `KmClass.isData`
             pub fn get_companion_object(&self) -> Option<&JStr>;
             pub fn get_functions(&self) -> &[KmFunction];
             pub fn get_properties(&self) -> &[KmProperty];
         }
         pub struct KmFunction { pub flags: i32, pub name: JStr,
             pub value_parameters: Vec<KmValueParameter>, pub signature: Option<JvmMethodSignature> }
         impl KmFunction {
             pub fn get_value_parameters(&self) -> &[KmValueParameter];
             pub fn get_signature(&self) -> Option<&JvmMethodSignature>; // kotlin.metadata.jvm `KmFunction.signature`
         }
         pub struct KmProperty { pub flags: i32, pub name: JStr, pub field_signature: Option<JvmFieldSignature> }
         impl KmProperty {
             pub fn get_name(&self) -> &JStr;
             pub fn get_field_signature(&self) -> Option<&JvmFieldSignature>; // `KmProperty.fieldSignature`
         }
         pub struct KmValueParameter { pub flags: i32, pub name: JStr }
         impl KmValueParameter { pub fn get_name(&self) -> &JStr; }
         // jvm.rs
         #[derive(Clone, PartialEq, Eq)] pub struct JvmMethodSignature { pub name: JStr, pub descriptor: JStr }
         impl JvmMethodSignature { pub fn to_jstring(&self) -> JStr; } // name + descriptor
         #[derive(Clone, PartialEq, Eq)] pub struct JvmFieldSignature { pub name: JStr, pub descriptor: JStr }
         impl JvmFieldSignature { pub fn to_jstring(&self) -> JStr; }  // name + ':' + descriptor
         // Also provided by the subset (use when the port needs them):
         //   KotlinClassMetadata::read_strict(annotation_data: Metadata) -> KotlinClassMetadata
         //   KmClass::get_name(&self) -> &JStr, KmFunction::get_name(&self) -> &JStr
         //   Metadata getters (get_kind, get_metadata_version, get_data1, get_extra_string,
         //     get_package_name, get_extra_int)
         //   JvmMethodSignature::new(name, descriptor), JvmFieldSignature::new(name, descriptor)
         //   exception classes: INCONSISTENT_KOTLIN_METADATA_EXCEPTION
         //     (kotlin.metadata.InconsistentKotlinMetadataException, subclass of IAE),
         //     protobuf::INVALID_PROTOCOL_BUFFER_EXCEPTION, protobuf::UNINITIALIZED_MESSAGE_EXCEPTION
         ```
       - **raung-disasm 0.1.1** (`RaungDisasm.create().executeForBytes(bytes)` in
         jadx-java-input `DisasmUtils.useRaung`): same decision as baksmali (`DIVERGENCES.md`
         smali row). Stand-in `crates/jadx-java-input/src/ext/raung_disasm.rs`:
         `pub struct RaungDisasm; impl RaungDisasm { pub fn create() -> RaungDisasm; pub fn
         execute_for_bytes(&self, bytes: &[u8]) -> JStr; }`, a local raung-style printer over the
         jadx-java-input readers (`.class`/`.method`/`.field` directives, JVM mnemonics, resolved
         constant-pool refs). Text differs from raung (divergence row); only reached through
         `getDisassembledCode` (the `disasmCode()` test assertions use DEX inputs only). Until written, the
         body is `todo!("raung-disasm stand-in (PORTING.md 19n)")` and `DisasmUtils.get` calls it.
         `useSystemJavaP` (dead debug helper, spawns `javap`) is ported with
         `std::process::Command`.
       - **Gson** (xapk `XApkManifest`, apkm `ApkmManifest` via `GsonUtils.buildGson()`):
         `jadx_java::java::ext::gson` ("External libraries" row).
       - **slf4j** in Kotlin (`LoggerFactory.getLogger(X::class.java)`) → `tracing`, as Java.
       - **mapping-io 0.8.0** (`net.fabricmc:mapping-io`, jadx-rename-mappings): the subset the
         plugin reaches, hand-written in `crates/jadx-rename-mappings/src/ext/mapping_io/`, package
         tree mirrored (`net.fabricmc.mappingio.<pkg>.<Class>` → `ext::mapping_io::<pkg>::<snake>`;
         `mod.rs` re-exports the plugin-facing names below; ported files
         `use crate::ext::mapping_io::{..}`). One Rust file per Java class of the jar (the inner
         classes stay in their outer file; `FeatureSetBuilder` / `FeatureSetImpl` live in
         `format/feature_set.rs`). Reference: the jar
         (`~/.gradle/caches/modules-2/files-2.1/net.fabricmc/mapping-io/0.8.0/`, no sources jar):
         decompile it with `/home/cbass/Code/jadx-rs-wt/jadx-java-ref/bin/jadx` or read `javap -c -p`.
         Behavior, parse errors (`IOException` text with line numbers from `ColumnFileReader`),
         visit order, output bytes of each writer and every default are copied from there.
         Formats — all 14 `MappingFormat` constants are readable and writable, exactly as 0.8.0:

         | constant (`name()`) | `name` field | `fileExt` | reader (`MappingReader.read`) | writer (`MappingWriter.create`) |
         |---|---|---|---|---|
         | `TINY_FILE` | `Tiny file` | `tiny` | `Tiny1FileReader` | `Tiny1FileWriter` |
         | `TINY_2_FILE` | `Tiny v2 file` | `tiny` | `Tiny2FileReader` | `Tiny2FileWriter(w, false)` |
         | `ENIGMA_FILE` | `Enigma file` | `mapping` | `EnigmaFileReader` | `EnigmaFileWriter` |
         | `ENIGMA_DIR` | `Enigma directory` | null (dir) | `EnigmaDirReader` (Path API only) | `EnigmaDirWriter(path, true)` |
         | `PROGUARD_FILE` | `ProGuard file` | `txt` | `ProGuardFileReader` | `ProGuardFileWriter` |
         | `SRG_FILE` | `SRG file` | `srg` | `SrgFileReader` | `SrgFileWriter(w, false)` |
         | `XSRG_FILE` | `XSRG file` | `xsrg` | `SrgFileReader` | `SrgFileWriter(w, true)` |
         | `JAM_FILE` | `JAM file` | `jam` | `JamFileReader` | `JamFileWriter` |
         | `CSRG_FILE` | `CSRG file` | `csrg` | `TsrgFileReader` | `CsrgFileWriter` |
         | `TSRG_FILE` | `TSRG file` | `tsrg` | `TsrgFileReader` | `TsrgFileWriter(w, false)` |
         | `TSRG_2_FILE` | `TSRG v2 file` | `tsrg` | `TsrgFileReader` | `TsrgFileWriter(w, true)` |
         | `INTELLIJ_MIGRATION_MAP_FILE` | `IntelliJ migration map file` | `xml` | `MigrationMapFileReader` (StAX) | `MigrationMapFileWriter` (StAX) |
         | `RECAF_SIMPLE_FILE` | `Recaf Simple file` | `txt` | `RecafSimpleFileReader` | `RecafSimpleFileWriter` |
         | `JOBF_FILE` | `JOBF file` | `jobf` | `JobfFileReader` | `JobfFileWriter` |

         `hasWriter` is true for all; `hasSingleFile()` = `fileExt != null`. Auto-detection
         (`MappingReader.detectFormat`, used when the `rename-mappings.format` option is `AUTO`):
         a directory → `ENIGMA_DIR` iff `Files.walkFileTree` finds a file ending in `.mapping`,
         else null; a file → read up to 4096 chars (UTF-8, malformed input replaced, as
         `InputStreamReader`), fewer than 3 → null; first 3 chars `"v1\t"` → TINY, `"tin"` →
         TINY_2, `"tsr"` → TSRG_2, `"CLA"` → ENIGMA_FILE, `"PK:"`/`"CL:"`/`"FD:"`/`"MD:"` →
         `detectSrgOrXsrg` (first `FD:` line split on `' '`: fewer than 5 parts or part 3/4 empty
         or `#`-prefixed → SRG, else XSRG; no `FD:` line → XSRG iff the extension is `xsrg`),
         `"CL "`/`"FD "`/`"MD "`/`"MP "` → JAM; otherwise on the whole header: contains
         `<migrationMap>` → INTELLIJ; starts with `p `/`c `/`f `/`m ` and contains `" = "` →
         JOBF; contains `" -> "` → PROGUARD; contains `"\n\t"` → TSRG; extension `csrg` → CSRG;
         else null. `RECAF_SIMPLE_FILE` is never auto-detected. A null format after detection
         throws `IOException("invalid/unsupported mapping format")`. Single-file formats read
         through `Files.newBufferedReader(path)` (strict UTF-8: `MalformedInputException`
         "Input length = N"); writers through `Files.newBufferedWriter(path)` (UTF-8,
         create/truncate). `MigrationMapFileWriter` output = JDK `XMLStreamWriter`:
         `<?xml version="1.0" encoding="UTF-8"?>`, empty elements `<name value="…"/>`, attribute
         escaping `&amp; &lt; &gt; &quot;`, the `"\n"` / `"\n\t"` character runs written by the
         writer; the reader uses `java::xml` (local names, attribute `value`/`type`/`oldName`/
         `newName`, `IOException` texts with `getLocation().getLineNumber()`).
         API (plugin-facing; internal classes follow the same conventions):
         ```rust
         // mapping_util.rs — `static final String` → module statics (PORTING.md 19c)
         pub static NS_SOURCE_FALLBACK: LazyLock<JStr>; // "source"
         pub static NS_TARGET_FALLBACK: LazyLock<JStr>; // "target"
         // mapped_element_kind.rs
         #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
         pub enum MappedElementKind { Class, Field, Method, MethodArg, MethodVar } // + JavaEnum
         impl MappedElementKind { pub fn level(self) -> i32; /* 0,1,1,2,2 */ pub fn name(self) -> &'static str; }
         // mapping_flag.rs: enum MappingFlag (8 constants, JavaEnum); `MappingFlag.NONE` → `EnumSet::none_of()`
         // mapping_visitor.rs — `throws IOException` → JResult; Java defaults kept as trait defaults
         pub trait MappingVisitor {
             fn get_flags(&self) -> EnumSet<MappingFlag> { EnumSet::none_of() }
             fn reset(&mut self) { /* unwinds UNSUPPORTED_OPERATION_EXCEPTION (null message) */ }
             fn visit_header(&mut self) -> JResult<bool> { Ok(true) }
             fn visit_namespaces(&mut self, src_namespace: &JStr, dst_namespaces: &[JStr]) -> JResult<()>;
             fn visit_metadata(&mut self, key: &JStr, value: Option<&JStr>) -> JResult<()> { Ok(()) }
             fn visit_content(&mut self) -> JResult<bool> { Ok(true) }
             fn visit_class(&mut self, src_name: &JStr) -> JResult<bool>;
             fn visit_field(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool>;
             fn visit_method(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool>;
             fn visit_method_arg(&mut self, arg_position: i32, lv_index: i32, src_name: Option<&JStr>) -> JResult<bool>;
             fn visit_method_var(&mut self, lvt_row_index: i32, lv_index: i32, start_op_idx: i32,
                 end_op_idx: i32, src_name: Option<&JStr>) -> JResult<bool>;
             fn visit_end(&mut self) -> JResult<bool> { Ok(true) }
             fn visit_dst_name(&mut self, target_kind: MappedElementKind, namespace: i32, name: &JStr) -> JResult<()>;
             fn visit_dst_desc(&mut self, target_kind: MappedElementKind, namespace: i32, desc: &JStr) -> JResult<()> { Ok(()) }
             fn visit_element_content(&mut self, target_kind: MappedElementKind) -> JResult<bool> { Ok(true) }
             fn visit_comment(&mut self, target_kind: MappedElementKind, comment: &JStr) -> JResult<()>;
         }
         // mapping_writer.rs — `MappingWriter extends Closeable, MappingVisitor`; every writer's
         // `visit_end` closes it and returns true (the Java interface default)
         pub trait MappingWriter: MappingVisitor { fn close(&mut self) -> JResult<()>; }
         pub fn create_path_mapping_format(file: &Path, format: MappingFormat) -> JResult<Option<Box<dyn MappingWriter>>>;
         pub fn create_writer_mapping_format(writer: Box<dyn OutputStream>, format: MappingFormat)
             -> JResult<Option<Box<dyn MappingWriter>>>; // dir format → ILLEGAL_ARGUMENT_EXCEPTION
                 // "format <name()> is not applicable to a single writer"
         // mapping_reader.rs (static class → free functions; overloads named by OwnershipGen's rule)
         pub fn detect_format_path(path: &Path) -> JResult<Option<MappingFormat>>;
         pub fn detect_format_reader(reader: &mut BufferedReader<'_>) -> JResult<Option<MappingFormat>>;
         pub fn get_namespaces_path_mapping_format(file: &Path, format: Option<MappingFormat>) -> JResult<JList<JStr>>;
         pub fn read_path_mapping_format_mapping_visitor(path: &Path, format: Option<MappingFormat>,
             visitor: &mut dyn MappingVisitor) -> JResult<()>;
         pub fn read_reader_mapping_format_mapping_visitor(reader: &mut BufferedReader<'_>,
             format: Option<MappingFormat>, visitor: &mut dyn MappingVisitor) -> JResult<()>;
             // dir format → IOException "can't read mapping format <name field> using a Reader, use the Path based API"
         // format/mapping_format.rs
         #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
         pub enum MappingFormat { TinyFile, Tiny2File, EnigmaFile, EnigmaDir, ProguardFile, SrgFile, XsrgFile,
             JamFile, CsrgFile, TsrgFile, Tsrg2File, IntellijMigrationMapFile, RecafSimpleFile, JobfFile } // + JavaEnum
         impl MappingFormat {
             pub fn values() -> &'static [MappingFormat];   // declaration order (table above)
             pub fn value_of(name: JStr) -> MappingFormat;  // unwinds ILLEGAL_ARGUMENT_EXCEPTION
                 // "No enum constant net.fabricmc.mappingio.format.MappingFormat.<name>"
             pub fn name(self) -> &'static str;             // Enum.name() = toString(): "TINY_FILE"
             pub fn name_field(self) -> &'static str;       // public field `name`: "Tiny file"
             pub fn file_ext(self) -> Option<&'static str>;
             pub fn has_writer(self) -> bool;
             pub fn has_single_file(self) -> bool;
             pub fn get_glob_pattern(self) -> JStr;         // "*." + ext; dir → UOE "not applicable to dir based format"
             pub fn features(self) -> &'static FeatureSet;  // + deprecated fields as fns: has_namespaces,
                 // has_field_descriptors, supports_comments, supports_args, supports_locals
         }
         // adapter/mapping_source_ns_switch.rs
         pub struct MappingSourceNsSwitch<'a> { .. }
         impl<'a> MappingSourceNsSwitch<'a> {
             pub fn new(next: &'a mut dyn MappingVisitor, new_source_ns: JStr) -> Self;  // dropMissingNewSrcName = false
             pub fn new_drop(next: &'a mut dyn MappingVisitor, new_source_ns: JStr, drop_missing_new_src_name: bool) -> Self;
         }
         impl MappingVisitor for MappingSourceNsSwitch<'_> { .. } // ForwardingMappingVisitor semantics
         // tree/visit_order.rs
         pub struct VisitOrder { .. }
         impl VisitOrder { pub fn create_by_input_order() -> VisitOrder; pub fn create_by_name() -> VisitOrder; }
             // createByName = classesBySrcName (nest-aware alphanumeric), fieldsBySrcNameDesc,
             // methodsBySrcNameDesc, methodArgsByLvIndex, methodVarsByLvIndex (lvIndex, startOpIdx,
             // endOpIdx); ALPHANUM = AlphanumericComparator(Locale.ROOT) from tree/alphanumeric_comparator.rs
         // tree/memory_mapping_tree.rs — `VisitableMappingTree t = new MemoryMappingTree()` is a plain
         // owned local (Rust type `MemoryMappingTree`) until it is published as a `MappingTreeView`
         pub struct MemoryMappingTree { .. }   // entries in stable arenas; classes in input order (LinkedHashMap)
         impl MemoryMappingTree {
             pub fn new() -> MemoryMappingTree;                    // indexByDstNames = false
             pub fn get_src_namespace(&self) -> Option<&JStr>;
             pub fn set_src_namespace(&mut self, namespace: JStr) -> Option<JStr>;
             pub fn get_dst_namespaces(&self) -> &JList<JStr>;     // never null in 0.8.0 (initially empty)
             pub fn set_dst_namespaces(&mut self, namespaces: JList<JStr>) -> JList<JStr>;
             pub fn accept_mapping_visitor(&self, visitor: &mut dyn MappingVisitor) -> JResult<()>; // input order
             pub fn accept_mapping_visitor_visit_order(&self, visitor: &mut dyn MappingVisitor, order: &VisitOrder) -> JResult<()>;
         }
         impl MappingVisitor for MemoryMappingTree { .. }
         // tree/mapping_tree_view.rs — Java interface `MappingTreeView` (only implementor in jadx:
         // MemoryMappingTree) as a handle: Clone = reference copy, `ptr_eq` = `==`
         #[derive(Clone)] pub struct MappingTreeView(Shared<MemoryMappingTree>);
         impl MappingTreeView {
             pub fn new(tree: MemoryMappingTree) -> MappingTreeView; // the upcast at `return mappingTree;`
             pub fn ptr_eq(&self, other: &MappingTreeView) -> bool;
             pub fn get_src_namespace(&self) -> Option<JStr>;
             pub fn get_dst_namespaces(&self) -> JList<JStr>;
             pub fn get_classes(&self) -> Vec<ClassMappingView>;                  // input order
             pub fn get_class_string(&self, src_name: &JStr) -> Option<ClassMappingView>;
             pub fn accept_mapping_visitor(&self, visitor: &mut dyn MappingVisitor) -> JResult<()>;
             pub fn accept_mapping_visitor_visit_order(&self, visitor: &mut dyn MappingVisitor, order: &VisitOrder) -> JResult<()>;
         }
         // element views: handles (tree + stable entry index), Clone, `PartialEq` = entry identity
         pub struct ClassMappingView; pub struct FieldMappingView; pub struct MethodMappingView;
         pub struct MethodArgMappingView; pub struct MethodVarMappingView;
         // every view: get_src_name(&self) -> JStr, get_dst_name(&self, namespace: i32) -> Option<JStr>,
         //   get_comment(&self) -> Option<JStr>
         impl ClassMappingView {
             pub fn get_fields(&self) -> Vec<FieldMappingView>; pub fn get_methods(&self) -> Vec<MethodMappingView>;
             pub fn get_field_string_string(&self, name: &JStr, desc: Option<&JStr>) -> Option<FieldMappingView>;
             pub fn get_method_string_string(&self, name: &JStr, desc: Option<&JStr>) -> Option<MethodMappingView>;
         }
         impl MethodMappingView { pub fn get_args(&self) -> Vec<MethodArgMappingView>; pub fn get_vars(&self) -> Vec<MethodVarMappingView>; }
         impl MethodArgMappingView { pub fn get_arg_position(&self) -> i32; pub fn get_lv_index(&self) -> i32; }
         impl MethodVarMappingView { pub fn get_lvt_row_index(&self) -> i32; pub fn get_lv_index(&self) -> i32;
             pub fn get_start_op_idx(&self) -> i32; pub fn get_end_op_idx(&self) -> i32; }
         ```
         Until written, ext bodies are `todo!("mapping-io subset (PORTING.md 19n)")`; ported files
         call the API above. Java's `RenameMappingsOptions` option values list
         (`ListUtils.concat(null, MappingFormat.values())`) keeps the `null` (= `AUTO`) entry first.
       - **protobuf-java 3.25.3 + aapt2-proto 9.2.1-15009934 + bundletool 1.18.3**
         (jadx-aab-input): hand-written in `crates/jadx-aab-input/src/ext/`. The kotlin-metadata
         wire reader (`jadx-kotlin-metadata/src/ext/kotlin_metadata/protobuf.rs`) is **not** shared:
         it reproduces the protobuf 2.6.1 lite runtime shaded under `kotlin.metadata.internal`
         (other exception class and texts, unknown fields dropped, no proto3 UTF-8 check), so it is
         copy-adapted, not moved. Modules:
         - `protobuf/coded_input_stream.rs`: `CodedInputStream` (byte-array and `InputStream`
           forms, recursion limit 100, size limit `Integer.MAX_VALUE`), exceptions
           `INVALID_PROTOCOL_BUFFER_EXCEPTION` (`com.google.protobuf.InvalidProtocolBufferException`,
           parent `IO_EXCEPTION`) and its `InvalidWireTypeException` subclass, with the 3.25.3
           texts: "While parsing a protocol message, the input ended unexpectedly in the middle of a
           field.  This could mean either that the input has been truncated or that an embedded
           message misreported its own length." / "CodedInputStream encountered an embedded string
           or message which claimed to have negative size." / "CodedInputStream encountered a
           malformed varint." / "Protocol message contained an invalid tag (zero)." / "Protocol
           message end-group tag did not match expected tag." / "Protocol message tag had invalid
           wire type." / "Protocol message had too many levels of nesting.  May be malicious.  Use
           CodedInputStream.setRecursionLimit() to increase the depth limit." / "Protocol message
           had invalid UTF-8.".
         - `protobuf/message.rs`: schema-driven messages (`MsgDef` / `FieldDef` / `EnumDef` static
           tables generated by hand from the `.proto` files; `Msg` holds the parsed values plus the
           `UnknownFieldSet`). Parsing = the generated 3.25.3 parsers: every field of every
           message of the file is parsed (not only those jadx reads); a known field with the wrong
           wire type goes to unknown fields; proto3 `string` fields are UTF-8-validated
           (`readStringRequireUtf8` → "had invalid UTF-8"), proto2 strings are not (getter decodes
           with U+FFFD replacement like `ByteString.toStringUtf8`); proto3 enums are open
           (unknown numbers kept), proto2 enums closed (unknown numbers → unknown varint field);
           repeated scalars accept packed and unpacked; a repeated-parsed singular message merges;
           oneof: last field wins. `get_serialized_size()` = canonical encoded size (proto3:
           only non-default singular fields; proto2: fields with presence; packed repeated for
           proto3 scalars) + unknown fields size.
         - `protobuf/text_format.rs`: `TextFormat.printer().printToString(msg)` (=
           `AbstractMessage.toString()`, what the four `Proto*ResContainerFactory` show): known
           fields in field-number order, then unknown fields by number; present fields only
           (proto3 singular scalar/enum/string/bytes iff non-default, message iff set, oneof
           member iff its case is set, proto2 `optional` iff has); repeated: one line per element;
           2-space indent per level; scalar `name: value\n`, message `name {\n … }\n`. Values:
           signed ints decimal, `uint32`/`uint64`/`fixed*` unsigned, `bool` `true`/`false`,
           `float`/`double` = `Float/Double.toString` (`java::fmt`), enum = value name or
           `UNKNOWN_ENUM_VALUE_<EnumName>_<n>` for an unknown proto3 number, `string`/`bytes` =
           `"` + escapeBytes(UTF-8 bytes) + `"` (escapeNonAscii: `\a \b \f \n \r \t \v \\ \' \"`,
           0x20–0x7e as is, everything else `\ooo` octal). Unknown fields (per number: varints,
           fixed32, fixed64, length-delimited, groups): `N: <unsigned>`, `N: 0x%08x`,
           `N: 0x%016x`, length-delimited that parses as an `UnknownFieldSet` → `N: {\n … }\n`,
           else `N: "<escapeBytes>"`; group → `N {\n … }\n`. Verified sample (3.25.3):
           `bundletool {\n  version: "1.2\303\251\"\n\t\\\'x"\n}\ntype: APEX\n77: 5\n77: 0x00000001\n77: {\n  13: 105\n}\n`.
         - `protobuf/wrappers.rs`: `google.protobuf.Int32Value` (used by bundletool messages).
         - `aapt2_proto/{configuration,resources}.rs`: all messages/enums of `Configuration.proto`
           and `Resources.proto` (`proto/` holds verbatim copies from the jar); `bundletool/
           {config,files,targeting,app_dependencies}.rs`: all messages of `config.proto`,
           `files.proto`, `targeting.proto`, `app_dependencies.proto` (verbatim in `proto/`;
           checked against the compiled descriptors of the 1.18.3 / 9.2.1 classes: same fields).
         API: each message is a typed wrapper over `Msg` named by concatenating the Java nested
         class names inside the outer class (`Resources.Style.Entry` → `resources::StyleEntry`,
         `Resources.String` → `resources::String_`, `Config.BundleConfig` → `config::BundleConfig`),
         getters named like the Java ones, oneof cases and enums as Rust enums:
         ```rust
         // every message type M
         impl M {
             pub fn parse_from_bytes(data: &[u8]) -> JResult<M>;            // M.parseFrom(byte[])
             pub fn parse_from_input_stream(input: &mut dyn InputStream) -> JResult<M>; // M.parseFrom(InputStream)
             pub fn to_jstring(&self) -> JStr;                              // toString() = TextFormat
             pub fn get_serialized_size(&self) -> i32;
         }
         // getters: scalar `get_x(&self) -> i32/bool/f32/…`, string `get_x(&self) -> JStr`, enum
         //   `get_x(&self) -> E` + `get_x_value(&self) -> i32`, message `get_x(&self) -> X` (default
         //   instance when unset) + `has_x(&self) -> bool`, repeated `get_x_list(&self) -> Vec<X>`,
         //   `get_x_count(&self) -> i32`, `get_x(&self, index: i32) -> X`; oneof
         //   `get_<oneof>_case(&self) -> <Message><Oneof>Case`: the Rust enum name concatenates the
         //   message name and the Java case enum name (`Resources.Value.ValueCase` →
         //   `resources::ValueValueCase`, `ItemValueCase`, `CompoundValueValueCase`,
         //   `PrimitiveOneofValueCase`, `XmlNodeNodeCase`), since a bare `ValueCase` collides between
         //   messages; variants keep the Java constant names incl. the not-set one, which follows
         //   protoc's camel-case upper form of the oneof name (`VALUE_NOT_SET`, `NODE_NOT_SET`,
         //   Primitive's `ONEOFVALUE_NOT_SET`)
         // used by jadx-aab-input:
         //   resources::{ResourceTable, Package, PackageId, Type, TypeId, Entry, EntryId, ConfigValue,
         //     Value (+ ValueValueCase), Item (+ ItemValueCase; has_raw_str/has_str/has_styled_str/has_prim/
         //     has_ref/has_file), CompoundValue (+ CompoundValueValueCase), Primitive (+
         //     PrimitiveOneofValueCase), Reference, FileReference,
         //     String_, RawString, StyledString, Style, StyleEntry, Styleable, StyleableEntry, Array,
         //     ArrayElement, Attribute, AttributeSymbol, Plural, PluralEntry, PluralArity (name()),
         //     XmlNode (+ XmlNodeNodeCase), XmlElement, XmlNamespace, XmlAttribute, SourcePosition}
         //   configuration::Configuration (getMcc, getMnc, getLocale, get*Value for every enum,
         //     getScreenWidth/Height(Dp), getSmallestScreenWidthDp, getSdkVersion, getDensity,
         //     getProduct, getScreenLayoutSize, getSerializedSize)
         //   config::BundleConfig, files::{Assets, NativeLibraries}, app_dependencies::AppDependencies
         //     (parse_from_input_stream + to_jstring)
         ```
         Until written, ext bodies are `todo!("aab protobuf subset (PORTING.md 19n)")`.
    o. *Plugins not ported.* jadx-cli's classpath also has **jadx-java-convert** (converts
       `.class`/`.jar` to DEX with d8/dx/r8 + ASM) and **jadx-smali-input** (smali assembler).
       Neither is ported (`DIVERGENCES.md`): jadx-java-input already loads `.class`/`.jar`
       directly, and `.smali` source input is unsupported in jadx-rs. The CLI behaves as Java jadx
       does with those two jars absent: no `register_services()` for them, so the plugin manager
       resolves `java-input` alone (the `--use-dx` suggestion `java-convert` has no candidate and
       `java-input` is the only provider, `JadxPluginManager.resolve`), `.smali` files are not
       loaded by any plugin, and `java-convert.*` / `smali-input.*` plugin options are read by no plugin and
       silently ignored, exactly as in such a Java build. Their test-only uses (`test_args.rs`) are
       unchanged.
20. **Parallel decompilation (`-j`).** Java: `JadxDecompiler.save` → `TaskExecutor` stages
    (resources = parallel stage, then sources = parallel stage of `DecompilerScheduler` batches,
    `threadsCount` pool threads); per class `ProcessClass.generateCode` under
    `synchronized (cls.getClassInfo())`; everything else in `RootNode` is shared, racy or a
    concurrent collection, and Java accepts output that varies with scheduling. jadx-rs requires
    output byte-identical to `-j 1` for every thread count. **Decision: class processing and code
    generation stay on one thread, in serial batch order, for every `-j`. `-j N > 1` only moves
    root-free side work (output-file writes, optionally body deallocation) to helper threads.
    Full parallel decompilation is not achievable deterministically with a bounded change**:
    a. *Why not units per worker.* `Ctx.root` is `&'a mut RootNode` (`ir/context.rs`) and
       jadx-core has ~580 `&mut RootNode` sites in ~150 files that mutate root data while a class
       is processed: arena allocation and interning (`InfoStorage`, `ClassInfo`/`MethodInfo`/
       `FieldInfo` from insn decode in `ClassNode.load`), `ClassNode` state/flags/attributes of
       *other* classes, `ErrorsCounter`, `ConstStorage`, caches, the code cache. Two workers can't
       even read root while one writes. Making root shared (`&RootNode` + interior locks) rewrites
       most ported files, and still isn't deterministic (b).
    b. *Why ordering can't be recovered cheaply.* Cross-batch effects happen anywhere in a pass,
       and they depend on what earlier batches did: `InlineMethods` → `ProcessClass.force_process`
       of another class re-runs the passes when that class is already `GENERATED_AND_UNLOADED`
       (`process_class.rs`), reading pinned attributes left by its first run. Codegen calls
       `ensure_processed` and adds flags and warnings to other nodes. Arena indices are the Java
       identity hash (`identity_hash_stand_in`, 45 sites), so even interning order changes
       `HashMap` iteration order. An "ordered commit" scheme (batch k blocks on its first
       non-local access until batches < k finish) blocks right away, because `load()` interns.
       Speculation would need root snapshots. Process sharding (fork per batch group) lets
       batch k miss the effects of batches < k, so it is not equivalent, and it multiplies RSS
       (vlc already peaks at several GB).
    c. *What is parallel.* An **output writer**: one FIFO helper thread (`core/utils/tasks/
       output_writer.rs`, not a Java type). It is enabled while a `TaskExecutor` runs its stages
       with `threads_count > 1`, and installed as a thread-local on the stage thread. Jobs are a
       closed enum of owned plain data, never closures and never `Shared`/`AttrRef`/`JStr`
       handles that point into the IR: `Text { file: File, code: JStr }` (the body of
       `SaveCode.save(String, File)` *inside* its `try`: UTF-8 `get_bytes` + line separator,
       `Files.write`, and the `catch (Exception)` → `"Save file error"` log) and
       `Bytes { file, data: Vec<i8> }` (`ResourcesSaver` `DECODED_DATA`, the `try` body
       `Files.write` and its `"Resource '{}' not saved"` catch). Only what Java runs inside
       those `try` blocks goes into a job. **`prepare_file` (`cut_file_name` + mkdirs) and
       `make_dirs_for_file` stay on the stage thread, synchronously, before the submit**, because
       Java runs them *outside* the `try` (`SaveCode.java:54`, `ResourcesSaver.saveToFile`
       `DECODED_DATA`/`RES_LINK`): `FileUtils.makeDirs` throws `JadxRuntimeException("Can't
       create directory …")` (e.g. an earlier resource written as a file where a later one needs
       a directory, common in obfuscated `res` trees), and the throw must abort its caller in
       program order: in `ResourcesSaver.saveResources` it leaves the `RES_TABLE` loop, so a
       failing `public.xml` skips every sub-file and a failing sub-file skips all later
       siblings, under one `"Failed to save resource"` warn; under `--cfg`/`--raw-cfg` it escapes
       `DotGraphVisitor` into `DepthTraversal` → `mth.addError`, which changes the code text. The
       stage thread does it as
       `let f = cut_file_name(file); if !parent(f).is_directory() { barrier(); make_dirs(parent(f)) /* may throw, as in Java */ }`
       and then submits the job for `f`. The fast path is exact: a job only creates or truncates
       a regular file and never creates or removes a directory, and the only deletion
       (`RES_LINK` `deleteIfExists`) runs after a barrier, so a parent seen as a directory with
       jobs still pending is a directory in the `-j 1` state too (where `mkdirs` is a no-op that
       succeeds). The slow path sees exactly the `-j 1` state because the barrier ran every
       earlier job first. (Rejected: a compound `Batch(Vec<Job>)` per `ResourcesSaver.run` that
       stops at the first failing mkdirs — it would have to re-implement the abort and the
       warn in the writer, and it does not cover `DotGraphUtils` or the class-save path; and
       re-raising a writer-side mkdirs failure at the next submit, which attributes it to the
       wrong class or resource and aborts the wrong saver's siblings.) Everything that reads
       root, args, security, the `ICodeInfo` or a thread-local constant (`i_code_info::empty()`
       identity, DONT_GENERATE, alias path, `is_valid_entry_name`, `is_in_sub_directory`) also
       stays on the stage thread before the submit. `RES_LINK` copies (zip handles) run inline
       after `barrier()` (wait until the queue is empty), and so does any filesystem op that is
       not a job (`files_delete_if_exists`). `DotGraphUtils` saves go through the same
       `save_string_file` path (mkdirs synchronous, write as a job); they are not routed inline,
       because an inline write without a barrier would reorder against a queued job for the same
       path, and the async write is exact: its only failure, the `Files.write` error, is caught
       and logged in Java too. The queue is bounded by bytes in flight (**16 MiB**, see g). A job
       larger than the bound runs inline after `barrier()`.
    d. *Optional, measure first: deferred body drop.* `RetiredBodies::retire` (the only place a
       `MethodBody` is dropped: `MethodNode.unload`/`load`) sends unpinned bodies to a dropper
       thread instead of dropping them inline. Allowed only if `Box<MethodBody>: Send` compiles
       (static assertion). Dropping an `Arc` clone on another thread never touches a guard: the
       value's destructor runs only when no other handle exists. The bound is a count of bodies in
       flight. **Measured, not done (22f item 3).** The drop site is now `Unit::replace_body`
       (via `put_body`). Inclusive `drop_in_place::<MethodBody>` under
       `MethodNode::unload` → `replace_body` (`perf record -e cycles:u --call-graph fp`, release
       build with frame pointers, single run, default `-j`): AuroraStore 0.94% of user cycles
       (620 / 65.7k samples, ~0.15 s), antennapod 0.83% (~0.09 s), oreo 0.87% (~0.03 s). That
       is the ceiling for an offload. The min-of-3 baseline spread is larger (wall: AuroraStore
       15.87–17.11 s, oreo 3.52–3.73 s, antennapod 10.37–10.44 s). Freeing on a second thread
       also makes every free a cross-thread mimalloc free, which the owning heap still has to
       collect, so part of the cost comes back. The gain would be noise, so there is no code
       change. Every other `MethodBody` drop (1.25–1.58%) is the final `RootNode` teardown in
       `JadxDecompiler::reset` (units dropped at `close`), not `replace_body`, and is outside
       this item.
    e. *Determinism.* The stage thread runs exactly the serial program: same batches, same order,
       same root mutations, same exceptions at the same points (every throwing filesystem step —
       `cut_file_name`, mkdirs, `RES_LINK` copy and delete — stays on it, c). Helper threads share
       no state with it except the queue, and nothing in the run reads output files back.
       Every output-file mutation after `execute()` is one of: a directory creation on the stage
       thread (only on the slow path, after a full drain, c), a file write in a FIFO job, or an
       inline op after a full drain. The relative order of file writes is the `-j 1` order, and
       directory creations happen at a point where all earlier writes are done, so the filesystem
       sees the same effective operations in the same order as `-j 1`. That makes the end state
       identical, including same-path overwrites, file/directory name collisions and
       case-colliding names. Only `tracing` line interleaving may differ, and logs are not
       output. `-j` is otherwise inert: `DEFAULT_THREADS_COUNT = max(1, nproc/2)` and the CLI
       `-j` stay as ported; `1` = everything inline (today's code path); `> 1` = writer on. The
       number of helper threads is fixed (1 writer, 1 dropper), so N never changes behavior.
    f. *No deadlocks, no `Shared` panics.* The stage thread only blocks on the queue (submit when
       full, `barrier`, drain). Helper threads never wait on the stage thread and never lock
       anything but the queue and the panic slot, so there is no cycle. The writer never stops
       consuming while installed: every job runs under `catch_unwind` (g), and after the first
       panic it keeps popping jobs and drops them without running them. The writer
       `notify_all`s the condvar after every pop, after recording a panic and when it exits.
       Every stage-thread wait loop (submit, barrier, drain) waits on
       `(queue_has_room / queue_empty) || panicked` and re-checks the slot on every wakeup, so a
       full queue can't hang the stage thread even if the writer dies. No `Shared` value crosses
       to a helper thread (the job enum makes this a type error), so `Shared<T>` keeps its
       panic-on-contention design (Decision 1) unchanged. Lifecycle: `run_stages` installs the
       writer through an RAII guard (`OutputWriterGuard`) *outside* its `java_try`, because
       `java_try` re-raises guard-conflict panics past the `stop_execution()` "finally", which is
       not a `Drop`. The writer is drained at every stage boundary in `run_stages` (so
       `ExportGradle`'s sequential task sees every file) and finished (drain, join, uninstall)
       on the normal path before `stop_execution`. The guard's `Drop` handles the unwind path: it
       drains (runs the queued jobs: they precede the panic in program order, so `-j 1` wrote
       them; after a writer panic they are discarded instead), always joins the thread and
       uninstalls the thread-local (no stale writer for a later executor), and never re-raises:
       if `std::thread::panicking()` it only logs a recorded slot, since `resume_unwind` during
       an unwind aborts the process.
    g. *Errors.* A job runs Java's `try` body under `java_try`. `Exception`s (including raw Rust
       panics, which `from_panic` turns into `RuntimeException`, as on the `-j 1` path) are caught
       and logged in the job, as Java's `save` does. Anything else (an `Error`) goes into a
       first-panic slot; it can't be a `StackOverflowError` (a job body has no recursion, and a
       real Rust stack overflow is a SIGSEGV abort) and can't be a guard conflict (no `Shared`
       in a job). So every catch between a submit point and `wrap_task`
       (`catch (StackOverflowError | Exception)` in `DepthTraversal`, `ProcessClass`,
       `ResourcesSaver.run`; `catch (Exception)` in the batch save loop) lets it through, as in
       `-j 1`. After the first panic the writer discards every remaining job (in `-j 1` an
       `Error` in save k stops the executor, so files k+1.. are never written), and the stage
       thread does no further filesystem mutation: every writer entry point (submit, barrier,
       drain, and the mkdirs slow path, which calls barrier first) checks the slot first and
       re-raises it with `resume_unwind` on the normal path, so it passes through `wrap_task` →
       `terminate_with_error` as in Java, one handoff later. The stage-boundary drain in
       `run_stages` routes a re-raised slot through the same `Error` → `terminate_with_error`
       handling as `wrap_task` (in `-j 1` it escaped the stage's last task), not out of
       `run_stages`. A stage-thread `Error` (`terminate_with_error`, writer not panicked) still
       drains by *running* the queued jobs, which precede it in program order. Re-raise only
       from these normal-path calls, never from `Drop` (f). `DIVERGENCES.md` records: the
       `Error` surfaces one handoff later; if the stage thread hits its own `Error` before
       seeing the slot, that one is reported instead (log only, same files); and the **abort
       loss window**: on a process abort (OOM kill on vlc-size inputs, double panic, SIGSEGV
       stack overflow, `process::exit`) up to 16 MiB of queued files that `-j 1` would already
       have written are lost, so partial output of an aborted run differs. The bound is 16 MiB
       (not 64) to keep that window and the extra RSS small; throughput does not need more
       (h). The dropper (d) follows the same slot rules (a discarded body is leaked, not
       dropped).
    h. *Expected gain is small* (profile, AuroraStore-4.8.1, 42.6 s self time):
       `S_write_file` 0.43 s, `cls_unload` 0.41 s, `S_resource_saver` 0.47 s (mostly not
       offloadable). That is 1–3% wall time. Passes are ~85% (TypeSearch, RegionMaker,
       BlockProcessor, ...) and must get faster single-threaded. Within one method, a pass may
       parallelize a pure local computation (for example the `TypeSearch` candidate search) if it
       reads only `&RootNode` and that method's own data, and takes its result in a fixed order.
       That is a separate per-pass decision, not part of `-j`.
    i. *Files.* new `core/utils/tasks/output_writer.rs` (+ `tasks/mod.rs`: queue, jobs,
       panic slot, `OutputWriterGuard`, `submit`/`barrier`/`finish`/`prepare_parent`);
       `core/utils/tasks/task_executor.rs` (guard outside `java_try`, stage-boundary drain with
       `wrap_task` error routing, finish before `stop_execution`, doc);
       `core/dex/visitors/save_code.rs` (`save_string_file`: `prepare_file` on the stage thread,
       mkdirs via the barrier slow path, then submits `Text` when a writer is active; covers
       `dot_graph_utils.rs`, which is unchanged); `core/xmlgen/resources_saver.rs`
       (`DECODED_DATA`: `make_dirs_for_file` on the stage thread via the same slow path, then
       `Bytes`; `barrier()` before `RES_LINK`); optional (d): `ir/context.rs`
       (`RetiredBodies::retire`); `DIVERGENCES.md` (handoff, error choice, abort loss window);
       new test `crates/jadx-core/tests/parallel_save_test.rs` (j); this section + Decision 1.
       `JadxDecompiler`, `ProcessClass`, `RootNode`, `Ctx`, `Shared` and every pass are
       unchanged.
    j. *Test.* `parallel_save_test.rs` runs `ResourcesSaver` on a synthetic `RES_TABLE` inside a
       `TaskExecutor` at `threads_count` 1 and 4 into two temp dirs and diffs the trees (names,
       file kinds, bytes): sub-files `res/raw/a` (`DECODED_DATA`, a file), then `res/raw/a/b`
       (needs `a` as a directory → `Can't create directory`, aborts the loop), then
       `res/raw/c` (must not exist in either tree); a second case pre-creates a file at
       `res/values` so `public.xml` fails and no sub-file is written; a third pads the queue
       past the bound before the collision. The writer-panic cases are unit tests in
       `output_writer.rs` (a `#[cfg(test)]` job variant that raises an `Error`): later jobs are
       not written, a full queue does not hang submit/barrier, and the guard's unwind path joins
       without re-raising.
21. **Data layout for speed (no caches).** The owner's directive: "caching is cope for a slow design. do
    not add caches and delete all existing caches. instead, redesign it to be faster". This is the
    post-port refactor that the goal line allows ("only after the port passes the test suite"):
    storage and algorithms are redesigned, Java behavior is not. Speed comes from data layout and
    algorithms. The output stays byte-identical (`diff -r` against the
    goldens of the unmodified build), and Java semantics stay: collection order where it reaches
    output or control flow, exceptions, string semantics, and identity. Baseline numbers are
    AuroraStore-4.8.1 at HEAD a92e077: 22.3 s wall, 20.8 s user, 3.13 GB RSS. The biggest cost
    is the per-access `Unit.bodies` hash lookup: 1.46 G lookups, about 2.9 s.
    a. *Dense ID-indexed storage instead of ID-keyed maps.*
       - **IDs.** Every typed ID comes from `Arena::alloc`/`alloc_with`. IDs are dense from 0,
         never reused, and arena index == ID (`ir/arena.rs`). So a map keyed by an ID is a `Vec`
         indexed by that ID. Shared core adds two types next to `Arena` in `ir/arena.rs`:
         `IdVec<I, T>` (`get(id) -> Option<&T>`, where a read past the end is "absent";
         `get_mut`; `insert(id, v) -> Option<T>`, which grows to `id + 1` with the empty value;
         `remove(id)`) and `IdBitSet<I>` (`insert -> bool` with `Set.add` semantics,
         `contains`, `remove`, `clear`, iteration in ascending ID order). A ported file never
         rolls its own.
       - **Scope.** A side table indexed by an ID lives in the scope that owns the arena:
         `RootArenas` for root IDs, `MethodBody` for body IDs, or a local of the pass for
         pass-local data. A body-ID table that a pass builds is sized from `body.<arena>.len()`
         when the visit starts. It is a local, never a field of the pass object, because pass
         objects are re-entered (resolved question 18).
       - **Holes and retired entries.** "Absent" is `None` in an `IdVec<I, Option<T>>`, or the
         sentinel `u32::MAX` in an index column (`const NO_SLOT`). Removing an entry writes the
         hole; slots are never compacted, because IDs are identities. An unloaded method body is
         `None` in its slot (same meaning as today's `Unit.bodies` value `None`).
       - **Linear scans need a measured bound.** A `Vec` scanned linearly replaces a map only
         when the peak entry count *and* the number of scans are measured and small. Count every
         operation that scans, not only the entries. Example: `RetiredBodies` keeps 77 retired
         bodies on AuroraStore, but `retire()` checks the `pinned` map on each of 97,550 calls, and
         `pin_body`/`unpin_body` touch it too. The peak pinned count per unit decides its layout:
         if it is small, use a `Vec<(MethodId, Epoch, count)>`; otherwise the pin counts live next
         to the body slot (`(Epoch, count)` pairs in the slot), indexed by the slot.
       - **Order.** Before changing a map or set keyed by an ID, read every use of the field and
         classify it. Write the result as a comment on the field.
         - `// order: never iterated`: becomes `IdVec` / `IdBitSet`.
         - `// order: LinkedHashMap insertion order`: if the Java collection is a
           `LinkedHashMap`/`LinkedHashSet` and its iteration reaches output or control flow, use
           `IdVec<I, Option<T>>` for lookup plus a `Vec<I>` holding insertion order. Java
           semantics to keep:
           - `put` of a present key keeps its position.
           - `remove` drops the key from the order. Use `retain` when removals are rare; when
             they are frequent, leave the key as a tombstone, skip it on iteration, and compact
             the order list when tombstones reach half of it.
           - re-insert after `remove` appends.
         - `// order: java HashMap bucket order`: if the Java collection is a `HashMap`/`HashSet`
           and it is iterated, its order is bucket order of `JavaHash` (for example `BlockId`
           hash = cid). It stays a `java::util::HashMap`/`HashSet`. An ascending-ID `IdBitSet`
           iterates in a different order, so use it only for membership-only sets.
         - `IdentityMap` (insertion order) with a few entries: a `Vec<(K, V)>` with linear search.
       - **Last resort.** A hash map keyed by IDs is allowed only where the keys are sparse in a
         huge ID space and no owner can hold a column. Write the reason on the field. An `Fx`
         hasher is not a fix for a map that should be dense.
       - **Method bodies (work item W1).** A method can have body entries in more than one unit.
         `get_class_unit` keeps a re-linked class's earlier bodies in the old unit, and
         `link_units` (EnumVisitor, InsnGen, ProcessAnonymous on reload) moves a class onto another
         unit after its bodies were loaded. A reload after the re-link creates a second entry in
         the new unit, and the old unit keeps its key. `enum_visitor.rs` `with_body_unit` and
         `process_variables.rs:223` exist because of this. Entries are never removed from a unit
         (only `insert`). The design handles this case as normal operation:
         - `Unit.bodies: Vec<(MethodId, Option<Box<MethodBody>>)>`, one slot per (unit, method)
           entry, appended at the first entry for that method in that unit. The `MethodId` in
           the slot names the owner, so `BodyKeys`-style key lists can be read from the slots.
           The `Box` stays unless W1 measures that inline storage does not raise RSS: an unloaded
           inline `MethodBody` keeps about 480 B for the whole run (about 90 MB on AuroraStore),
           where a `None` box is freed.
         - Column `RootArenas.method_body_slot: IdVec<MethodId, BodySlot { unit: UnitId, slot:
           u32 }>` holds the *most recent* entry location. It is written in the same operation
           that appends the slot (a location index, not a cache).
         - Lookup `Unit::slot_of(root, mth) -> Option<u32>`: if the column names this unit, use
           its slot, read with `bodies.get(slot)`, and check that the slot's `MethodId == mth`.
           Otherwise scan this unit's `bodies` linearly for `mth`: this is the multi-unit case.
           Always use bounds-checked `get`: the `with_unit` placeholder `Unit` has the parked
           unit's id but an empty `bodies`.
         - `Unit::has_body(root, mth)` = `slot_of(..).is_some()`. This is exactly today's
           `contains_key`: true for a present key even when its value is `None` (unloaded), and
           true for a `body_mut_or_create` entry. `body_of` = `slot_of` then `Some(Some(b))`,
           else the same NPE as today.
         - W1 counts the fallback scans (temporary counter) and reports them. It adds a test
           that loads a class's bodies, re-links it with `link_units`, reloads it, and checks
           `has_body`/`body_of` in both units.
         - Nothing iterates `Unit.bodies` in order except `BodyKeys`, which goes away (W12).
         - *Done (W1).* Measured on the unmodified code: peak pinned `(method, epoch)` per unit
           20 / 24 / 100 (oreo / AuroraStore / antennapod), `retire` 61k / 279k / 192k calls,
           `pin_body` 394 / 3,545 / 2,342, `unpin_body` 0 / 2 / 0. The peak is above 16, so
           `RetiredBodies` is gone: each slot is `BodyEntry { mth, body, pins:
           Option<Box<BodyPins>> }`, and `BodyPins` holds that method's `(epoch, count)` pins
           and its retired `(epoch, body)` list (one or two epochs). `Unit::replace_body` is
           unload/load's `put` + retire. A `MULTI` bit in `BodySlot.slot` (set when a slot is
           appended while the method already has an entry elsewhere) lets a lookup from a unit
           that is not the column's unit answer "absent" without scanning when the method has
           only one entry. When the column names this unit's id but the slot there does not hold `mth`
           (another `Unit` value with the same id, e.g. a test's standalone unit), the lookup falls
           through to the same `MULTI` check and scan, never answers "absent" from the column alone.
           Fallback scans: 0 on all three DEV APKs; `MULTI` appends: 35 on
           oreo, 0 on AuroraStore/antennapod. `Box<MethodBody>` kept (inline not tried).
    b. *Struct-of-arrays.*
       - **When.** A hot loop reads one or two fields over many elements of a global arena, and
         the struct is fat. Examples: `MethodNode` 376 B × 183k, `ClassNode` 560 B × 27.6k,
         `MethodInfo`/`ClassInfo` 112 B. The candidates are whole-program loops
         (`JadxDecompiler.load`, `UsageInfoVisitor.init`) and per-visit checks done for every
         method × about 60 passes.
       - **Not per-body arenas.** A body averages 7.3 blocks, 16.4 insns, 34.4 args and 8.7 SSA
         vars, so it already sits in L1/L2. There the cost is the per-access body lookup (a), not
         the struct width, so do not split `BlockNode`/`InsnNode`/`SSAVar`.
       - **How, without touching call sites.**
         - The column is a `pub` field of `RootArenas` next to its arena, named
           `<arena>_<field>` (e.g. `methods_state`).
         - It is allocated in the same function that calls `alloc` (one helper per arena,
           `debug_assert_eq!` on the lengths). An `IdVec` column filled on first write is fine
           when "absent" is the Java default value.
         - The field leaves the struct. Its accessors (`MethodNode::get_x(root, id)`,
           `set_x`, `contains_x`) keep their names and signatures and read or write the column.
           Callers do not change.
         - Grep for direct field access (`arenas.methods[id].x`) and turn each site into the
           accessor in the same item. If that is more than about 40 sites, leave that field in
           the struct.
         - A `Ctx` gets no new fields for SoA: root columns go through `cx.root`.
       - **Grouping.** Fields read together stay together; split only into hot (read in the loop)
         and cold.
       - **Keep only if faster.** A SoA change stays only if its item's timing improves (min of
         3 runs). Otherwise it is reverted and reported.
    c. *The cache ban.*
       - **Definition.** A cache is any stored value that can be recomputed from other stored
         state and exists only to save time:
         - memo tables filled on first query;
         - lazily built lookup maps;
         - `OnceLock` / `RefCell<Option<..>>` / `Cell` derived data;
         - copies of a collection that already exists elsewhere;
         - snapshots of state that is still reachable;
         - a second representation kept in sync with the first ("fast accumulator replayed into
           the Java map").
       - **Rule.** Adding one is forbidden. The existing ones listed below are deleted (unless
         d says the behavior must stay), and the code is restructured so the cache is not needed.
       - **Not caches:**
         - the single primary storage of some data, even when reorganized (dense, SoA, inline);
         - a location index written in the same operation that places the object (`BodySlot`):
           it names where the object is and is never computed on read;
         - an inverse edge written in the same operation as its forward edge, when the algorithm
           must walk the relation backwards (Java holds such back-references as fields);
         - a name-keyed edge resolved to an ID in the single graph-build pass that Java's own
           init runs at (`ClspGraph` `parent_nodes` next to `parents`). It is written once, never
           on read, and the pass runs after every node exists;
         - scratch buffers local to one algorithm run (e.g. `TypeSearch`'s compiled constraints,
           built at the start of one `search()` and dropped at its end);
         - Java `static final` constants (`LazyLock` statics).
       - **Replacement for each existing cache.** Every row is a W item in e.

         | Cache | Replacement | Item |
         |---|---|---|
         | `ClspGraph.super_types_cache` / `implements_cache` / `implementation_types_cache` (Java `initCache`) | the graph is built in one pass at the `init_cache` point (`root_node.rs:618`, after `add_classpath` and `add_app`), through the final `name_map`: per class in `name_map`, `parent_nodes: Box<[Option<u32>]>` parallel to `ClspClass.parents` (`None` = unresolved; its name is `parents[i].get_object()`, borrowed, so unresolved names stay part of the ancestor relation without a copy), plus the inverse `children` edges (and an inverse map unresolved name → direct children, since Java's `implementsCache` has unresolved names as keys). The same pass adds each unresolved parent name to `missing_classes`, as `fill_super_types_cache` does today. The graph nodes are numbered in `java_cmp` name order (the sort Java runs in `fillImplementsCache`), so a descendant `IdBitSet` iterated in ascending order is Java's `getImplementations` list order with no sort per query. `is_implements` / `get_common_ancestor` / `search_common_parent` = reachability over `parent_nodes`, also matching the unresolved parent names met on the way. `get_super_types` keeps Java's `HashSet<String>` order for its iterating callers (`type_search.rs` `get_wider_types`, `fix_types_visitor.rs:997`): it builds the set per call in `add_super_types` insertion order, then copies it with the copy-constructor capacity (0 / 1 / copy cases as today). `visibility_utils.rs:108` only tests membership. `get_implementation_types` borrows each class's stored `ArgType` | W10 |
         | `NameGenBase` (`name_gen.rs`, `class_gen.rs:177`) | Java's per-NameGen set: at creation the local set gets the static field aliases and inner alias short names, as Java's `addNamesUsedInClass` does (that is Java's single set, not a copy). Two parts are borrowed instead of copied: `CacheStorage.root_pkgs` (7.9M clones today) and the outer `NameGen`. The outer is safe to borrow: `ClassGen` holds it as `&'a NameGen`, so it cannot change while the inner one is alive. `contains_name` = local, then the outer chain, then `root_pkgs`, compared by reference without allocating | W8 |
         | `ResolveMemo` (`usage_info.rs:80`) | none: Java's `root.resolveDirectMethod(rawName, shortId)` per call, with the raw name and short id borrowed instead of cloned. No dependency on W6 | W7 |
         | `TypeSearchState.id_slot` + key→slot `var_info_map` (two indexes over one `Vec`) | one index. The var→slot vector is built from `get_s_vars`, and duplicate equal `SSAVarKey`s are resolved while building, as `LinkedHashMap.put` does (first position, last value). The key map is a build-time local. For a var outside the build list, the Java equals-keyed `get` is kept as a linear scan comparing `SSAVarKey`s against the slots' vars. A temporary counter shows how often that path runs. The compiled constraints are scratch (above), so they stay. `current_type` becomes `enum { Candidate(i), Explicit(ArgType) }` (`set_current_type` and `mark_resolved` store types that are not candidates) | W3 |
         | `OuterUnit.bodies: BodyKeys` | `root.peek_unit(o.id)` + `Unit::has_body` (the parked unit is in root). Verify with a temporary assertion that live and snapshot answers agree | W12 |
         | `IdUseSet` + `keys_in_java_order` + `to_java`, `IdUses.index` (a lazily built `FxHashSet` past 16 entries, `use_set.rs:118`), `UsageInfo.java_sets: OnceLock` | Java's `UseSet` (`HashMap<K, HashSet<V>>` with the content keys `ClassNodeKey`/`MethodNodeKey`/`FieldNodeKey`) is the single store, written directly by the `*_use` methods and iterated directly. Java-equal distinct IDs (duplicate classes) merge exactly as in Java because the store *is* the Java map. It is made fast by W5, not by a second structure | W11 |
         | `ClassNode.mth_info_map` (Java `buildCache`) | no global key: `MethodInfo` is interned per (declClass, shortId) and `ClassInfo` per type, so duplicate `ClassNode`s (same type in two dex files, kept until `fix_duplicated_classes`) share every `MethodInfoId`. `search_method(this, info)` scans `this`'s methods list for `mth_info == info` and returns the *last* match (`HashMap.put` keeps the last). That equals the map because the list never changes between `buildCache` runs (Java assigns `methods` only in the constructor and reload, right before `buildCache`; Rust `get_methods_mut` has no caller). W6 first measures the call count and list lengths | W6 |
         | `BinaryXMLParser.class_name_cache` ← `build_full_alias_class_cache` | no per-file map. One borrowed scan of `root.classes` per lookup, reproducing the map's last-writer-wins result (per class: full name, then alias if different; later classes win) | W15 |
         | `BinaryXMLStrings.cache`, decode part | decode on each `get`; deobfuscator overrides stay as state (d) in an `IdVec<u32, Option<JStr>>`-style dense vector by string id | W16 |
         | `AttributesReader.attr_cache` (java-input) | kept, see d (a miss moves the shared const-pool reader position) | W17 (reverted) |

       - *Done (W10).* Measured on the unmodified code (oreo / AuroraStore / antennapod):
         `get_super_types` from `type_search.rs` 1,541 / 21,095 / 196 calls, from
         `fix_types_visitor.rs` 6,018 / 35,331 / 1,796, from `visibility_utils.rs` 68 / 0 / 0
         (result size max 14 / 28 / 28); `is_implements` 3.34M / 3.87M / 0.52M calls (66% / 83% /
         56% true); `get_implementation_types` 2,972 / 4,864 / 451 calls, 11.2M / 0.97M / 22k
         types in total, max 9,441 / 21,741 / 634 (`java.lang.Object`: a wildcard use type such as
         `? super T` narrows through `getObject()` to every class). Ancestor sets are at most 35
         names over all classes. Layout: `ClspGraph.hierarchy`, CSR parent / child edge arrays
         indexed by node (name order), `cls_node` indexed by `ClspClassId`, missing names as
         `MISSING | id` edges; per-call walks use an inline 48-entry edge set (no heap, no
         all-nodes bitset; 3.9M calls) and a node bitset for descendants. Two findings beyond
         the plan: (1) Java's `fillSuperTypesCache` reuses one `tmpSet` and `clear()` keeps its
         table, so a class's copied set is filled in the order of a table as large as any
         earlier class (in `nameMap` order) needed; a fresh 16-bucket set gives a different
         order for colliding names (seen on oreo, e.g.
         `android.app.BackgroundServiceStartNotAllowedException`). `hierarchy.tmp_table_log2`
         keeps that table length per class (one byte of Java collection state, not a result);
         the test `super_types_order_matches_java` fails without it. `init_cache` gets it by
         running Java's own `tmpSet` loop on one reused `java::util::HashSet` and reading its
         `table_len()`, so the treeifyBin resize (9 names in one bucket of a table under 64,
         below the load-factor threshold) is modelled too (test
         `treeify_resize_of_tmp_set_is_modelled`). (2) The eager
         `Vec<ArgType>` of the implementations cost 3.7% on oreo (11.2M Arc clones, of which the
         candidate loop reads about 1M before `CANDIDATES_COUNT_LIMIT` stops it), so
         `get_implementation_nodes` returns an owned node set and `TypeSearch` maps one node at
         a time (`NarrowTypes`).
       - *Done (W15).* `class_name_cache` / `build_full_alias_class_cache` are gone. Each
         `android:name` lookup scans `root.classes` backwards. That reproduces the map's
         last-writer-wins result. The scan is O(lookups x classes), where the map was
         O(XML files x classes), so a manifest with many components costs more as it grows. This
         is a known algorithmic regression and not neutral. It only runs when the writer supports
         metadata, which means `--output-format json`. The scan does not allocate: it compares
         `ClassInfo::get_full_name_ref` (borrowed) and then
         `ClassInfo::alias_full_name_equals`. That second check matches the name from its end
         against the borrowed alias short names, `'.'` separators and the parent's alias name or
         package, so it never builds `make_alias_full_name`. Lookups / misses / classes measured
         with a temporary timer: oreo 13 / 9 / 3,243, AuroraStore 237 / 189 / 15,568, antennapod
         271 / 225 / 12,076. Total scan time with the borrowed comparison: 0.24 / 23.6 / 19.7 ms.
         The first cut of the scan (cloned full name plus `get_alias_full_name`) took 1.4 / 72.6 /
         73.0 ms. Both scans returned the same class on every lookup (checked with an assertion).
         AuroraStore JSON, min of 3: wall 21.16 s, user 19.96 s, RSS 2,699,396 KB, against
         21.31 s / 20.00 s / 2,699,472 KB before W15. Output is byte-identical (java and json).
       - **Measured gain.** The cache removals are worth under about 0.5 s together. They are done
         because of the directive. Each one must not be slower than the code it replaces; if it
         is, fix the replacement's layout or algorithm, never by bringing the cache back.
    d. *Java-original caches whose behavior stays.* These hold state that cannot be recomputed,
       or their identity is observable. They keep their behavior and their Java names:
       - `CodeVar.cachedVarNode` (`code_var.rs:24`). Its value is identity: every reference in
         the code metadata shares one `VarNode` (`ptr_eq`). Building a fresh one per call changes
         identity-based results.
       - The finally-extraction traverser cache (`traverser_global_common_state.rs`,
         `recovered_from_cache_traverser_state.rs`). It is algorithm state:
         `MergePathActivePathTraverserHandler` branches on the runtime class
         `RecoveredFromCacheTraverserState`, so removing it changes the algorithm.
       - `BinaryXMLStrings` override entries (`put` from the deobfuscator). These are semantic
         state that nothing can recompute. Only the decode memo goes (W16).
       - `InfoStorage` interning of `ClassInfo`/`MethodInfo`/`FieldInfo`. It is the ID allocator
         and gives `==` identity and identity-hash order.
       - `CacheStorage.rootPkgs`. This is data computed by `RenameVisitor`, not a memo; only the
         copies of it go (W8).
       - The `ICodeCache` / `IUsageInfoCache` implementations (`api/impl_/*code_cache.rs`,
         `api/usage/impl_/*`). They are public plugin API types. The CLI installs `NoOpCodeCache`
         / the empty usage cache as Java does. Keep the types, never add uses.
       - `synchronized_region_maker.rs` `cache_set`. It is a visited set (algorithm state)
         despite the name.
       - `AttributesReader.attrCache` (java-input, W17 reverted). A miss runs
         `constPool.getUtf8`, which moves the const pool's `data` position. In
         `ConstPoolReader.resolveMethodCallSite` that same `data` reader is the one `loadOne` is
         reading the BootstrapMethods attribute from, so the cache hit is what keeps the reader
         position correct. Without it, 7 bridge tests regressed (java-input `invokedynamic`:
         `DataReader` index out of bounds). Whether a lookup hits is Java state, so the map stays.

       Java-original caches that are pure derived data have no semantics beyond their query
       results: `ClspGraph.initCache`, `ClassNode.buildCache`, `BinaryXMLParser.classNameCache`.
       They are replaced (c), but the replacement must give the
       same answers and the same order:
       - `getImplementations` keeps the name-sorted list, and its keys include unresolved names.
       - `getSuperTypes` keeps the bucket order of the Java `HashSet<String>` copy, including
         the unresolved parent names, because `TypeSearch` and `FixTypesVisitor` iterate it.
       - `mthInfoMap` keeps last-put-wins per class, including for duplicate classes that share
         `MethodInfo`s.
       - `ClspGraph` resolution happens after every class is added, through the final
         `name_map` (an app class can shadow an android.jar class, and a parent can be a later
         app class).
       Any other cache found later follows c unless it fits one of the reasons above; add it
       here with its reason.
    e. *Work order and protocol.*
       - **Order.** Phase A: W0 core types, W1 body slots, W2 hot body borrows, W4a/W4b
         borrowed type getters, W5 `java::util::HashMap` node arena, W3 TypeSearch state, W9
         attribute storage, W19 `Shared` guards. Phase B: W6 `mth_info_map`, W7 `ResolveMemo`,
         W10 clsp graph, W12 `BodyKeys`, W13a root ID maps, W13b `TypeUpdateInfo`, W14 block
         sets, W8 `NameGenBase`, W15/W16/W17 XML and java-input caches, W18 hot `MethodNode`
         column. Phase C, after W5 has landed and been measured: W11 use sets.
       - **Measure before choosing.** Where an item gives a count to measure (call counts, list
         lengths, peak sizes), measure it with a temporary counter on the unmodified code
         first, and pick the layout from the numbers. Put the numbers in the report.
       - **One agent per item.** Each item touches only its files.
       - **Per item:**
         - run the module tests;
         - run the 3 iteration APKs under the memory cap, then `diff -r` against
           `target/tmp/golden/<N>`;
         - time AuroraStore, min of 3 runs: wall, user and max RSS, with no other
           cargo/rustc/jadx-rs/java process running;
         - put the numbers in the report.
       - **Temporary instrumentation.** Counters, `Instant` timers and assertions are removed
         before the item ends.
       - **Output change.** If an item changes output, it is wrong: fix it or revert it. Never
         "accept" new goldens.
22. **Deterministic parallel decompilation (evaluated, rejected).** The question: can class
    processing itself run on `threads_count` workers, as Java's `DecompilerScheduler` batches do,
    with output byte-identical to `-j 1` for every thread count and every schedule? **Decision:
    no. Decision 1 and 20a/20b stand; 20c–g (output writer) stays the only `-j` parallelism.**
    The design below is the smallest one that could guarantee byte-identity. It is recorded so
    nobody re-derives it, together with the measurements (worktree `wf/par` at aaf32d6, unmodified
    release build, temporary instrumentation since removed) that show it can't pay off.
    a. *Output depends on batch order.* The serial program with the batch list reordered
       (instrumented run, diffed against the `-j 1` golden): oreo reversed 75/1690 source files
       differ; AuroraStore reversed 920/9206, shuffled 415/9206; antennapod reversed 151. These
       are real code changes, not formatting: other classes' methods renamed at different times
       (`override_method_visitor`/`enum_visitor` `set_alias`, e.g. `getCurrentState` vs
       `getState`), `throws` clauses inferred from callees and spread to callers
       (`MethodThrowsVisitor`, ~430 diff lines on AuroraStore), different type inference,
       variable names and inlining. Never unloading classes (each class processed once) changes
       23 oreo files, so re-processing after unload is output-relevant too. Consequence: no
       "deterministic but different order" scheme (dependency-sorted batches, per-class
       isolation, fixed sharding) can match the golden. A parallel run must reproduce exactly
       the cross-class effects of the serial batch order, i.e. be serializable *in batch order*.
    b. *What the batches share.* Writes during the decompile phase (after pre-decompile),
       AuroraStore / oreo:
       - unit checkout (`with_class_unit` take/put, including dependency classes re-processed in
         later batches): 1.04M / 208k;
       - other-class `MethodNode` 52.4k / 3.8k (`add_used`/`set_use_in` from InlineMethods,
         `MethodInlineAttr::inline_not_needed`, `MethodThrowsVisitor` attrs,
         `add_debug_comment`), other-class `ClassNode` 14.7k / 1.1k (usage lists, lazily built
         `ClassTypeVarsAttr` in `type_utils.rs`), other-class `FieldNode` 14.6k / 1.5k;
       - `MethodInfo`/`FieldInfo`/`ClassInfo` aliases 586/–/8 and 1150/1902/120 (the rename
         diffs of a);
       - new interned root IDs: 1834 `MethodInfo` + 2 `ClassInfo` on AuroraStore
         (`ConstructorVisitor::process_invoke` → `method_info::from_details`, depends on the
         inferred instance type; codegen `ClassInfo`). Decode-time interning finishes in
         pre-decompile only in the dedup sense: every decode-time `InfoStorage` lookup during
         decompilation hits an existing entry, so the "pre-intern pass" idea adds no new IDs
         up front. The remaining new IDs are data-dependent and can't be moved earlier;
       - root arena appends on every class (re)load, even when nothing new is interned:
         `field_info::from`/`from_ref` and `method_info::from_details` allocate the arena slot
         *before* `InfoStorage` dedups it, so a reload appends a throwaway slot each time
         (AuroraStore: 381,976 `FieldInfo` slots in 4453 batches, 4697 `MethodInfo` slots in
         1417 batches, of which 1834 are kept). Arena indices are identity hashes
         (`identity_hash_stand_in`), so the append order is shared, ordered state;
       - the root column `arenas.method_body_slot`: `Unit::put_body` writes it on the first
         body entry of a method in a unit (`MethodNode::load`, `body_mut_or_create`), so even
         unit-private body storage writes root;
       - `ErrorsCounter` 564 / 90, ObjectIdentity counter ~40: easy (per-batch buffer, merged
         in batch order);
       - `Shared::get` interior mutation, invisible to arena tracking: `SectionReader` cursor
         (1.6M), `AccessInfoData` (1.2M), `TypeCompare`, `PackageInfoData`,
         `MethodThrowsAttr`, `MethodOverrideAttr`, `ICodeCache`, and `JadxDecompiler` itself
         (the batch closure reaches root through `this.get()`).
       `ConstStorage`, code cache, packages and gradle had no conflicts.
    c. *The design that would be required.* Phase 1 serial: load, pre-decompile, scheduler
       (unchanged). Phase 2: worker k runs batch k speculatively against a versioned view of
       all root state (arenas, `Shared` interiors, unit slots incl. method bodies), recording
       every read and buffering every write; batches commit strictly in batch order; a batch
       whose read set intersects a write of an earlier batch committed after its start is
       discarded and re-run. Per-batch error/warning/counter buffers merge at commit. That is
       serializable in batch order, hence equal to `-j 1` — but only if *every* shared access is
       tracked. The scope is every function reachable with `&mut Ctx` or `&mut RootNode`, not a
       countable list of sites: grepping `&mut RootNode` finds 622 lines in 161 files outside
       tests, but `Ctx` carries `cx.root: &mut RootNode`, so each of the ~1600 `&mut Ctx`
       functions (every pass, codegen, class load) can write root without the type appearing in
       its signature (`cx.root.arenas.methods[..]` writes, `MethodInfo::set_alias`,
       `InfoStorage` interning, arena appends, `method_body_slot`, `Shared` interiors). Add every
       `Arena` read, every `Shared` interior mutation, and rollback of `MethodBody` state
       (including pins and retired bodies) held in units. One missed site is a
       silent schedule-dependent output change, which a shuffled-schedule test finds only
       probabilistically. "Frozen shared view + per-class mutable state" does not exist here:
       ~50% of batches touch a class that another in-flight batch also processes (deps are
       re-processed in later batches), and other-class node writes are read by later batches and
       visible in output (b). `Shared<T>` would have to become a real lock *and* a versioned
       cell; deadlock freedom would need a global lock order over arbitrary pass code.
    d. *Why it can't pay off.* Scheduler output: 5836 batches on AuroraStore (median size 1,
       p99 16), 1192 on oreo, 2893 on antennapod; the largest batch is 1–7% of the time.
       Re-processing after unload is ~36% of per-class time (AuroraStore 7583 of 21922 runs;
       most classes are processed 2–3 times). A batch "touches a unit last written by" an
       earlier batch when its first check-out of that unit comes after the earlier batch's
       check-out. That covers two cases, measured separately (second instrumented run):
       - *true unit read-after-write*: the class is still loaded when touched (a dependency
         processed with `codegen = false` in batch j stays at `PROCESS_COMPLETE`, and batch k
         generates code from that loaded state, or reads its bodies). Batch k depends on batch
         j's passes, so this is a real dependency;
       - *reload*: the class is `NOT_LOADED`/`GENERATED_AND_UNLOADED` or flagged
         `CLASS_UNLOADED`/`CLASS_DEEP_RELOAD` (`process_class.rs` unloads after codegen), so
         batch k rebuilds the bodies from dex. It depends only on node and root state, and a
         per-batch private unit would remove the overlap. Even then it is not fully private:
         pinned/retired bodies, `code_vars` and the `method_body_slot` column survive unload.
       Batches with a conflict at distance d (AuroraStore / antennapod / oreo):
       | conflict | d < 4 | d < 8 | any |
       |---|---|---|---|
       | unit, true read-after-write | 41 / 34 / 41% | 49 / 41 / 48% | 83 / 81 / 66% |
       | unit, reload only | 0.7 / 1.4 / 1.1% | 1.0 / 1.8 / 1.8% | 46 / 54 / 36% |
       | nodes | 12 / 17 / 18% | 18 / 24 / 28% | 99 / 98 / 99% |
       | info/intern/alloc (excluded from every model below) | 75 / 81 / 75% | 76 / 82 / 76% | 79 / 82 / 80% |
       Reload overlap happens at long distance (a class reloaded long after it was generated),
       where the earlier batch has committed anyway. Nearly every near-distance unit conflict is a
       true read-after-write. Simulated in-order-commit execution with the measured per-batch
       times and conflict distances, decompile phase only:
       | model | Aurora N=4 | Aurora N=8 | antennapod N=8 | oreo N=8 |
       |---|---|---|---|---|
       | no conflicts (ideal) | 3.95x | 7.75x | 7.77x | 6.54x |
       | speculate, abort on conflict | 0.91x | 1.00x | 1.15x | 0.77x |
       | unit deps known up front, abort on the rest | 1.18x | 1.22x | 1.39x | 1.15x |
       | perfect prediction | 1.23x | 1.28x | 1.48x | 1.17x |
       | same three, reload overlap removed (private unit per batch) | ±0.01x of the rows above | | | |
       | node+root only (*all* unit conflicts ignored), speculate | 1.39x | 1.39x | 1.40x | 0.97x |
       | node+root only, perfect prediction | 1.77x | 1.96x | 1.81x | 1.39x |
       The node+root-only rows are not reachable: they drop the true unit dependencies, which a
       byte-identical run must honor. They are an upper bound for the decompile phase. With the
       phase split (pre-batch 10–18%, batches 79–87%, after 3%) the best reachable
       byte-identical whole-run gain is 1.13–1.34x, and even the unreachable bound is about
       1.3–1.7x. Both are measured *before* the cost of read/write tracking on every root
       access, which a realistic implementation pays on the hot path of every pass, and they
       optimistically leave out the info/intern/alloc conflicts. Real speculation lands at
       ~1.0x or slower. The decision rests mainly on (c): the tracking cost and the risk of
       missing a site. A missed site is a silent schedule-dependent output change, and the
       scope is everything reachable from `&mut Ctx`. Even if tracking cost nothing, the
       reachable bound is small. Memory was not the limit: per in-flight batch
       median ~100–220 KiB, max 26–57 MiB, so 8 in flight adds < 0.5 GB.
    e. *Golden timings* (`-j 1`, min of 3, wall / user / max RSS; every APK but mini exits 3,
       "finished with errors", as in the unmodified build): oreo 3.78 s / 3.49 s / 0.60 GB,
       AuroraStore 17.00 / 14.64 / 2.50 GB, antennapod 11.90 / 9.92 / 1.83 GB, newpipe 18.33 /
       16.21 / 2.35 GB, vlc 43.04 / 37.41 / 5.40 GB. Repeat runs matched the golden byte for byte.
    f. *Do instead* (each keeps `-j 1` output identical, each a normal section-21-style item;
       items 1–3 are handed off as the item list of this evaluation): (1) look up before
       allocating in `field_info::from`/`from_ref` (AuroraStore allocates ~382k throwaway
       `FieldInfo` slots that nothing references); (2) the same in
       `method_info::from_details` (~2.9k throwaway `MethodInfo` slots). Both are
       output-neutral only if the identity hashes (arena indices) of live entries don't
       shift, so check with `diff -r` on the goldens and revert on any difference. **Items 1
       and 2 done:** `find_field`/`put_field` and `find_method`/`put_method` in `InfoStorage`;
       output identical on all six goldens at `-j 1` and default; AuroraStore max RSS
       2.60 → 2.50 GB, antennapod 1.90 → 1.83 GB, wall within noise (`method_info::from_ref`
       is unchanged, it was not part of item 2); (3) 20d,
       deferred body drop, measured first. Its drop site is now `Unit::replace_body` /
       `put_body` (section 21; `RetiredBodies::retire` no longer exists). Not an item: faster
       serial passes in general (82% of time is inside `ProcessClass`). That needs its own
       profile-driven speed round. Re-processing is Java behavior and output-relevant, so it
       stays.
    g. *Re-opening this.* Only if the batch-order dependence of a goes away (it won't while the
       port is faithful: Java's own `-j` output varies with scheduling for the same reasons).
       Re-check with the reordered-batch experiment first: if reversing the batch list still
       changes output, this section stands.
23. **Memory layout (peak RSS).** The owner's goal: lower peak memory (max RSS) with output
    byte-identical to the goldens of the unmodified build ("no drop in accuracy") and no CPU/wall
    regression beyond noise. The rules of 21 apply unchanged: no caches or memo tables; layout
    only (dense IDs, exact capacities, smaller structs, boxing rare fields, freeing what Java
    would no longer reach); ported logic stays as it is. This section records the measurements
    (worktree `wf/mem` at c74fb6d, temporary instrumentation since removed) and the plan.
    a. *Goldens and baseline* (unmodified release build, `target/tmp/jadx-rs-baseline`, goldens
       `target/tmp/golden/<N>` at `-j 1`; min of 3, wall / user / max RSS; every APK but mini
       exits 3, as before; every repeat run and every default-`-j` run matched the golden):
       | APK | `-j 1` | default `-j` |
       |---|---|---|
       | oreo-a11y | 3.60 s / 3.48 s / 638,472 KB | 3.54 / 3.48 / 648,860 |
       | AuroraStore-4.8.1 | 16.43 / 14.61 / 2,448,084 | 15.94 / 14.52 / 2,488,244 |
       | antennapod-3.12.3 | 10.72 / 9.79 / 1,789,912 | 10.36 / 9.85 / 1,829,152 |
       | newpipe-0.29.1 | 17.81 / 16.17 / 2,282,244 | 17.22 / 16.22 / 2,330,736 |
       | vlc-3.7.2 | 41.63 / 37.22 / 5,200,764 | 40.93 / 37.33 / 5,225,784 |
       | mini | 0.10 / 0.08 / 102,820 | 0.10 / 0.08 / 108,792 |
       The default `-j` costs 10–40 MB more RSS (the 16 MiB writer queue, 20c, and its thread).
    b. *How to profile (heaptrack 1.5 pitfalls).* Build without the mimalloc `#[global_allocator]`
       (temporary edit), `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only
       RUSTFLAGS=-Cforce-frame-pointers=yes --target-dir target/prof`. glibc malloc gives about the
       same RSS (AuroraStore 2.52 GB vs 2.49 GB with mimalloc). Plain `heaptrack <cmd>` does not
       work here: `heaptrack_interpret` is OOM-killed at the 8 GB cap even on oreo (the AuroraStore
       run too, both before the app finished), and with line tables it needs ~60 s even for
       mini.apk (DWARF symbolization). On a recorded raw stream it also blows up past 8 GB at
       a fixed point (~437 MB of decompressed AuroraStore stream, ordinary `+`/`-` lines), so
       `heaptrack_print` is unusable for these inputs. What works: `heaptrack -r` (record only)
       of a copy with `objcopy --strip-debug` (client RSS 2.79 GB for AuroraStore, raw file
       1.36 GB zstd; antennapod 0.94 GB), then a small stand-alone analyzer of the raw text
       stream (`t <ip> <parent>` builds the trace tree, indices from 1; `+ <size> <trace>
       <ptr>`, `- <ptr>`, all hex; `m` lines give the module base): pass 1 tracks the live
       total and the event index of the peak, pass 2 stops at that event and aggregates the
       live allocations per trace; stacks are symbolized with `llvm-symbolizer --inlining`
       against the line-table binary (`ip - base - 1`). Count `alloc<..Id, T>@ir/arena.rs` frames
       as "arena buffer of T". Use the same min-of-3 timing protocol as 21e.
    c. *What is live at the peak.* The peak is at the end of the source stage, just before
       teardown: AuroraStore 2,378.7 MB heap in 15.37M live allocations at event 584M of 601M
       (300M allocations, 18.6 GB in total over the run); antennapod 1,744.9 MB, 11.0M
       allocations, at event 390M of 402M. Memory only grows during the source stage. Per owner,
       AuroraStore (antennapod in parentheses):
       - **Per-body arenas: 1,440 MB (1,015 MB), 60% of the peak.** Arena buffers of `InsnArg`
         335 MB, `InsnNode` 322, `BlockNode` 273, `SSAVar` 164, `CodeVar` (unit arena) 150,
         `AbstractRegion` 136, `IfCondition` 48, `LoopInfo` 11. Element sizes: `BlockNode` 352 B,
         `InsnNode` 160, `SSAVar` 152, `AbstractRegion` 136, `InsnArg` 80, `CodeVar` 72,
         `MethodBody` 480 (+42 MB of `Box<MethodBody>` on AuroraStore), `JList` 32, `BitSet` 40,
         `AttrNode` 40, `TypeInfo` 64.
       - **Why so many bodies.** At the end 87,042 of 98,533 methods are loaded (antennapod
         61,115 / 70,399; vlc 181,208 / 224,504), all in classes in state `PROCESS_COMPLETE`.
         A dependency class that already had its own codegen (`GENERATED_AND_UNLOADED`) is
         processed again by a later class (`process(dep, false)`), and nothing unloads it after
         that. Java does exactly the same, so this retention is faithful and stays (output
         depends on it, 22a).
       - **Capacity slack (held longer than Java: Java's objects are exact-size).** Body arenas
         grow by doubling and are never trimmed: capacity 1,275 MB vs 909 MB used on AuroraStore,
         886 vs ~631 MB on antennapod, 2,791 vs ~1,991 MB on vlc. Unit `code_vars`: 2.09M slots
         for 1.46M used (vlc 4.88M / 3.38M).
       - **Dead objects (Java would have collected them).** Arenas are append-only, so a removed
         object keeps its slot and its heap until the body is dropped. `SSAVar`: 743k in the
         arenas, 293k in `sVars` (vlc 1.64M / 627k). `CodeVar`: 1.46M in unit arenas, 241k
         referenced by a live `sVars` entry (antennapod 1.01M / 173k, vlc 3.38M / 526k). Of
         AuroraStore's dead CodeVars, 653k belong to earlier loads of a unit whose bodies were
         all unloaded at some point (no loaded or retired body left: a generation boundary;
         vlc 1.31M), 62k come from `InitCodeVariables.rerun` (vlc 103k), and the rest from SSA
         vars removed or replaced while the body was loaded. `InsnNode`: 1.37M in the arenas,
         380k directly in block lists (the rest is wrapped insns, region-held insns and dead
         copies; not separated). Blocks are nearly all live (614k of 630k).
       - **Type-inference bounds 160 MB (~100 MB):** `Shared<dyn ITypeBound>` 76 MB (1.2M
         objects), the `TypeInfo.bounds` `LinkedHashSet`s 74 MB (1.17M allocations: heads,
         links and entries per non-empty set), `merge_phi_bounds` 8 MB. Java keeps these too
         (bounds are cleared only by `resetTypeAndCodeVar`), so the gain is representation only.
       - **Attributes:** `JadxCommentsAttr` 55 MB on AuroraStore (76k `EnumMap`s of 720 B: the
         port's `EnumMap` allocates `Vec<Option<HashSet<JStr>>>` with one 120 B slot per
         `CommentsLevel` up front; Java's `EnumMap` array is ~40 B), 6 MB on antennapod;
         `MethodDetails` attrs 15 MB (262k), `MethodThrowsAttr` 16.5 MB, attribute storage
         vectors 36 MB.
       - **Root / load phase ~370 MB (~330 MB):** `MethodNode` arena 52 MB (400 B × 98.5k, cap
         131k), `MethodInfo` arena 29 MB + its strings (name, short id, ...) ~50 MB, `FieldNode` 9
         MB (antennapod 38 MB), `InfoStorage` method/field maps 17 MB, clsp (android class set)
         82 MB, `DexCodeReader` per method 20 MB, `AccessInfo` 8 MB, dex and zip buffers 22 MB
         (antennapod 31 MB), debug-info names 12 MB. vlc root arenas: methods cap 105 MB for 90
         MB used, method_infos 59 / 37 MB.
       - **Not significant at the peak:** code output buffers (~20 MB transient,
         `SimpleCodeWriter`), resources/XML (resource stage runs and frees before the peak), the
         output writer queue (`-j 1`: none; default: ≤ 16 MiB), retired bodies (77 on
         AuroraStore, 1,567 on vlc).
    d. *Churn* (allocation count over the AuroraStore run; speed, not peak): `java::util`
       `HashMap::with_capacity` 24M (11.5M `BitSet`s in `live_var_analysis.process_live_info`),
       `JStr::from` 20M (6.2M + 3.1M `replace` in `Utils.cleanObjectName`), `JList::with_capacity`
       19.5M (5.2M in `BlockNode::new`), `Shared::new` 16.7M (5.3M `ArgsInfo` in
       `CodeShrinkVisitor.shrinkBlock`, 3.2M type bounds, 2.5M `TypeUpdate` lambda callbacks,
       2.25M `ArgsListUpdateCallback`), `IRegion.getSubBlocks` fresh lists 11.7M (+3.4M
       `IfRegion`), dominator tree 9.4M, `MethodUtils.processMethodArgsOverloaded` 3.7M,
       `TypeUpdateInfo.requestUpdate` 2.5M. These are candidates for a later speed round
       (borrowed/iterator getters per 21), not for this one.
    e. *Rejected.* (1) Compacting a body (renumbering arena IDs to drop dead slots): body IDs are
       identities (`BodyRef` epochs, pins, `identity_hash_stand_in` order, IDs held in
       attributes), every ID-holding field of every body struct would need a remap, and one
       missed holder is silent corruption. (2) Freeing a removed object's heap at the Java
       "remove" call (`removeSVar`, insn removal): removal from a list is not unreachability;
       Java code can still hold the object. (3) Unloading `PROCESS_COMPLETE` dependency classes
       early: output-relevant (22a). (4) `Vec::shrink_to_fit` for 1: mimalloc's `realloc`
       returns the same block when the new size is at least half the old one, which a doubled
       `Vec` always satisfies, so it frees nothing; copy into an exact-capacity `Vec` instead.
    f. *Plan* (biggest expected saving first; each item is a 21e-style item: one agent, module
       tests, `diff -r` on all six goldens at `-j 1` and default, min-of-3 AuroraStore and vlc
       wall / user / RSS, revert on any output change):
       - **M1. Exact-capacity body arenas for retained bodies.** `ir/arena.rs`:
         `Arena::shrink_exact()` (when `capacity > len`: move the items into
         `Vec::with_capacity(len)`); `ir/context.rs`: `Unit::compact_bodies()` runs it on every
         arena of every loaded body in the unit and on `code_vars`; `core/process_class.rs`:
         call it where a class is left loaded: after the passes when `codegen == false` (the
         `Ok(None)` exit) and after codegen when `DONT_UNLOAD_CLASS` keeps the class. Bodies
         that codegen unloads right away are not touched (no copy cost for them). Prototype
         (since reverted): output identical; AuroraStore `-j 1` RSS 2.43 → 2.13 GB (−300 MB),
         vlc 5.20 → 4.54 GB (−670 MB), wall/user unchanged within noise. Optional: the same
         once for the root arenas after `JadxDecompiler.load` (vlc ~40 MB, AuroraStore ~25 MB).
       - **M2. Smaller body structs.** `jadx-java` `BitSet` (40 B) → boxed words + `u32`
         words-in-use + flags (24 B); `BlockNode` (`block_node.rs`): three bitsets (−48 B),
         `CleanSuccessors::Own(JList)` → boxed (−24 B); `SSAVar` (`ssa_var.rs`):
         `used_in_phi: Option<JList>` → `Option<Box<JList>>` (−24 B); `MethodBody`
         (`ir/context.rs`): rarely used arenas (`insn_containers`, `handlers`, `try_blocks`,
         `loops`) in one `Option<Box<..>>` (−~90 B). Check each size with a
         `const _: () = assert!(size_of::<T>() == N)` next to the struct. Expected: vlc ~150 MB
         (1.28M blocks × 72 B, 1.64M SSA vars × 24 B, 181k bodies), AuroraStore ~70 MB.
       - **M3. CodeVar generations.** `ir/arena.rs`: an `Arena` variant with an ID base
         (`items[id - base]`; `reset_keep_ids()` drops the items and sets `base = next id`,
         so a `CodeVarId` is never reused and the identity-hash order is unchanged, and a stale
         ID panics instead of aliasing); `ir/context.rs`: after `MethodNode.unload`'s
         `replace_body`, when no slot of the unit has a loaded body or a retired body, reset
         `code_vars`. First, check with a temporary assertion that no `CodeVarId` outside a body
         survives that point (`InsnTree` copies in `MethodInlineAttr`, `DeclareVariablesAttr`,
         `VarNode`). Expected: AuroraStore 653k CodeVars (~70 MB with their `ssa_vars` lists),
         vlc 1.31M (~145 MB). The rerun and removed-SSA-var garbage stays (needs reachability).
       - **M4. `TypeInfo.bounds` as a small inline vector.** `type_info.rs` (+ readers in
         `type_inference_visitor.rs`, `fix_types_visitor.rs`, `type_search.rs`): Java's
         `LinkedHashSet` has insertion order and `equals` de-duplication, which a vector with a
         linear `equals` check gives exactly. First measure the bounds count per var (peak and
         distribution; 21a linear-scan rule). `TypeInfo` shrinks from 64 B. Expected:
         AuroraStore ~60 MB, vlc ~130 MB (most of the 74 MB of set storage; the
         `Shared<dyn ITypeBound>` objects stay, they are shared across vars).
       - **M5. Sparse `EnumMap`.** `jadx-java/src/java/enum_map.rs`: `(ordinal, value)` pairs
         sorted by ordinal (iteration order = Java's ordinal order) instead of one `Option<V>`
         slot per constant allocated up front. Expected: AuroraStore ~45 MB (`JadxCommentsAttr`),
         antennapod ~5 MB; scales with the number of methods that get debug comments.
       - **M6. Root strings.** `MethodInfo` name / short id / raw full id are separate `JStr`
         allocations per info (AuroraStore ~50 MB with `make_short_id`): build the short id and
         full id strings once per info without intermediate copies and keep exact capacities;
         interning to small IDs only where the arena owner already de-duplicates (`InfoStorage`).
         Expected: AuroraStore ~20–30 MB, vlc ~40–60 MB. Lowest priority.
       Together M1–M5 are about −30% of peak heap: AuroraStore ~2.45 → ~1.9 GB, vlc ~5.2 → ~4.1
       GB. M1 alone is more than half of that.
    g. *Outcomes* (min of 3 at `-j 1`, wall / user / max RSS; output `diff -r`-identical to all
       six goldens at `-j 1` and default `-j`; `cargo test -p jadx-core` passes):
       - **M1 done.** `Arena::shrink_exact` (`ir/arena.rs`), `MethodBody::shrink_arenas` and
         `Unit::compact_bodies` (`ir/context.rs`), called in `ProcessClass.process`
         (`core/process_class.rs`) at the `Ok(None)` exit and after codegen when
         `DONT_UNLOAD_CLASS` keeps the class. AuroraStore 16.12 / 14.49 / 2,447,676 KB →
         15.99 / 14.60 / 2,131,852 (−316 MB, −12.9%); antennapod 10.76 / 9.83 / 1,790,796 →
         10.64 / 9.87 / 1,537,592 (−253 MB, −14.1%). Single runs: vlc 5,200,764 → 4,540,552
         (−660 MB), newpipe 2,282,244 → 1,967,064, oreo 638,472 → 564,536, mini unchanged. User
         time +0.4–0.8% (noise), wall slightly lower. The optional root-arena trim was not done:
         root arenas (`method_infos`, `methods`, ...) keep growing after `load` (methods and infos
         resolved during decompilation), so an exact buffer would double again on the next push
         and could end above the baseline capacity; it needs a measurement of post-load growth
         first.
       - **M2 done.** `jadx-java` `BitSet`: `words: Box<[u64]>` (exact length, Java's `long[]`:
         growth and `trimToSize` copy like `Arrays.copyOf`, `clone` copies the trimmed slice
         directly) and `words_in_use: u32`, 40 → 24 B. `BlockNode` 352 → 288 B (three bitsets,
         `CleanSuccessors::Own(Box<JList>)`: the unboxed enum was 24 B, not 32, so −16 B there).
         `SSAVar` 152 → 128 B (`used_in_phi: Option<Box<JList>>`). `MethodBody` 480 → 392 B:
         `insn_containers`, `loops`, `handlers`, `try_blocks` moved into
         `rare: Option<Box<RareArenas>>`, reached through `MethodBody::rare()` (readers: they
         hold an ID, so the box exists) and `rare_mut()` (creates it on first use); call sites
         rewritten mechanically (`cx.body().handlers[h]` → `cx.body().rare().handlers[h]`).
         `const` size assertions next to each struct. AuroraStore (base / M1 / M2, measured
         interleaved): 16.82 / 14.55 / 2,447,100 → 16.55 / 14.65 / 2,135,092 → 16.36 / 14.60 /
         2,069,132 (−66 MB vs M1, −3.1%; −378 MB vs base); antennapod 11.07 / 9.87 / 1,784,940
         → 10.94 / 9.95 / 1,536,444 → 10.83 / 9.88 / 1,486,424 (−50 MB vs M1, −3.3%; −299 MB
         vs base). Single runs vs M1: vlc 4,540,552 → 4,388,896 (−152 MB), newpipe 1,967,064 →
         1,907,340, oreo 564,536 → 551,660. Wall and user time unchanged within noise (wall
         slightly lower). `cargo test -p jadx-java` passes too.
       - **M3 done.** `ir/arena.rs`: `GenArena<I, T>` (`items[id - base]`; `reset_keep_ids()`
         drops the items and the buffer and moves `base` to the next ID; an ID below `base`
         panics with "GenArena: stale ID"). `ir/context.rs`: `Unit.code_vars` is a `GenArena`;
         `Unit::reset_code_vars_if_no_body()` resets it when `code_vars` is non-empty and no slot
         has a loaded body or a retired one (scanned from the end: unload runs in slot order).
         `core/dex/nodes/method_node.rs`: called in `MethodNode.unload` right after
         `replace_body`. Holder check: every `CodeVarId` lives in a body of the same unit
         (`SSAVar.code_var`, `DeclareVariablesAttr` on regions; an anonymous class in another unit
         gets a stand-in CodeVar there, `insn_gen.rs` `CodeVarState`); `VarNode` holds none.
         The one holder outside the unit's bodies is `ForeignSsaVar.code_var` of an `InsnTree`
         (`MarkMethodsForInline` / `ExtractFieldInit` / `InlineMethods` write-back, all after
         `InitCodeVariables`), stored in `MethodInlineAttr` / `FieldInitInsnAttr`: pinned
         attributes, which outlive the body as in Java, where the stored insn's
         `RegisterArg -> SSAVar -> CodeVar` chain keeps the CodeVar alive. Its name reaches the
         output (`InlineMethods` warn comments print `RegisterArg.toString()` of the inlined copy,
         `RegisterArg::foreign_name`). So `InsnTree::copy_from` sets `Unit.code_vars_escaped`
         when a copied SSAVar has a CodeVar, and `reset_code_vars_if_no_body` never resets such a
         unit (Java keeps only the referenced CodeVars; this keeps all of that unit's, a
         superset). The stale-ID panic stays a panic, never `None`. All six APKs at `-j 1` and
         default `-j` logged no "GenArena: stale" and matched the goldens (before and after the
         `code_vars_escaped` fix; the goldens never take the warn-comment path for a CodeVar of
         an unloaded unit). Cost of the fix, interleaved min of 3: AuroraStore 1,968,308 →
         1,972,884 KB (+4.5 MB), antennapod 1,437,528 → 1,440,612 (+3 MB); single runs vlc
         4,232,936, newpipe 1,835,972, oreo 544,316; wall and user unchanged. AuroraStore (base / M2 / M3, interleaved, min of 3):
         16.74 / 14.60 / 2,409,476 → 16.58 / 14.67 / 2,056,260 → 16.55 / 14.65 / 1,971,420
         (−85 MB vs M2, −4.1%; −438 MB vs base); antennapod 11.23 / 9.84 / 1,755,768 → 11.24 /
         9.91 / 1,480,016 → 11.02 / 9.91 / 1,433,492 (−47 MB vs M2, −3.1%; −322 MB vs base).
         Single runs vs M2: vlc 4,388,896 → 4,222,020 (−167 MB), newpipe 1,907,340 → 1,820,088,
         oreo 551,660 → 518,688. Slightly more than the 23f estimate (the unit `code_vars` buffer
         at the generation boundary goes too, not only its CodeVars). Wall and user unchanged
         within noise. The rerun and removed-SSA-var garbage stays (needs reachability).
       - **M4 done.** `type_info.rs`: `TypeBounds(Vec<TypeBoundKey>)` replaces the
         `LinkedHashSet<TypeBoundKey>` (`insert` = Java `add`: linear `equals` scan, push if
         absent; `clear`, `len`, `iter` in insertion order). Same de-duplication as the hash set:
         `TypeBoundKey`'s `Hash` agrees with its `Eq` and the bound classes' `equals`/`hashCode`
         read only final fields. Readers (`type_inference_visitor.rs`, `fix_types_visitor.rs`,
         `type_search.rs`, `type_update.rs`) take `&TypeBounds`; snapshots are a `Vec` clone.
         Growth is one slot at a time up to 4, then doubling (`Vec`'s first growth is straight to
         4 slots of 16 B). `TypeInfo` 64 → 32 B, `SSAVar` 128 → 96 B (size assertions).
         Measured first (temporary counters, AuroraStore, bounds per var at the end of each
         `initTypeBounds`, 1.41M samples): 0: 662, 1: 85,752, 2: 1,092,891, 3: 161,176,
         4: 45,645, 5-8: 24,487, 9+: 657, max 29; 5.08M inserts, 8.37M `equals` calls
         (1.65 per insert), so the 21a linear-scan rule holds. Plain `Vec` (growth 0 → 4) gave
         1,903,520 KB on AuroraStore, the exact small growth 1,884,220. AuroraStore (base / M3 /
         M4, interleaved, min of 3, default `-j`): 17.01 / 14.93 / 2,407,252 → 17.13 / 15.31 /
         1,979,420 → 16.44 / 14.79 / 1,884,220 (−95 MB vs M3, −4.8%; −523 MB vs base);
         antennapod 11.52 / 10.21 / 1,744,232 → 11.40 / 10.23 / 1,433,252 → 11.22 / 10.12 /
         1,366,528 (−67 MB vs M3, −4.7%; −378 MB vs base). Single `-j 1` runs vs M3: vlc
         4,222,020 → 4,007,656 (−214 MB), newpipe 1,820,088 → 1,730,540, oreo 518,688 →
         506,976. More than the 23f estimate (the smaller `SSAVar` slot counts too, for dead
         vars as well). Wall and user slightly lower (no hashing on insert, cheaper snapshots).
       - **M5 done.** `enum_map.rs`: `EnumMap { entries: Vec<(E, V)> }`, kept sorted by
         ordinal (`binary_search_by` on `ordinal()`; `put` / `compute_if_absent` insert at the
         search position, `remove` / `retain` keep the order), so `iter` / `keys` / `values` are
         still Java's ordinal order. `new()` allocates nothing; growth is one slot at a time
         (`reserve_exact(1)` when full: a map holds at most `E::VALUES.len()` entries, usually
         one, and `Vec`'s first growth to 4 slots would be mostly waste). Public API unchanged;
         users are `JadxCommentsAttr`, `TypeUpdateRegistry` (one per run), `ProcessClass`
         `modes_map`. All six APKs at `-j 1` and default `-j` matched the goldens;
         `cargo test -p jadx-core` and the `jadx-java` `enum_map` tests pass. AuroraStore
         (base / M4 / M5, interleaved, min of 3, default `-j`): 17.47 / 15.18 / 2,410,064 →
         17.03 / 14.95 / 1,880,092 → 16.84 / 14.79 / 1,838,412 (−42 MB vs M4, −2.2%; −572 MB
         vs base); antennapod 11.79 / 10.32 / 1,744,716 → 11.34 / 10.16 / 1,369,228 → 11.37 /
         10.08 / 1,362,612 (−6.6 MB vs M4, −0.5%, all three M5 runs below all three M4 runs;
         −382 MB vs base). Single `-j 1` runs vs M4: vlc 4,007,656 → 3,997,928 (−10 MB),
         newpipe 1,730,540 → 1,692,288 (−38 MB), oreo 506,976 → 490,316 (−17 MB). As the 23f
         estimate. Wall and user unchanged within noise.
       - **M6 done (smaller than estimated).** `method_info.rs`: `from_ref` now looks up
         `InfoStorage` before allocating, like `from_details` (22f item 2): it builds the short id
         and the `MethodInfoKey` from the constructor arguments, returns the existing info on a
         hit, and allocates the arena slot only on a miss, so no rejected duplicate `MethodInfo`
         (with its name, short id, raw full id and argument list) stays in the arena.
         `MethodInfo::new` takes the short id from its caller, so the info and its
         `unique_methods` key share one string (`from_details` used to build it twice, one copy in
         the key, one in the info). The raw full id is concatenated into one exact-size buffer.
         Not done: storing the short id as a slice of the raw full id (`get_short_id` returns
         `&JStr` to ~45 callers outside these files), computing the raw full id on demand
         (Java snapshots `declClass.makeRawFullName()` in the constructor, and
         `ClassInfo.convertToInner`/`notInner` can change the class's names later), interning
         method names (no existing de-duplicating owner; names are short). All six APKs at
         `-j 1` and default `-j` matched the goldens; `cargo test -p jadx-core` passes.
         AuroraStore (base / M5 / M6, interleaved, min of 3, default `-j`): 17.49 / 15.00 /
         2,412,536 → 16.68 / 14.80 / 1,833,424 → 16.97 / 15.00 / 1,818,392 (−15 MB vs M5,
         −0.8%, every M6 run below every M5 run; −594 MB vs base); antennapod 11.99 / 10.17 /
         1,737,252 → 11.46 / 10.05 / 1,356,808 → 11.68 / 10.26 / 1,345,680 (−11 MB vs M5,
         −0.8%; −392 MB vs base). Wall/user differences vs M5 are run-order noise: a second
         interleaved set (M6 first) gave antennapod M6 11.39 / 10.14 / 1,347,392 vs M5 11.35 /
         10.11 / 1,360,684. Single runs vs M5: vlc `-j 1` 3,997,928 → 3,982,260 (−16 MB), newpipe
         1,692,288 → 1,685,340, oreo 490,316 → 477,300, mini 76,116.
24. **CPU (allocation churn and hot paths).** The owner's goal: lower user and wall time with
    output byte-identical to the goldens of the unmodified build ("no drop in accuracy"), and
    peak RSS no higher than noise (23 cut it by about 23%; that must stay). The rules of 21 and
    23 apply unchanged: no caches or memo tables, ported logic as it is, and only representation,
    ownership and algorithmic constants change. This section records the measurements (worktree
    `wf/cpu` at dcd88ef, temporary instrumentation since removed) and the plan.
    a. *Goldens and baseline* (unmodified release build, `target/tmp/jadx-rs-baseline`, goldens
       `target/tmp/golden/<N>` at `-j 1`; single runs, wall / user / max RSS; every APK but mini
       exits 3, as before; every default-`-j` run matched the golden):
       | APK | `-j 1` | default `-j` |
       |---|---|---|
       | oreo-a11y | 4.05 s / 3.54 s / 503,604 KB | 4.17 / 3.68 / 517,032 |
       | AuroraStore-4.8.1 | 16.71 / 14.50 / 1,817,672 | 16.82 / 14.64 / 1,834,228 |
       | antennapod-3.12.3 | 11.24 / 9.83 / 1,352,292 | 11.81 / 10.44 / 1,357,864 |
       | newpipe-0.29.1 | 17.72 / 16.12 / 1,696,700 | 18.28 / 16.73 / 1,717,396 |
       | vlc-3.7.2 | 43.73 / 39.33 / 3,968,752 | 40.97 / 37.50 / 4,017,840 |
       | mini | 0.10 / 0.07 / 100,752 | 0.08 / 0.07 / 100,772 |
       The machine had about 6.7 GB available during these runs (vlc started after the 20-minute
       wait for 7.5 GB ran out), so wall times are about 0.3–0.5 s above 23a; user times match.
    b. *How to profile.* `perf record -e cycles:u --call-graph fp --user-callchains` on the
       `target/prof` build (line tables, frame pointers), `-j 1`, outside `systemd-run`. `perf
       report -g caller` with line tables takes over 5 minutes on 66k samples (addr2line per
       frame); `perf script -F ip,sym --no-inline` takes under a second, and a small script
       aggregates self, inclusive, per-pass (first `<X as IDexTreeVisitor>::visit_*` frame) and
       per-category cost with the first non-category caller. Pitfall: libc `memmove`/`memcmp` and
       mimalloc have no frame pointer, so the frame listed under them is the caller's *caller*
       (the real caller is a function, often inlined, called from that frame). `perf annotate
       --stdio -l` on one symbol (a few seconds) gives the inlined source lines. Allocation
       counts: heaptrack `-r` as in 23b (mimalloc off temporarily, `objcopy --strip-debug` copy;
       AuroraStore 95 s, 1.38 GB raw); the analyzer reads the `t`/`+` lines, sums count and bytes
       per trace, walks each trace up 25 frames and symbolizes the 9.1k distinct executable IPs
       with one `llvm-symbolizer --inlining` call (4 minutes, ~3 GB in Python). Grouping key:
       first frame in `jadx-java` (the helper) and first frame outside it (the caller), by
       source path `/crates/<crate>/`.
    c. *Where user time goes* (AuroraStore `-j 1`, 66.0k samples; antennapod 47.0k samples in
       parentheses where it differs).
       - **By category of the leaf function:** allocator (mimalloc) 10.9% (10.5%), drop glue and
         `Arc::drop_slow` 5.9% (6.1%), `Ctx::body_of`/`body_of_mut` 6.6% (6.0%), memmove 4.1%
         (4.7%), memcmp 2.1% (2.6%), Vec growth 1.3% (2.0%), hashing 0.8% (0.1%), everything
         else 68%.
       - **By pass** (inclusive, first visitor frame): TypeInferenceVisitor 9.2% (8.7%), load
         (`ClassNode.load`, insn decode) 7.4% (9.8%), BlockProcessor 6.7%, SSATransform 5.9%,
         codegen 5.8% (7.9%), CodeShrinkVisitor 5.1%, FixTypesVisitor 4.7% (1.1%),
         RegionMakerVisitor 4.2%, ProcessVariables 3.9% (1.9%), MethodInvokeVisitor 3.3% (4.3%),
         BlockSplitter 2.9%, IfRegionVisitor 2.7%, everything else under 2.2% each; not under a
         visitor 18% (UsageInfoVisitor.init 5.5%, resources, save, teardown).
       - **Allocator callers** (attributed one frame up, b): spread thin; the largest are
         BlockProcessor 0.6%, DepthTraversal method visit (inlined passes) 0.5%,
         `JStr::from(&str)` 0.5%, `JadxDecompiler::reset` 0.4%, `ssa_transform::process` 0.35%,
         `shrink_method` 0.3%, `Unit::replace_body` 0.3%. No single site dominates: the cost is
         the number of allocations (d), not one hot loop.
       - **Drop callers:** `JadxDecompiler::reset` 2.0% (2.1%) — the final `RootNode` teardown at
         `close()`, 2.4% inclusive with its frees (~0.35 s); `Unit::replace_body` 0.7% (body drop
         on unload, Java's GC work, stays); TypeUpdate 0.37%; `shrink_block` 0.37%.
       - **memcmp:** 1.0% (0.7%) under SSATransform = `LiveVarAnalysis.processLiveInfo`'s
         `prevIn.equals(newIn)` on fresh `BitSet`s; `ArgType::object` → `clean_object_name`
         string compares 0.26% (0.71%).
       - **`Ctx::body_of`:** a lean function (column load, unit check, slot load, `mth` check,
         box check) called from every arena accessor (`BlockNode::get_instructions` 0.46%,
         `get_id` 0.38%, `get_successors`, `get_clean_successors`, `is_dominator`,
         `InsnNode::get_type`, ...), none of them inlined into their callers. The cost is the
         call count, not the lookup: the stall is on the slot entry load.
       - **Refcount/borrow atomics:** `TypeUpdate::apply` self 2.4% is 70% `Arc` clone/drop
         (`sync.rs`) and `Shared` borrow-flag CAS (`shared.rs`, `atomic.rs`) of the inlined
         `run_update`/listeners (comparator `get_ref`, `Shared<dyn ITypeBound>` reads, ArgType
         clones); `shrink_block` self 2.3% is mostly `Shared<ArgsInfo>` `get()` CAS, `Arc`
         refcounts and `Box`/`Arc` frees.
       - Flat profile otherwise: the largest self entries outside these categories are
         `traverse_successors_until` 1.05%, `ssa_transform::process` 1.0%, `is_region_contains`
         0.9%, `TypeSearch::run` 0.8%.
    d. *Allocation churn* (heaptrack, AuroraStore `-j 1`, glibc malloc): 298.3M allocations,
       19.1 GB in total. By kind:
       - **Slice snapshots (`to_vec`/`clone` of an arena list) 90.7M (30.4%)**, spread over
         hundreds of sites; the top ones: `DominatorTree.compute`'s `predFunc` (`get_predecessors
         (..).to_vec()` per block per iteration) 9.37M, `ArgsInfo.addArgs` arguments 4.54M,
         `BlockUtils.successors_func` (DFS) 3.25M, `BlockProcessor.markLoops` 3.10M,
         `shrinkBlock` (three snapshots) 6.8M, `checkInline` use list 1.94M, `TypeInfo` clone
         1.90M, `basic_blocks()` helpers of BlockProcessor / BlockSplitter / SSATransform
         1.88M / 1.54M / 1.46M, `updateTypeForSsaVar` 1.74M, `fillBasicBlockInfo` /
         `renameVarsInBlock` 1.70M each, `DepthTraversal` method list 1.39M,
         `attachBounds` 1.38M, `MoveInlineVisitor` 1.28M, `computeDominanceFrontier` 1.26M,
         `RenameState.copyFrom` 1.14M. Most carry a `// the loop body doesn't modify the list`
         comment: they exist only to release the `&Ctx` borrow before a call that takes `&mut
         Ctx`, or because a function type returns an owned `Vec`.
       - **`IRegion.getSubBlocks` fresh lists 16.1M (5.4%)**: `i_region::get_sub_blocks`
         12.4M (`Region` copies its live `blocks` list; read-only callers:
         `DepthRegionTraversal.addSubBlocksToStack` 4.90M, `traverseIterativeStepInternal`
         2.42M, ...) plus `IfRegion.getSubBlocks` 3.66M.
       - **`BitSet` allocations ~27M (9%)**: `LiveVarAnalysis.processLiveInfo` `newIn` per block
         per iteration 11.56M, `initBitSetArray` 4.54M, `DominatorTree.collectDoms` 3.25M,
         `BlockUtils.newBlocksBitSet` 2.51M, `isPathExists` 1.95M, `isAnyPathExists` 1.09M,
         `BlockSet.new` 1.02M, `traverseSuccessorsUntil` growth 1.02M.
       - **`Shared::new` 17.6M (5.9%)**: `ArgsInfo` (+ its list) 5.40M, type bounds
         (`into_shared`) 3.25M, `TypeUpdate` lambda callbacks 1.77M + 0.43M + 0.24M,
         `ArgsListUpdateCallback` (`new_cyclic`) 2.33M, dex insn data 0.86M.
       - **Strings:** `JStr::from(&str)` of literals 9.58M (3.2%; `clean_object_name` 3.22M,
         `make_qualified_object_name` 0.76M, `merge_exceptions` 0.52M, `convert_invoke` 0.45M,
         `make_short_id` 0.33M); `clean_object_name` does 5 allocations per call (two literal
         `JStr`s, `substring`, `replace`'s `Vec` and its `Arc` copy) where 1 is needed, 1.61M
         calls from `ArgType::object`; `m_utf8::decode` 2 allocations per string (6.0M).
       - **TypeUpdate:** `TypeUpdateInfo.requestUpdate` 2.62M (431 MB: the update entry map
         grows per request), `save_callback`/`queue_type_update` list growth 1.95M (286 MB).
       - `MethodUtils.processMethodArgsOverloaded` collects `ClspClass.getMethodsMap().values()`
         into a `Vec` per call: 3.35M allocations, 287 MB.
       - `BlockNode::new` 4 lists per block (5.37M): `instructions`, `predecessors`,
         `successors`, `dominatesOn`.
       The allocator's 10.9% over 298M allocations is about 5 ns per allocation/free pair, so
       each 10M allocations removed is about 0.35% of user time, plus the memmove of the copied
       data and the drop glue.
    e. *Rejected.* (1) `Arc` → `Rc` for `JStr`/`ArgType`/`Shared`: `JStr` crosses to the output
       writer thread (`Text { code: JStr }`, 20c), `ArgType` constants are `LazyLock` statics
       (need `Sync`), and `Shared` is `Sync`-capable by Decision 1 (pass cells, 18c). A
       non-atomic variant would need a second `Shared` type and a proof per use; the refcount
       cost is removed instead by not cloning (items below). (2) Faster hashers: hashing is
       0.8% (0.1% on antennapod) and almost all of it is one std `HashMap` in
       `ProcessVariables.isAllUseAfter`; the `java::util` maps already use `JavaHash`. Not
       worth a plan item; can ride along with 24f item 1 if that map is touched. (3) A scratch
       pool on `Ctx` handing out `Vec`s by type: a buffer kept between unrelated calls is a
       second home for data; scratch buffers stay local to one algorithm run (21c) or are
       avoided by borrowing. (4) Deferring `MethodBody` drops to a thread: measured in 20d/22f,
       noise.
    f. *Plan* (biggest expected saving first; each item is a 21e-style item: one agent, module
       tests, `diff -r` on all six goldens at `-j 1` and default, min-of-3 interleaved
       AuroraStore and antennapod wall / user / RSS, RSS within noise, revert on any output
       change; expected savings are % of AuroraStore user time, 14.5 s):
       - **C1. No snapshot copies of arena lists (≈4%).** Turn the read-only snapshots of d
         into borrows: (a) function-typed parameters return borrowed slices
         (`DominatorTree.build`'s `pred_func: impl for<'c> Fn(&'c Ctx<'_>, BlockId) -> &'c
         [BlockId]`, `block_utils` `NextFunc`/`successors_func`/`clean_successors_func`, the
         `predecessors`/`successors` closures in `fix_multi_entry_loops`, `block_processor`
         `mark_loops`); (b) loops whose body takes `&mut Ctx` but never changes the list (the
         existing comments say so) iterate by index over the live list, re-reading `len()`
         and the element each step — equivalent because the list is not modified, and a
         `debug_assert_eq!` on the length at the end documents it; (c) `IRegion` gets
         `for_each_sub_block(cx, r, f)` / a borrowed `sub_blocks(cx, r) -> SubBlocks<'_>`
         (iterator over the live `Region.blocks`, or the fixed 2–4 containers of
         `IfRegion`/`LoopRegion`/`TryCatchRegion`/`SwitchRegion` in Java's `getSubBlocks`
         order) for the read-only callers (`depth_region_traversal`, `region_utils`); callers
         that keep the list across a mutation keep `get_sub_blocks`; (d)
         `process_method_args_overloaded` iterates `get_methods_map(root, cls).values()`
         directly (the loop body only reads root); (e) `MethodNode::get_basic_blocks`
         snapshots in `block_processor`/`block_splitter`/`ssa_transform`/`live_var_analysis`
         become index loops where the list is not changed during the loop. Files:
         `dominator_tree.rs`,
         `block_utils.rs`, `block_processor.rs`, `block_splitter.rs`, `fix_multi_entry_loops.rs`,
         `i_region.rs` (+ region kinds), `depth_region_traversal.rs`, `region_utils.rs`,
         `method_utils.rs`, `ssa_transform.rs`, `live_var_analysis.rs`, `type_update.rs`,
         `type_inference_visitor.rs`, `move_inline_visitor.rs`, `prepare_for_code_gen.rs`,
         `mod_visitor.rs`, `depth_traversal.rs`. Target: ≥ 80M fewer allocations (−27%).
         Rule per site: a snapshot stays where Java iterates a copy *or* the loop body can
         change the list (Java `ConcurrentModificationException` paths included); write which
         one on the site.
       - **C2. Inlined one-line arena accessors (≈1–1.5%); current-body slot rejected.**
         `#[inline]` on `Ctx::body`/`body_mut`/`body_of` and on the one-line arena accessors
         (`BlockNode::get_instructions`/`get_id`/`get_successors`/`get_predecessors`/
         `get_clean_successors`/`is_dominator`, `InsnNode::get_type`/`get_result`/
         `get_arguments`, `InsnArg::is_register`, `RegisterArg::data`, `SSAVar::get_assign`),
         which removes the call overhead. Files: `ir/context.rs`, `block_node.rs`,
         `insn_node.rs`, `insn_arg.rs`, `register_arg.rs`, `ssa_var.rs`.
         The first draft also had `Ctx` hold `cur_slot: u32`. That field was a copy of the
         `method_body_slot` column entry, read through `Unit::slot_of` when the `Ctx` is built
         and checked (`e.mth == mth`, with a fallback) on each use. It is not a 21c location,
         because it is not written in the step that places the body. It can be absent or out of
         date: it is `NO_SLOT` if `body_mut_or_create` appends the slot after the `Ctx` is
         built, and it does not match on the `with_unit` placeholder. It is a second copy of
         state that is still reachable, kept to save one load, so it is a cache under 21c and
         is rejected (see the C2 result below).
       - **C3. Skip the `RootNode` teardown at CLI exit (≈2.4%).** `JadxDecompiler::reset`
         drops the whole `RootNode` (every retained body, arena, attribute) right before the
         process exits: 2.4% inclusive (0.35 s on AuroraStore, more on vlc). Java's `close()`
         sets `root = null` and the JVM exits without collecting it. `jadx_decompiler.rs`:
         `reset` keeps its behavior; a new `close_for_exit()` (used only by the CLI's
         `run_save`, `jadx-cli/src/cli/jadx_cli.rs`) runs exactly `close()` but moves `root`,
         `classes` and `resources` into `std::mem::forget` instead of dropping them. No `Drop`
         impl reachable from `RootNode` has a side effect (checked: the only I/O `Drop` is
         `OutputWriterGuard`, which lives in `TaskExecutor::run_stages` and has already run),
         plugins are still unloaded and temp dirs still deleted in `close()`'s order. Library
         users and tests keep `close()`/`reset()`. RSS unchanged (the peak is before teardown).
       - **C4. `ArgsInfo` as plain values (≈2–2.5%).** `CodeShrinkVisitor.shrinkBlock` owns a
         local `Vec<ArgsInfo>` indexed by `pos` (Java's `argsList`, `ArgsInfo.pos` == index);
         `inlinedInsn: Option<u32>` and `wrappedInsns: Option<Vec<u32>>` are indices into it;
         Java `==` on two `ArgsInfo` is index equality; `getInlinedInsn` path compression
         writes the index; `ArgsInfo` methods take `(&mut [ArgsInfo], idx)`. Also: one
         `args` buffer per `shrinkBlock` call (`addArgs` appends each insn's registers to one
         `Vec<ArgId>`, `ArgsInfo.args` is a `start..end` range into it), and `checkInline`'s
         `getUseList()` snapshot becomes an index loop. Removes 5.4M `Shared::new`, the
         per-block list `Shared` and its snapshot, the weak upgrades and every `get()` CAS.
         Files: `args_info.rs`, `code_shrink_visitor.rs` (`WrapInfo` holds only IDs).
         Target: −12M allocations, `shrink_block` self from 2.3% to under 1%.
       - **C5. LiveVarAnalysis / placePhi scratch bitsets (≈1.5%).** `process_live_info`
         computes `newIn` into one scratch `BitSet` per run (`clear()` then the same
         `or`/`andNot`/`or` sequence) and `std::mem::swap`s it into `liveIn[blockId]` when it
         differs, so the comparison stays Java's `equals` and no `BitSet` is allocated per
         block per iteration (11.6M); `init_bit_set_array` allocates one exact `words` block per
         array. `place_phi` takes the block list once per method (not once per register),
         reuses `hasPhi`/`processed`/`workList` across registers (`clear()`), and walks the
         dominance frontier by `next_set_bit` on the live set instead of cloning it (`addPhi`
         never changes a frontier). Java-observable state is unchanged: `liveIn` is read only
         through `get`, and a `BitSet`'s capacity is not observable there. Files:
         `live_var_analysis.rs`, `ssa_transform.rs`, `dominator_tree.rs` (`collect_doms`:
         same scratch pattern, 3.25M). Target: −20M allocations, memcmp under SSATransform
         from 1.0% to ~0.
       - **C6. TypeUpdate churn (≈1.5%).** `type_update.rs` / `type_update_info.rs`: borrow
         the comparator and the `TypeUpdate` handle instead of `clone()` per call (they are
         `RootNode`-lifetime objects read through `&self`), pass `&ArgType` down
         `queue_type_update`/`request_update` and clone only when an entry is stored,
         reserve the update-entry map and the request/callback queues once per `apply` from
         the method's SSA var count (an algorithmic constant, not observable: these are local
         collections drained in order), and move `change_type` into the stored entry in
         `requestUpdate` (today it is cloned, the original is kept only for the error message).
         Keep Java's queue and callback order exactly. Target: `apply` self from 2.4% to ~1%,
         −4M allocations, and the 431 MB of `requestUpdate` regrowth.
       Not in the top six (each under ~1%, for a later round): `clean_object_name` in one
       pass with a char-level `replace` (`JStr::replace_char`) and no literal `JStr`s
       (−4.8M allocations; `ArgType::object` compares against `&str` without a temporary);
       `JStr` literals at the ~1,050 `JStr::from("...")` sites in hot paths as `LazyLock`
       statics (Java string constants are interned too); `BlockNode::new` lists created empty
       (first push allocates) where Java's initial capacity is not observable — check RSS;
       `m_utf8::decode` decoding straight into the `Arc<[u16]>`.
       Together C1–C6 are about −14% of AuroraStore user time (≈ 14.5 → 12.5 s) and about
       −45% of allocations.
    g. *Outcomes.*
       - **C1 (kept).** What changed:
         - `block_utils::LiveWalk` walks a live list by index for loops whose body takes `&mut
           Ctx` but never changes the list. The caller passes the live slice at every step, and
           debug builds assert that the length never changes.
         - `DFSIteration`'s `NextFunc` is a `fn` that returns the borrowed list.
           `DominatorTree.build`'s `pred_func` returns `&'c [BlockId]`; this also changes the
           caller in `post_dominator_tree.rs`.
         - `i_region::sub_blocks` is a borrowed, double-ended, exact-size iterator in
           `getSubBlocks` order. `Region` and `SynchronizedRegion` walk `blocks`; `IfRegion` and
           `LoopRegion` walk their fields through the new `sub_blocks_parts` accessors;
           `SwitchRegion` and `TryCatchRegion` still build their list. It is used by
           `depth_region_traversal` and by every read-only caller in `region_utils`.
         - `ArgsListUpdateCallback` holds an `ArgsSource` (`UseList(var)` or `ArgList(insn)`)
           and reads the live list through `cx` at each step, as Java's iterator does, instead
           of holding a copy.
         - `processMethodArgsOverloaded` iterates `getMethods()` and the methods map directly.
         - `LiveVarAnalysis` reborrows `cx` as shared and iterates borrowed slices.
         - The index walks cover the block, instruction, argument, successor, use and sVars
           loops in `block_processor`, `block_splitter`, `dominator_tree`
           (`computeDominanceFrontier`), `fix_multi_entry_loops`, `ssa_transform`,
           `type_inference_visitor`, `move_inline_visitor`, `prepare_for_code_gen` and
           `mod_visitor`.

         Snapshots that stay, each with its reason written at the site:
         - Java itself copies the list: `blockSplitTop`, `inlinePhiInsn`, ModVisitor's
           `new ArrayList<>(useList)` and MoveInline's copy.
         - The loop body changes the list, or might: the `removeIf` flag passes, the phi lists
           around `InsnRemover`, and the handler lists in `traverseIncludingExcHandlers`.
         - `DepthTraversal`'s method list stays a snapshot because a class reload replaces
           `ClassNode.methods` (`reuse_method_slots`).
         - Rarely run sites are left as they were, and the `TypeInfo` bounds snapshots are
           left to C6.

         Checks:
         - A debug build ran oreo and AuroraStore with no `LiveWalk` assertion and output
           identical to the goldens.
         - All six goldens match at `-j 1` and at the default `-j`.

         Timing, min of 3 interleaved runs at `-j 1`, baseline → C1:

         | APK | wall | user | max RSS |
         |---|---|---|---|
         | AuroraStore | 16.35 → 16.03 s (−2.0%) | 14.45 → 14.17 s (−1.9%) | 1,816,300 → 1,816,952 KB (noise) |
         | antennapod | 11.01 → 10.76 s (−2.3%) | 9.79 → 9.64 s (−1.5%) | 1,351,996 → 1,352,936 KB (noise) |

         Every C1 run was faster than every baseline run. The saving is half the ≈4% estimate:
         the walks re-read the list through `body_of` at each step, so part of the cost moves
         into C2's lookup path. Allocation counts were not re-measured.
       - **C2 (inline half kept; slot half rejected under 21c).** What changed:
         - Inline half: `#[inline]` on `Ctx::body`/`body_mut`/`body_of`/`body_of_mut` and on
           `BlockNode::get_id`/`get_pos`/`get_predecessors`/`get_successors`/
           `get_clean_successors`/`get_instructions`/`is_dominator`, `InsnNode::get_type`/
           `get_result`/`get_arguments`, `InsnArg::is_register`, `RegisterArg::data`/`data_mut`,
           `SSAVar::get_assign`. To keep the inlined copy small, `body()` checks the common case
           (no view, `mth` set) inline and sends the `with_body_view`/`body_at`/NPE paths to a
           `#[cold]` out-of-line `body_view_or_npe` (same `match` as before), and the
           "method body not loaded" NPE moved to a `#[cold]` `body_not_loaded()`.
         - Slot half (measured, then removed): `Ctx.cur_slot: u32` was set from
           `Unit::slot_of(root, mth)` in `Ctx::new`/`reborrow_with_mth` and checked in
           `body()`/`body_mut()` with `e.mth == mth` and a fallback to `slot_of`. Review ruled it
           a cache under 21c. It is a copy of the `method_body_slot` column entry, computed on
           read when the `Ctx` is made rather than written when the slot is placed. The column
           stays the source of truth, and the copy only saves one load. The `mth` check plus the
           fallback is the hit/miss/validate shape of a cache. It never changed output: a unit
           has at most one entry per method, slots are append-only, and `replace_body` swaps
           inside the slot. The field, `CUR_NO_SLOT`, `cur_slot_of` and both fast paths are
           gone. `body()` keeps the inline `no view && mth set -> body_of(mth)` path and the
           cold `body_view_or_npe`.
         - To recover the ≈4.5% the slot half measured, redesign the lookup itself instead of
           copying an index. What is left after inlining is one random load from the
           `method_body_slot` `IdVec` (183k × 8 B ≈ 1.4 MB on AuroraStore). Options: shrink
           `BodySlot`, or move it into a per-method SoA column that is already hot on this path.
         - Checks on the two-half build: `cargo check --workspace --tests`; `cargo test -p
           jadx-core` passes; all six goldens match at `-j 1` and at the default `-j`.
         - Halves measured separately (min of 3, interleaved, `-j 1`, user time):
           C1 → inline half: AuroraStore 14.26 → 14.06 s (−1.4%), antennapod 9.67 → 9.48 s
           (−2.0%). Inline half → both halves: AuroraStore 14.04 → 13.40 s (−4.6%), antennapod
           9.57 → 9.15 s (−4.4%). Every run of the faster build beat every run of the slower one.
           The slot half saves more than the estimate. The likely reason, not profiled: once
           `body()` is inlined, what is left is mostly the random load from the
           `method_body_slot` column (183k entries, about 1.4 MB on AuroraStore), and
           `cur_slot` skips it.
         - Timing of the kept C2 (inline half only), min of 3 runs interleaved baseline / C1 /
           C2 at `-j 1`. Wall time was noisier this session, so user time is the measure to
           trust:

         | APK | wall | user | max RSS |
         |---|---|---|---|
         | AuroraStore | 16.11 / 16.33 / 16.24 s (noise) | 14.56 / 14.21 / 13.94 s (−4.3% vs baseline, −1.9% vs C1) | 1,808,040 / 1,808,136 / 1,808,328 KB (noise) |
         | antennapod | 11.42 / 11.28 / 10.85 s (−5.0%, −3.8%) | 9.86 / 9.69 / 9.55 s (−3.1%, −1.4%) | 1,344,552 / 1,343,972 / 1,344,244 KB (noise) |

           For the record, the rejected two-half build measured AuroraStore user 13.26 s and
           antennapod 9.08 s in the earlier session.
         - Re-checked after the revert: `cargo test -p jadx-core` passes. mini, oreo-a11y,
           AuroraStore and antennapod match their goldens at `-j 1` and at the default `-j`.
       - **C3 (kept).** What changed: `JadxDecompiler::close_for_exit()` runs `close()`'s
         steps in `close()`'s order (`unload_plugins`, events reset, `close_all` on the loaded
         inputs / custom code loaders / custom resources loaders / closeables, temp dir delete,
         `args.close()`, `clear_temp_root_dir`). The difference is that `root`, `classes` and
         `resources` are `take()`n into `std::mem::forget` where `reset()` assigns `None`. The
         part after `reset()` is shared through a private `close_rest()`. `close()`/`reset()`
         are unchanged. Only `jadx_cli::run_save` calls `close_for_exit()`, in the place of
         try-with-resources' `close()`, and only when reached from `jadx_cli::main` (which
         calls `std::process::exit` next): a private `execute_impl(args, args_mod, exiting)`
         carries the flag. The public `execute_string_arr` / `execute_string_arr_consumer`
         (Java `JadxCLI.execute`, called in-process by `tests/java_unit/test_input.rs` and
         `test_export.rs`) pass `exiting = false` and keep the full `close()`, so repeated
         in-process runs do not leak a `RootNode` each (review fix).
           Re-checked after the fix: `cargo test -p jadx-core` and `cargo test -p jadx-cli
           --test java_unit` pass; mini, oreo-a11y, AuroraStore and antennapod match their
           goldens at `-j 1` and at the default `-j` (same exit codes). AuroraStore `-j 1`, min
           of 3: 15.62 s wall, 13.70 s user, 1,805,872 KB max RSS. That is within noise of the
           C3 row below, as expected: the `main` path is unchanged.
         - Checks: `cargo check --workspace --tests`; `cargo test -p jadx-core` passes; mini,
           oreo-a11y, AuroraStore and antennapod match their goldens at `-j 1` and at the
           default `-j`, with the same exit codes (0 for mini, 3 for the others). No
           `jadx-temp-*` dir is left behind.
         - Timing, min of 3 runs interleaved baseline / C2 / C3 at `-j 1`:

         | APK | wall | user | max RSS |
         |---|---|---|---|
         | AuroraStore | 16.51 / 16.11 / 15.70 s (−4.9% vs baseline, −2.5% vs C2) | 14.52 / 13.91 / 13.58 s (−6.5%, −2.4%) | 1,809,324 / 1,809,552 / 1,808,584 KB (noise) |
         | antennapod | 11.38 / 10.94 / 10.67 s (−6.2%, −2.5%) | 9.82 / 9.48 / 9.25 s (−5.8%, −2.4%) | 1,347,768 / 1,351,068 / 1,350,980 KB (noise) |

           The saving matches the 2.4% estimate. On antennapod every C3 run beat every C2 run.
           On AuroraStore one C3 run was an outlier (18.41 / 15.51 s, with the other two at
           13.70 and 13.58 s user); the min is the measure. Max RSS is the per-binary max of
           the 3 runs and does not change, because the peak comes before the teardown.
       - **C4 (kept).** What changed:
         - `args_info.rs`: Java's `argsList` is an `ArgsList { infos: Vec<ArgsInfo>, args:
           JList<ArgId> }` owned by `shrinkBlock`; an `ArgsInfo` is its index (== `pos`).
           `inlinedInsn: Option<u32>`, `wrappedInsns: Option<Vec<u32>>`, and `args` is an
           `args_start..args_end` range into the one per-block `args` buffer that the
           constructor's `getArgs` appends to (Java's `args` is final, so the range never
           changes). Java `argsInfo.getInlinedInsn() == this` is index equality, and the
           path compression in `getInlinedInsn` writes the index. Every method that reads or
           writes another `ArgsInfo` (`getArgsSet`, `fillArgsSet`, `checkInline`, `canMove`,
           `canReorder`, `inline`, `getInlinedInsn`, `toString`) is an `ArgsList` method
           taking `this: u32`. `canMove` keeps `argsList.get(from)`'s bounds check as an
           `assert!`. The static `getArgs`/`usedArgAssign` stay on `ArgsInfo`. `addArgs`
           iterates the borrowed `getArguments()` slice (it takes `&Ctx`).
         - `code_shrink_visitor.rs`: `shrinkBlock` builds the `ArgsList` and walks it by index,
           re-reading each `args` element from the range (no per-insn `to_vec`, no list
           snapshot). In `checkInline` the use-list loop iterates the live slice through a
           shared reborrow of `cx`, because its body only reads. Gone: the `Shared` list, the
           `Shared::new` for each `ArgsInfo`, the weak handles and their upgrades, and every
           `get()` lock.
         - Checks: `cargo check --workspace --tests`; `cargo test -p jadx-core` passes; mini,
           oreo-a11y, AuroraStore and antennapod match their goldens at `-j 1` and at the
           default `-j`, with the same exit codes.
         - Timing, min of 3 runs interleaved baseline / C3 (`jadx-rs-c3f`, the release binary
           after the C3 review fix) / C4 at `-j 1`:

         | APK | wall | user | max RSS |
         |---|---|---|---|
         | AuroraStore | 16.55 / 15.72 / 15.43 s (−6.8% vs baseline, −1.8% vs C3) | 14.47 / 13.56 / 13.30 s (−8.1%, −1.9%) | 1,816,536 / 1,815,948 / 1,816,236 KB (noise) |
         | antennapod | 11.33 / 10.65 / 10.50 s (−7.3%, −1.4%) | 9.84 / 9.28 / 9.08 s (−7.7%, −2.2%) | 1,352,332 / 1,350,968 / 1,351,112 KB (noise) |

           Every C4 run beat every C3 run on user time, on both APKs. The saving is near the
           low end of the 2–2.5% estimate. Allocation counts and `shrink_block` self time were
           not re-measured.
       - **C5 (kept; `collect_doms` left as it is).** What changed:
         - `live_var_analysis.rs` `processLiveInfo`: one scratch `newIn` per run. Each block
           does `clear()` and then the same `or`(successors) / `andNot(defs)` / `or(uses)`
           sequence. When Java's `equals` says the result differs, the scratch is
           `std::mem::swap`ped into `liveInBlocks[blockId]`, and the displaced set becomes the
           next scratch. Nothing is allocated per block per iteration. `init_bit_set_array` is
           unchanged (each array was already one exact-size set per entry).
         - `ssa_transform.rs`: `process` allocates a `PlacePhiScratch { hasPhi, processed,
           workList }` once per method, and `placePhi` clears all three at the start of each
           call, matching Java's fresh locals. The dom-frontier walk re-reads
           `block.getDomFrontier()` at each `nextSetBit` step instead of cloning it, which is
           Java's own live iteration, because `addPhi` and the `insert(0, …)` never touch a
           frontier. The block list was already borrowed per access since C1, so there was no
           per-register copy left to remove.
         - `dominator_tree.rs` `collect_doms`: not changed. Its result is stored as the block's
           `doms` (in `apply`) or `postDoms` (in `PostDominatorTree`), so every call needs its
           own set and a scratch would not save anything. The `PostDominatorTree` intermediate is
           replaced in the next loop, but fusing the two loops would change the partial state
           left behind when an exception is caught by its `java_try`, so it stays as Java has it.
         - Checks: `cargo check --workspace --tests`; `cargo test -p jadx-core` passes; mini,
           oreo-a11y, AuroraStore and antennapod match their goldens at `-j 1` and at the
           default `-j`, with the same exit codes (0 for mini, 3 for the rest).
         - Timing, min of 3 runs interleaved baseline / C4 / C5 at `-j 1`:

         | APK | wall | user | max RSS |
         |---|---|---|---|
         | AuroraStore | 16.69 / 15.59 / 15.38 s (−7.8% vs baseline, −1.3% vs C4) | 14.52 / 13.36 / 13.18 s (−9.2%, −1.3%) | 1,816,608 / 1,816,328 / 1,816,812 KB (noise) |
         | antennapod | 11.20 / 10.47 / 10.41 s (−7.1%, −0.6%) | 9.82 / 9.09 / 8.96 s (−8.8%, −1.4%) | 1,352,940 / 1,353,140 / 1,351,968 KB (noise) |

           Every C5 run beat every C4 run on user time, on both APKs. The saving is near the
           1.5% estimate. The `BitSet::eq` comparison itself is unchanged (Java's `equals` runs
           as often as before), so the memcmp share is probably not near 0 as estimated.
           Allocation counts and memcmp were not re-measured.
       - **C6 (reverted: saving is noise).** What was tried, in the three planned files:
         - `requestUpdate` moved `changeType` into the stored `TypeUpdateEntry`; the override
           message read it back from the map.
         - `runUpdate` dropped a second `clone()` of the request's candidate type.
         - The listener registry became one compile-time `static` table of function pointers,
           so a `TypeUpdate` clone (one per `ArgsListUpdateCallback`/`InvokeUpdateCallback`) is a
           single refcount instead of two.
         - `inBounds(Set)` borrowed each bound handle from the set. The `inBounds(updateInfo, …)`
           snapshot `Vec` became an index walk over the live bounds set, with a debug assert
           that the length does not change.
         - `ArgsListUpdateCallback.finalResult` borrowed the final callback instead of cloning it.
         - The reservation was not done. Instrumented counts on AuroraStore (1M `apply` calls)
           show the plan's premise was wrong. Half of the calls make 0 updates; most of the rest
           make 2–3, and fewer than 6% make 8 or more. The request queue never holds more than
           1 entry (it is drained right after each push), and the callback queue rarely holds
           more than 3. Method SSA var counts run from 4 to over 1,000. Reserving by SSA var
           count would allocate far more bytes and save no allocations: the first insert
           allocates anyway, and regrowth happens only in the 4–7 update bucket (about 10% of
           calls). The `requestUpdate` allocations are the map's first-insert allocations, one
           pair per `apply` that makes an update, not regrowth.
         - Checks: `cargo check --workspace --tests`; `cargo test -p jadx-core` passes; mini,
           oreo-a11y, AuroraStore and antennapod matched their goldens at `-j 1` and at the
           default `-j`.
         - Timing, min of 3 runs interleaved baseline / C5 / C6 at `-j 1`:

         | APK | wall | user | max RSS |
         |---|---|---|---|
         | AuroraStore | 16.64 / 15.23 / 15.33 s | 14.57 / 13.22 / 13.24 s (noise) | 1,808,288 / 1,809,468 / 1,809,536 KB |
         | antennapod | 11.48 / 10.60 / 10.58 s | 9.86 / 9.05 / 9.04 s (noise) | 1,348,672 / 1,354,472 / 1,354,072 KB |

           The C6 and C5 runs overlap on both APKs, so the changes were reverted by restoring the
           three files. The rebuilt release binary is byte-identical to `jadx-rs-c5`.
         - Why the 1.5% estimate missed: a flat `perf` profile of the C6 build on antennapod
           puts `apply` self time at 2.1%. Its annotated hot instructions are spread over loads,
           bounds checks and loop back-edges (the inlined `verifyType`, the update map and
           rollback paths). There are no `lock`-prefixed refcount instructions among them, so
           there was little Arc or borrow-flag traffic left to remove. Removing these
           allocations would need one `TypeUpdateInfo` reused across `apply` calls. That
           buffer would need interior mutability on the shared `TypeUpdate` (`&self`) and a check
           that `apply` is never re-entered. That is not justified for at most about 1%, so it
           is left out.
25. **Large-app memory.** The owner's goal: every one of the 8 large Play Store apps (Spotify,
    Reddit, WhatsApp, Airbnb, Duolingo, Uber Eats, DoorDash, Candy Crush; `apks/play/<app>/base.apk`)
    finishes under an 8 GB cgroup cap at `-j 1`, Spotify at or below Java's peak RSS (Java jadx
    `-j 1 -Xmx6g`: 6.87 GB, 290 s), with output byte-identical to the goldens and no CPU/wall
    regression beyond noise. Before this round, jadx-rs was OOM-killed on 7 of the 8. The rules of
    21 and 23 apply unchanged: no caches, layout only, free what Java's GC would free and when,
    never keep more. This section records the diagnosis (worktree `wf/big` at 64f5ff9, temporary
    instrumentation since removed and kept outside the tree as `target/tmp/memstat-instr.patch` +
    `target/tmp/memstat-tmp_memstat.rs`) and the plan.
    a. *Goldens and baseline* (unmodified release build, `target/tmp/jadx-rs-baseline`, goldens
       `target/tmp/golden/<N>` at `-j 1`, Candy Crush in `golden/candycrush`; single runs, wall /
       user / max RSS; every APK but mini exits 3):
       | APK | `-j 1` |
       |---|---|
       | oreo-a11y | 3.32 s / 3.15 s / 501,392 KB |
       | AuroraStore-4.8.1 | 14.77 / 12.83 / 1,829,436 |
       | antennapod-3.12.3 | 9.36 / 8.71 / 1,367,220 |
       | newpipe-0.29.1 | 15.35 / 14.24 / 1,710,904 |
       | vlc-3.7.2 | 73.56 / 57.68 / 3,985,136 (the machine was swapping during this run; user time is inflated) |
       | mini | 0.08 / 0.06 / 103,092 |
       | candycrush (base.apk) | 44.01 / 38.59 / 4,905,672 |
       Use min-of-3 runs, taken when nothing else is running, for every later comparison.
    b. *How it was measured.* (1) A counting `#[global_allocator]` wrapper around mimalloc (live
       requested bytes). (2) A timeline printed every N top-level `ProcessClass.generateCode`
       calls: RSS, live bytes, units, loaded / retired / pinned bodies, `len` and capacity bytes
       of every body arena and of `Unit.code_vars`, class-state histogram, the number of
       `process(cls, false)` calls that reload a `GENERATED_AND_UNLOADED` class, and the root
       arenas. (3) Live bytes after each load sub-phase and each pre-decompile pass. (4) For Java:
       `jcmd <pid> GC.class_histogram` every 15–25 s during a `-j 1 -Xmx6g` run. Each histogram
       forces a full GC, so its total is the **live** heap, with exact per-class instance counts.
       The number of live `BlockNode`s is the progress axis that is common to both programs
       (blocks are almost never garbage in jadx-rs, see c). Java with histograms is much slower
       (Spotify 12:25 wall, 2,088 s user, 6,875,764 KB). Do not use those runs for timing.
       heaptrack was not needed.
    c. *Findings.*
       - **Nothing grows superlinearly.** Live memory grows linearly with the method bodies that
         stay loaded. Per live block: jadx-rs 2.26 KB (Spotify), 2.0 KB (Candy Crush), 1.95 KB
         (AuroraStore); Java 1.21 KB (Spotify) and 1.13 KB (Candy Crush). jadx-rs keeps
         **~1.8× Java's live bytes per retained body, on every app**. Small apps hide this
         because Java's RSS there is mostly heap it has not collected yet: Candy Crush Java live
         is 2.22 GB at 1.33M blocks, where jadx-rs is at ~3.7 GB. Java's 5.13 GB RSS on Candy
         Crush is mostly uncollected garbage. On Spotify, Java's live heap reaches **6.37 GB**
         (4.23M blocks) at the end, so Java runs right at `-Xmx6g`. jadx-rs, extrapolated to the
         end along the block axis, would need **~11.4 GB** live.
       - **Spotify timeline** (top-level classes done / live MB / RSS MB / loaded bodies /
         arena blocks): 1 / 1,724 / 1,844 / 104 / 0; 20,001 / 1,860 / 1,921 / 5,147 / 41k;
         30,001 / 3,465 / 3,635 / 60,708 / 765k; 40,001 / 5,304 / 5,654 / 128,546 / 1,607k;
         46,001 / 6,718 / 7,193 / 180,287 / 2,218k. It was killed before 48,001 of 75,061, about
         75 s in. The first ~10k classes (batches of classes without dependencies) leave nothing
         loaded. After that, every batch leaves its re-processed dependencies loaded
         (20,766 reloads of `GENERATED_AND_UNLOADED` classes by 46,001; Candy Crush 20,294 by the
         end, where 221,788 of 272,861 methods are loaded). **This retention is Java's own**
         (`ProcessClass.process(dep, false)` → `PROCESS_COMPLETE`, never unloaded; 23c, 22a) and
         stays.
       - **Where Spotify's 6.72 GB is at the kill** (n = 46,001): base after load 1.72 GB; arena
         slots of the loaded bodies 3.42 GB (`InsnArg` 12.98M / 990 MB, `InsnNode` 6.06M / 925,
         `BlockNode` 2.22M / 609, `AbstractRegion` 2.64M / 342, `SSAVar` 3.25M / 297,
         `IfCondition` 1.72M / 144, `MethodBody` 180k / 67, `LoopInfo` 37, the rest < 5 MB
         each); unit `code_vars` 3.21M / 220 MB; heap owned by body objects and node
         attributes (lists, attribute storage, type bounds, ...) ~1.36 GB. Not significant:
         retired bodies (48), pinned entries (150), per-class code output (not retained; NoOp
         code cache), the writer queue (none at `-j 1`), units (102k, small), per-unit vectors
         (none sized by a global ID count), dex buffers (87 MB live; read whole into memory as
         Java does).
       - **The 1.8×: objects Java has collected.** Live instance counts, Java at the end of
         Spotify vs jadx-rs arena entries scaled to the same block count (×4.28/2.22): insns
         6.80M vs 11.7M, args (Register + InsnWrap + Literal) 12.0M vs 25.0M, `SSAVar` 2.16M vs
         6.26M (jadx-rs: only 1.08M of 3.25M are in a `sVars` list), `CodeVar` 1.75M vs 6.2M,
         regions 2.22M vs 5.1M, `IfCondition` 0.84M vs 3.3M, `Compare` 0.75M vs 2.34M, blocks
         4.28M vs 4.28M. Arenas are append-only (21a, 23e). An object that a pass removes,
         replaces, wraps or re-creates (SSA renaming, `CodeShrinkVisitor` wraps, region and
         `IfMakerHelper` retries, `InitCodeVariables.rerun`, type-inference rollbacks) keeps its
         slot and its owned heap until the whole body is dropped. In Java the object is
         unreachable at that point and the GC frees it. For a body that `codegen` unloads right
         after processing, this costs nothing extra. For a retained body (all of them by the end
         of a large app) it is kept until teardown. Projected to the end of Spotify:
         ~3.1 GB of dead slots (args 1.04 GB, insns 0.78, `SSAVar` 0.39, regions 0.39,
         CodeVars 0.31, conditions 0.21) plus ~0.9 GB of heap they own. This is **~4 GB of the
         ~5 GB gap**. Java frees these objects in its GC as soon as nothing references them.
       - **Live objects are also larger than Java's.** `AttributeStorage` (embedded in every
         `AttrNode`: insns, args, blocks, regions, ...) is 40 B: kind byte + `EnumSet<AFlag>` u64
         + `Vec` 24 B. Java's is 24 B, plus a map only when the node has an attribute (3.3M maps
         for 11.5M storages on Spotify). Arena element sizes: `InsnNode` 160 B (Java ~40–48 B per
         subclass object + list), `InsnArg` 80 B (Java `RegisterArg` 32 B), `BlockNode` 288 B,
         `AbstractRegion` 136 B, `SSAVar` 96 B, `IfCondition` 88 B, `CodeVar` 72 B. Root nodes:
         `MethodNode` 400 B (Java 122 B), `FieldNode` 176 B (Java 48 B), `MethodInfo` ~190 B.
       - **Base after load** (Spotify, live MB after each step): inputs 87 (RSS 356);
         `load_classes` 1,153 (+1,066: 106k classes, 512k methods, 407k fields; root arena
         slots ~480 MB of it, root arenas exactly sized by then); resources 1,251; clsp 1,413;
         pre-decompile 1,671 (`UsageInfoVisitor` +159 live, with a transient RSS spike to
         2,631 MB that mimalloc gives back by the first class: RSS 1,839 at n = 1); 1,724 at the
         first class. Java's base is ~1.26 GB (its live heap at 573k blocks, 1.95 GB, minus
         1.21 KB per block).
       - **RSS vs live**: RSS was 7.19 GB at 6.72 GB live (+7%).
    d. *Plan* (biggest first; one agent per item, 21e protocol: module tests, `diff -r` against
       all seven goldens at `-j 1` and default `-j`, min-of-3 wall / user / RSS on AuroraStore,
       Candy Crush and Spotify (`MemoryMax=8G`), revert on any output change; expected savings
       are for the end of Spotify, projected from c):
       - **L1. Sweep retained bodies (free what Java's GC frees).** ~4.0 GB on Spotify
         (Candy Crush ~1.5 GB, AuroraStore ~0.5 GB). When `ProcessClass.process` leaves a class
         loaded (the `Ok(None)` exit and the `DONT_UNLOAD_CLASS` branch, where
         `Unit::compact_bodies` runs today), do a mark phase over the unit:
         - **Roots:** each loaded body's `basic_blocks`, `enter_block` / `exit_block`, `region`,
           `s_vars`, `this_arg`, `args_list`, `exception_handlers`, `loops_list` and
           `instructions` (if not null); every attribute on the unit's `MethodNode` /
           `ClassNode` / `FieldNode`s that holds a body ID or a `BodyRef` (`ForceReturnAttr`,
           `EnumClassAttr`'s `EnumField.constr_insn`, ...); `CodeVar.ssa_vars` `BodyRef`s,
           traced unit-wide because CodeVars cross bodies.
         - **Trace:** every ID-holding field of every body type and of every body attribute
           (`PhiListAttr`, `SpecialEdgeAttr`, `EdgeInsnAttr`, `RegionRefAttr`, `LoopLabelAttr`,
           `LoopInfo`, `ExcSplitCrossAttr`, `TmpEdgeAttr`, catch / handler / try attributes,
           `DeclareVariablesAttr`, ...). Implement it as a `trace` method next to each struct.
           Back it with a checked audit, a script under `tools/` that lists every type containing
           a body ID type and fails if one has no `trace`.
         - **Storage:** keep every ID, so identities, epochs and `identity_hash_stand_in` order
           do not change and no holder is rewritten (the reason 23e(1) rejected compaction).
           `Arena` (and `GenArena` for `code_vars`) gets a sparse mode: the dense `items` of the
           marked objects plus `remap: Box<[u32]>` (ID → index, `DEAD` sentinel; 4 B per dead
           ID instead of the slot and its owned heap). `alloc` in sparse mode appends to both.
           Reading a `DEAD` ID panics with "swept object". It never aliases, so a missed holder
           shows up loudly in the goldens instead of silently corrupting output. Dense bodies
           (everything being processed) keep today's indexing; the sparse branch is cold.
         - **Skip the sweep** when the unit is re-entered (the `with_class_unit` path where
           `cx.unit.top == top`: an outer pass of the same unit may hold IDs in locals), when the
           unit has a pinned or retired body (rare: 150 pins on Spotify), and skip only the
           `code_vars` part when `code_vars_escaped` (23 M3).
         - **Roll out in two steps.** First an audit build that marks dead objects without
           freeing them and panics on any read of one. Run it on all 7 APKs and
           `cargo test -p jadx-core` until clean, then enable freeing.
         - **Java semantics:** this is the GC rule, no more. An object unreachable from every
           root can't be read by any Java code, so freeing it can't change output.
         - **Side task:** count arena allocations per pass on AuroraStore and compare them with
           the Java `new` sites of those passes. A pass that allocates where Java mutates in
           place (copies made for the borrow checker) is a port bug, and fixing it also saves CPU.
         - **Cost:** the mark is O(objects) once per retained load. Gate on min-of-3 user time.
         - Files: `ir/arena.rs`, `ir/context.rs`, `core/process_class.rs`, a `trace` impl in
           each file with a body-ID-holding struct, `tools/` audit script.
       - **L2. Thin `AttributeStorage`.** ~0.5 GB on Spotify (~25M live attribute nodes after
         L1, about −20 B each net). 40 → 16 B: fold the `AttributeStorageKind` byte into an unused
         `EnumSet<AFlag>` bit (63 flags use bits 0–62), and store `attributes` as a thin vector
         (one pointer, with length and capacity in the heap block; null when empty, which is
         Java's lazy map). Insertion order, linear scan and API stay as they are (21 bound).
         Add a size assertion. Files: `core/dex/attributes/attribute_storage.rs`,
         `attr_node.rs`; possibly a small `jadx-java` thin-vec type (no new crates: offline).
       - **L3. Smaller `InsnNode` and `InsnArg`.** ~0.35 GB. Box the large, rare
         `InsnNodeKind` payloads (`FillArrayData`, `SwitchData`, `TernaryInsn`,
         `FilledNewArrayNode`, `InvokeCustom*`, ...; measure each variant's `size_of` first) so
         the kind is ≤ 16 B: `InsnNode` 160 → ≤ 112 B before L2 (6.8M live). In `RegisterArg`,
         move the rare `s_var_view: Option<Arc<ForeignSsaVar>>` (only stored-insn copies have it)
         out of the inline variant so `InsnArg` drops to ≤ 72 B (12M live). Size assertions
         next to each struct. Files: `core/dex/nodes/insn_node.rs`, `core/dex/instructions/*`,
         `core/dex/instructions/args/insn_arg.rs`, `register_arg.rs`, `ir/insn_tree.rs`.
       - **L4. Smaller root nodes.** ~0.25 GB (Spotify: 512k methods, 407k fields, 585k method
         infos). Box the fields of `MethodNode` (400 B) that are empty for most methods
         (`type_parameters`, `unresolved_used`, `methods_used`, `java_node`, ...), and the same
         for `FieldNode` (176 B) and `MethodInfo`. Measure the occupancy of each field first
         (23f M2 pattern). Files: `core/dex/nodes/method_node.rs`, `field_node.rs`,
         `core/dex/info/method_info.rs`.
       - **L5. Smaller `BlockNode`, `AbstractRegion`, `IfCondition`.** ~0.25 GB (4.28M blocks,
         2.2M regions after L1). Box the block's dominance sets that Java nulls in
         `BlockProcessor.clearBlocksState` (`doms`, `dom_frontier`) and `dominates_on`, and the
         rarely set region and condition fields. Measure what is set in retained bodies first.
         Files: `core/dex/nodes/block_node.rs`, `core/dex/regions/*`,
         `core/dex/regions/conditions/if_condition.rs`.
       Projected Spotify end: ~11.4 GB live → ~6.0 GB live (RSS ~6.5 GB), below Java's
       6.87 GB. L1 alone (~7.4 GB live, ~7.9 GB RSS) is about at the cap, so L2 is needed for a
       margin. After L1–L2, check Reddit, WhatsApp, Airbnb, Duolingo, Uber Eats and DoorDash
       under the cap. **Rejected:** unloading `PROCESS_COMPLETE` dependency classes (Java keeps
       them; output-relevant, 22a); compacting with renumbered IDs (23e(1)); freeing at Java's
       `remove` calls (removal is not unreachability, 23e(2)); allocator purge tuning for the
       7% RSS slack (not a layout fix, and it does not change the live set).
    e. *L1 outcome (implemented).* `ir/sweep.rs` (`Trace`, `Marker`), `Unit::sweep` +
       `MethodBody::trace_roots` (`ir/context.rs`), sparse `Arena` / `GenArena` (`ir/arena.rs`),
       `retained_unit` (`core/process_class.rs`), a `Trace` impl next to every body-ID holder,
       `Attr::trace` and `ITypeBound::trace` (required trait methods, no-op where the type holds no
       body ID), audit script `tools/sweep_trace_audit.py` (122 direct holder types; pass-local
       ones listed with the reason; exits 1 on an untraced holder).
       - **Where:** `retained_unit` replaces the two `compact_bodies` calls of
         `ProcessClass.process`: sweep, then `compact_bodies`. It sweeps only when no frame up the
         stack can hold this unit's IDs in locals: `Unit.busy` (incremented around the
         `java_try` body of every `process` on the unit, decremented after it, so a throw that
         escapes uncaught leaves it > 0 and disables sweeping for that unit: the safe side) must be
         1, and the unit must not be parked further up the `with_unit` chain (A -> B -> A).
         Note the plan's "skip the `cx.unit.top == top` path" was too strict: the top-level
         `ClassNode::decompile` already holds the unit through `root.with_class_unit`, so every
         codegen `process` takes that path; `busy` counts actual `process` frames instead.
       - **Marking:** roots are each loaded body's `MethodNode` fields, every block and every
         rare-arena object (blocks, insn containers, loops, handlers and try blocks are never
         swept, so they are all roots: conservative, Java and jadx-rs have the same block count),
         the attributes of the unit's method nodes (bare IDs in the method's own body), and of its
         class and field nodes and body-less methods (only `BodyRef`s / `InsnTree`s resolve there).
         "The unit's classes" are every class under a top of the unit (`RootNode::unit_member_tops`:
         its own top, every top linked into it by `link_units`, transitively, through the reverse
         index `unit_link_sources`, and every top split off it by `keep_class_unit_on_top_change`,
         recorded in `unit_extra_tops`), plus the parent class of every body entry and every class
         under that class's current top. An inlined anonymous class of another top-level class, or
         a class moved by `notInner`, with no loaded body here still has its attributes traced.
         `InsnTree`s keep their source body's `SSAVar`s (the `copy_into` same-body path reads
         them). CodeVars are traced unit-wide (their `BodyRef<SsaVarId>`s cross bodies); when
         `code_vars_escaped` every CodeVar is a root. Anything the marker cannot resolve (bare ID
         outside a body, ID past its arena, a reachable object already freed, a CodeVar of a
         dropped generation) abandons the sweep of the unit; nothing is freed. Units with a pinned
         or retired body are skipped.
       - **Storage:** `Store<T>` behind both arenas: dense `items` until a sweep frees something,
         then `items` is emptied and a boxed `Sparse { items, map }` holds the live objects in
         ID order and `map[id]` (`DEAD` = freed; 4 B per ID). The read fast path stays the dense
         bounds check alone (`i < items.len()`, which a sparse store always fails); the sparse
         lookup is out of line. A first version with an `Option<Box<Remap>>` checked on every
         read cost +3.4% user time on AuroraStore by itself; this layout costs nothing measurable.
         A dense arena stays dense when `dead * size_of::<T>() < 4 * ids`. `alloc` keeps working
         after a sweep. A read of a freed ID panics with "swept object", never aliases. That
         panic is a port bug, not a Java exception: `java_try` re-raises it with `resume_unwind`
         like a guard conflict (18g), so a tracing hole fails the run instead of turning into a
         class process / codegen error comment. A low-garbage arena left dense keeps its dead
         objects readable (stale, as the object Java's GC had not yet collected would be), so
         such a read is harmless in production and only audit mode reports it.
       - **Audit** (`JADX_SWEEP_AUDIT=1`, kept as a debug switch): marks unreachable objects dead
         without freeing them (reads still panic) and prints every sweep and every abandoned one
         on stderr. Clean on all 7 APKs (0 "swept object" panics, 0 abandoned sweeps, output
         identical; e.g. AuroraStore 10,985 sweeps / 5.88M dead objects, newpipe 9,063 / 5.88M,
         vlc 16,091 / 11.4M, Candy Crush 32,986 / 15.5M) and under `cargo test -p jadx-core`.
       - **Effect on object counts** (Spotify, temporary timeline instrumentation, live arena
         entries per live block at n = 65,001): insns 1.56 (Java 1.59), args 2.79 (Java 2.80),
         `SSAVar` 0.52 (Java 0.50), regions 0.53 (Java 0.52), `IfCondition` 0.20 (Java 0.20),
         CodeVars 0.45 (Java 0.41). L1 reaches Java's live object counts: what remains of the
         gap is object size (L2-L5) and owned heap. Live bytes per block went from 3.03 KB to
         1.90 KB (Java 1.21).
       - **Results** (`-j 1`, min of 3 alternating with `target/tmp/jadx-rs-baseline`, wall /
         user / max RSS): AuroraStore 14.63 s / 12.71 s / 1,812,416 KB -> 14.65 / 12.97 /
         1,464,808 (-19% RSS); antennapod 10.02 / 8.70 / 1,348,336 -> 9.88 / 8.94 / 1,136,624
         (-16%). Single runs: Candy Crush 4,905,672 -> 3,906,564 KB (-20%), vlc 3,985,136 ->
         3,252,256, newpipe 1,710,904 -> 1,367,080, oreo-a11y 501,392 -> 463,228. User time
         +2-3% (the mark, ~1.2% in a profile, plus freeing what the baseline never freed); wall
         within noise. Output byte-identical to all seven goldens at `-j 1` and the six DEV APKs
         at default `-j`.
       - **Spotify** (`MemoryMax=8G`, `-j 1`): still OOM-killed, but after ~100 s with 75,681
         `.java` files written (Java writes 82,728 in total; the baseline was killed at 49,047).
         The timeline run showed RSS 7.53 GB / live 6.97 GB at n = 65,001 (baseline: 7.19 GB at
         n = 46,001). As projected in d, L1 alone is not enough; L2 (and L3-L5) must shrink the
         live objects, whose count now matches Java's.
    f. *L2 outcome (implemented).* `AttributeStorage` is 16 B (was 40 B), with a const size
       assertion. Every `AttrNode` (insns, args, blocks, regions, conditions, method/field/class
       nodes) shrinks by 24 B.
       - **Kind bit:** `flags` is the raw `EnumSet<AFlag>` bit word (`u64`). Bit 63 is
         `EMPTY_KIND_BIT`, the `EmptyAttrStorage` runtime class. Java's static check keeps
         `AFlag` below 64 constants, so bit 63 is never a flag. `kind()` reads the bit. The
         private `flags()` / `set_flags()` helpers give the `EnumSet` view without the bit and
         write it back with the bit kept, so `clear_flags`, `add_all` and the rest never touch
         the kind. `jadx-java` `EnumSet` gained `bits()` / `from_bits()` (layout helpers, not
         Java).
       - **Thin vector:** `attributes` is `java::thin_vec::ThinVec` (new, `jadx-java`). It is one
         `Option<NonNull<Header>>`, null when empty. The `u32` length and capacity sit in the
         heap block before the elements. It has `Vec`'s order and growth (minimum 4, doubling),
         `push`, `remove`, `retain` (leaks rather than double-drops if the predicate panics) and
         the slice API through `Deref`. Insertion order, the linear scan, the first
         `with_capacity(2)` and the reset to unallocated when empty are unchanged.
       - Callers changed from the `kind` field to `kind()` (`attr_node.rs`). The
         `BlockNode` assertion went from 288 to 264 B.
       - **Results:** `-j 1`, min of 3 alternating with `target/tmp/jadx-rs-baseline` (the
         pre-L1 build), wall / user / max RSS:
         - AuroraStore: 13.07 s / 12.49 s / 1,850,824 KB -> 13.20 / 12.62 / 1,392,856
         - antennapod: 8.98 / 8.55 / 1,383,364 -> 9.08 / 8.68 / 1,087,376
         - Against the L1 numbers in e, RSS is about 5% lower on both (1,464,808 -> 1,392,856;
           1,136,624 -> 1,087,376).
         - Wall versus the baseline is +1.0% / +1.1%. That includes L1's mark cost, so L2 itself
           adds no measurable time.
         - Single runs: vlc 3,068,424 KB (L1 3,252,256), Candy Crush 3,656,048 (L1 3,906,564),
           newpipe 1,285,136 (L1 1,367,080), oreo-a11y 438,308 (L1 463,228).
         - Output is byte-identical to all seven goldens at `-j 1`, and to the six DEV APKs at
           default `-j`. `cargo test -p jadx-core` passes.
       - **Spotify** (`MemoryMax=8G`, `-j 1`): still OOM-killed, after about 112 s (8G peak).
         Two runs wrote 86,997 and 86,804 `.java` files before the kill (L1: 75,681). The file
         count is not a completion fraction:
         - Java's reference run writes only 82,728 files. Its progress log stops at 60,214 of
           75,061 before "finished with errors".
         - Every Java file is present in the jadx-rs output. jadx-rs has 4,269 more, for example
           `androidx/appcompat/widget/ActionBarOverlayLayout.java`.
         - So Java's 6.87 GB peak comes from a run that did not process every class. Check that
           before using it as the L3-L5 target.
         - L3-L5 are still needed.
    g. *L3 outcome (implemented).* `InsnNode` 136 -> 88 B (`InsnNodeKind` 64 -> 16 B) and
       `InsnArg` 56 -> 48 B (`InsnArgKind` 24 -> 16 B, `RegisterArg` 24 -> 12 B). Const size
       assertions sit next to each struct.
       - **Variant sizes** measured before the change: `SwitchInsn` 64, `InvokeCustomRawNode` 48,
         `SwitchData` 40, `InvokePolymorphicNode` 32, `PhiInsn` 32, `InvokeCustomNode` 28,
         `FillArrayData` 24, `IfNode` 24, `ConstStringNode` 16, `IndexInsnNode` 16,
         `FillArrayInsn` 12, every other variant 8 B or less.
       - **Boxed:** every payload over 8 B, or over 12 B for a 4-byte-aligned one:
         `ConstStringNode`, `IfNode`, `FillArrayData`, `PhiInsn`, `SwitchData`, `SwitchInsn`,
         `InvokeCustomNode`, `InvokeCustomRawNode`, `InvokePolymorphicNode`.
       - **Kept inline:** `IndexInsnNode` (16 B, very common) fits through `InsnIndex`'s tag
         niche. The assertion on `InsnNodeKind` catches a compiler that stops doing this. Matches
         and field access go through `Box`'s auto-deref, so only the constructors and the
         `detached_copy` arms changed.
       - **`RegisterArg.s_var_view`** (`Option<Arc<ForeignSsaVar>>`) is gone from the arg. It now
         lives in `RareArenas.s_var_views`, a `Vec<(ArgId, Arc<ForeignSsaVar>)>` sorted by
         `ArgId` and read through `MethodBody::s_var_view` with a binary search. The tree-local
         copy is `InsnTree.arg_s_var_views`.
         - Only `InsnTree::copy_out` and `copy_into` set a view, exactly where the old
           `detached_copy` did: a cross-body attach takes it from `ssa_var_views` for a register
           with an `sVar`. A register without an `sVar` keeps the view it already had.
         - The view stays independent of a later `setSVar` / `resetSSAVar`, as before.
         - `IdMap::ssa_var_view` was removed. `NamedArg` (rare) is boxed.
       - **Results:** `-j 1`, min of 3 alternating with `target/tmp/jadx-rs-baseline` (pre-L1),
         wall / user / max RSS:
         - AuroraStore: 13.09 s / 12.49 s / 1,848,120 KB -> 13.17 / 12.62 / 1,335,676
           (L2: 1,392,856, so -4.1% from L3)
         - antennapod: 9.00 / 8.57 / 1,381,832 -> 9.05 / 8.67 / 1,035,300 (L2: 1,087,376, -4.8%)
         - Wall versus the baseline is +0.6% on both, which includes L1's mark cost. Against the L2
           numbers in f (13.20 s / 9.08 s), L3 adds no time.
         - Single runs: Candy Crush 3,478,600 KB (L2: 3,656,048), vlc 2,902,980 (L2: 3,068,424),
           newpipe 1,204,496 (L2: 1,285,136), oreo-a11y 421,456 (L2: 438,308).
         - Output is byte-identical to all seven goldens at `-j 1` and to the six DEV APKs at
           default `-j`. `cargo test -p jadx-core` passes.
       - **Spotify** (`MemoryMax=8G`, `-j 1`): **finishes** ("finished with errors, count: 909",
         exit 3, 101,680 `.java` files).
         - Two runs: 132.2 s wall / 120.7 s user / 8,292,492 KB max RSS, and 133.9 / 122.5 /
           8,304,952.
         - The peak is within ~1% of the 8 GiB cap (8,388,608 KB), and above Java's 6.87 GB
           (whose run did not process every class, see f). With that little headroom, normal
           run-to-run variation can still get it killed, so Spotify does not count as safely
           under the cap.
       - **Other six play apps** (`MemoryMax=8G`, `-j 1`, one run each with the L3 binary):
         - OOM-killed: Reddit (~123 s, 77,745 files written), WhatsApp (~243 s, 79,838),
           Uber Eats (~95 s, 50,719), DoorDash (~117 s, 58,026).
         - Duolingo **finishes** (exit 3, 723 errors, 78,870 files): 123.1 s wall / 112.7 s user /
           7,337,044 KB.
         - Airbnb **aborts on a stack overflow** on the main thread (`has overflowed its stack`)
           after 184 s at 7,842,096 KB, with 49,197 files written. This is a separate bug from the
           memory problem and needs its own fix. It does not show whether Airbnb would fit.
       - **The 8 GB target is not met after L3.** Only 2 of 8 apps finish (Spotify with ~1%
         margin, Duolingo). L4-L5 are still needed, and the target counts as met only once all
         eight run under `MemoryMax=8G`.
    h. *L4 outcome (implemented).* `MethodNode` 376 -> 168 B, `FieldNode` 120 -> 88 B,
       `MethodInfo` 112 -> 96 B, `SectionReader` 184 -> 56 B. Const size assertions sit next to
       each struct.
       - **Occupancy** measured first (Candy Crush, after load: 272,861 methods, 200,576 fields,
         335,542 method infos):
         - `java_node`: 0 methods, 0 fields (only API users call `setJavaNode`).
         - `type_parameters`: 1,018 methods non-empty. `unresolved_used`: 76,140.
         - `methods_used`: 162,865 non-empty, 431,995 entries in 52 MB of `HashMap` heap, plus
           120 B inline in every method.
         - `code_reader`: 253,922 methods. Each holds its own `SectionReader` (184 B), which
           holds a full copy of the `DexReader` (136 B, including the `DexHeader`).
       - **Changes:**
         - `MethodNode.java_node` and `FieldNode.java_node` are `Option<Box<..>>` (40 -> 8 B).
         - `methods_used` is `Option<Box<HashSet<MethodNodeKey>>>`. `None` is Java's initial
           `new HashSet<>()`; `addUsed` and `getUsed` create the box.
         - `MethodNodeKey` is 40 -> 12 B (`id`, `mth_info`, `hash`). The copies of `shortId` and
           `declClass.type` are gone. Its equality is now `id ==` or `mth_info ==`, which is the
           same relation: every `MethodInfo` comes from `InfoStorage.uniqueMethods`, keyed by
           exactly that pair and never cleared, so two different `MethodInfoId`s never have an
           equal pair. This also shrinks the transient `UsageInfo` sets.
         - `MethodNode.arg_types` is `Option<Box<[ArgType]>>`. `None` is the list Java shares
           with `mthInfo` (`this.argTypes = mthInfo.getArgumentsTypes()`), read through
           `get_arg_types`. `updateTypes` and `updateArgTypes` store their own list.
         - `type_parameters` and `unresolved_used` are `ThinVec`. `ThinVec` gained an
           exact-capacity `From<Vec<T>>`. `MethodInfo.arg_types` is `Box<[ArgType]>`. All four
           are only ever read as slices.
         - `DexReader` (`jadx-dex-input`) keeps its four final fields in one
           `Arc<DexReaderFields>`, so a clone is a pointer copy. Nothing mutates a `DexReader`.
           The clone taken while the constructor reads the header still sees `header == None`.
         - Not changed: `use_in` (callers mutate it as a `JList` through `get_use_in_mut`).
           `AccessInfo`'s per-node `Shared` allocation stays too, because
           `FixAccessModifiers` compares it by identity.
       - **Results:** `-j 1`, min of 3 alternating with `target/tmp/jadx-rs-baseline` (pre-L1),
         wall / user / max RSS:
         - AuroraStore: 14.79 s / 12.62 s / 1,819,372 KB -> 13.94 / 12.61 / 1,276,044
           (L3: 1,335,676, so -4.5% from L4)
         - antennapod: 9.90 / 8.64 / 1,356,416 -> 9.25 / 8.61 / 991,684 (L3: 1,035,300, -4.2%)
         - User time is unchanged. This session's baseline walls were higher than in g (machine
           noise), so the wall gain is not attributed to L4.
         - Single runs: Candy Crush 3,339,072 KB (L3: 3,478,600), vlc 2,789,568 (L3: 2,902,980),
           newpipe 1,168,464 (L3: 1,204,496), oreo-a11y 401,208 (L3: 421,456).
         - Output is byte-identical to all seven goldens at `-j 1` and to the six DEV APKs at
           default `-j`. `cargo test -p jadx-core` passes.
       - **Spotify** (`MemoryMax=8G`, `-j 1`, one run): **finishes** ("finished with errors,
         count: 909", exit 3, 101,680 `.java` files). 134.0 s wall / 122.3 s user /
         8,033,584 KB max RSS. That is -259 MB from L3's 8,292,492, with 4.2% headroom to the
         8 GiB cap. It is still above Java's 6.87 GB (which, per f, did not process every class).
         - The other six play apps were not re-run with L4. L5 is still needed.
    i. *L5 outcome (implemented).* `BlockNode` 264 -> 232 B, `AbstractRegion` 112 -> 56 B,
       `IfCondition` 64 -> 32 B. Const size assertions sit next to each struct.
       - **Occupancy** measured first (Candy Crush, every loaded body at the end of the run,
         temporary instrumentation since removed: 1.57M blocks, 909k regions, 364k conditions in
         222k bodies):
         - Blocks: `doms` set on all (14% of the `EmptyBitSet` kind), `dom_frontier` on 97%,
           `idom` on 86%. So boxing the dominance data that `BlockProcessor.clearBlocksState`
           nulls, as d planned, would save nothing: Java never nulls it after block processing,
           and retained bodies keep it. `post_doms` is of the `EmptyBitSet` kind on 83%,
           `i_post_dom` is set on 17%, `cleanSuccessors` is a distinct list on 3.7%.
         - Regions: `Region` 74%, `IfRegion` 22%, `LoopRegion` 1.6%, `TryCatchRegion` 1.5%,
           `SynchronizedRegion` 0.5%, `SwitchRegion` 0.5%. Payload sizes before: `TryCatchRegion`
           80, `LoopRegion` 80, `IfRegion` 48, `SwitchRegion` 40, `SynchronizedRegion` 32,
           `Region` 24 (kind enum 88).
         - Conditions: `COMPARE` 90% (args always `Collections.emptyList()`), `OR` 4.6%,
           `AND` 4.1%, `NOT` 1.2%, `TERNARY` < 0.1%.
       - **Changes:**
         - `BlockNode.post_doms` is `Option<Box<BitSet>>`. `None` is a value of the `EmptyBitSet`
           kind: `setPostDoms` stores every such value as `None` (they are all equal, and resolved
           question 5 already makes each `EMPTY` use a fresh value), and `get_post_doms` returns a
           shared read-only one (`EMPTY_POST_DOMS`, a `LazyLock` constant: Java's
           `EmptyBitSet.EMPTY`). No caller mutates `postDoms` in place.
         - `idom` / `i_post_dom` are `u32` with `NO_BLOCK = u32::MAX` for null (16 -> 8 B).
         - `cleanSuccessors` is `clean_own: Option<Box<JList>>` plus a `clean_set` flag in padding
           (16 -> 8 B). The `CleanSuccessors` enum stays as the computed value
           (`Unset` / `SameAsSuccessors` / `Own`), so `lock()`'s alias test is unchanged.
         - `AbstractRegionKind` boxes `SwitchRegion`, `SynchronizedRegion`, `TryCatchRegion` and
           `LoopRegion` (4.1% of regions together). `ConditionRegion.condition_blocks` (only ever
           replaced whole) is a `ThinVec`, so `IfRegion` is 32 B and the enum 32 B.
         - `IfCondition.args` is `Option<Box<JList<CondId>>>`. `None` is the `COMPARE`
           constructors' `Collections.emptyList()`, and `addArg` on it still throws UOE.
           `new IfCondition(mode, args)` boxes the list it gets, whatever its kind, and the
           detached copy maps `None` to `None`. `compare` is a `u32` with `NO_COMPARE`, so it
           shares a word with `mode`.
       - **Results:** `-j 1`, min of 3 alternating with `target/tmp/jadx-rs-baseline` (pre-L1),
         wall / user / max RSS:
         - AuroraStore: 14.37 s / 12.59 s / 1,820,448 KB -> 13.28 / 12.46 / 1,219,900
           (L4: 1,276,044, so -4.4% from L5)
         - antennapod: 9.57 / 8.57 / 1,358,700 -> 8.93 / 8.51 / 961,292 (L4: 991,684, -3.1%)
         - User time is not higher than the baseline's (it includes L1's mark cost).
         - Single runs: Candy Crush 3,198,984 KB (L4: 3,339,072), vlc 2,663,360 (L4: 2,789,568),
           newpipe 1,119,724 (L4: 1,168,464), oreo-a11y 394,256 (L4: 401,208).
         - Output is byte-identical to all seven goldens at `-j 1` and to the six DEV APKs at
           default `-j`. `cargo test -p jadx-core` passes.
       - **Spotify** (`MemoryMax=8G`, `-j 1`, one run): **finishes** (exit 3, 101,680 `.java`
         files). 134.1 s wall / 123.4 s user / 7,717,600 KB max RSS. That is -316 MB from L4's
         8,033,584, with 8.0% headroom to the 8 GiB cap. It is still above Java's 6.87 GB
         (whose run, per f, did not process every class).
       - **Play apps re-run with L5** (same binary, `MemoryMax=8G MemorySwapMax=0`, `-j 1`, one
         run each except Spotify; output written then deleted):
         - Spotify, min of 3: **finishes** (exit 3, 909 errors, 101,680 `.java`). 130.6 s wall /
           118.8 s user / **7,734,420 KB** max RSS (runs: 7,743,044 / 7,739,340 / 7,734,420).
           That is 7.8% under the 8 GiB cap and about 12% above Java's 6.87 GB.
         - Duolingo: **finishes** (exit 3, 723 errors, 78,870 `.java`). 121.7 s / 110.1 s /
           6,768,040 KB. The cgroup reported a 7.2G peak, which includes page cache.
         - Reddit: **OOM-killed** at 143 s (90,262 `.java` written).
         - WhatsApp: **OOM-killed** at 272 s (89,180 `.java` written).
         - Uber Eats: **OOM-killed** at 108 s (57,626 `.java` written).
         - DoorDash: **OOM-killed** at 128 s (63,074 `.java` written).
         - Airbnb: **aborted by a main-thread stack overflow** at 184 s (exit 134), not by memory:
           7,335,512 KB max RSS, 49,197 `.java` written. This is a separate recursion-depth
           bug that the earlier OOM kill (section 25 logs) had been hiding.
         - So the round's goal (all eight under 8 GB) is **not met**. L1-L5 shrink per-body
           layout by a constant factor, and four apps still exceed the cap. What is left is
           retained volume (what stays live across the run), not node size. The next step is the
           RSS/structure timeline on Reddit or Uber Eats (the fastest to OOM).
26. **Large apps, round 2.** Goal unchanged from 25: all 8 play apps finish at `-j 1` under
    `MemoryMax=8G MemorySwapMax=0`, output byte-identical to the goldens, no CPU/wall regression
    beyond noise (3%). State after 25: Spotify 7.73 GB / 129 s and Duolingo 6.78 GB / 120 s
    finish; Reddit, WhatsApp, Uber Eats and DoorDash are OOM-killed; Airbnb aborts on a stack
    overflow. This section is the diagnosis (worktree `wf/big2` at efa86ac) and the plan. The
    temporary instrumentation has been removed. It is kept as `target/tmp/memstat26-instr.patch`
    plus `target/tmp/memstat26-tmp_memstat.rs`, and the heaptrack summarizer as
    `target/tmp/htsum.py`.
    a. *Goldens and baseline.* Unmodified release build, saved as `target/tmp/jadx-rs-baseline`.
       Goldens are in `target/tmp/golden/<N>` at `-j 1` (Candy Crush in `golden/candycrush`).
       Single runs, wall / user / max RSS. Every APK exits 3 except mini.
       | APK | `-j 1` |
       |---|---|
       | oreo-a11y | 3.49 s / 3.22 s / 377,276 KB |
       | AuroraStore-4.8.1 | 13.91 / 12.68 / 1,212,068 |
       | antennapod-3.12.3 | 9.71 / 8.73 / 950,440 |
       | candycrush (base.apk) | 42.68 / 38.51 / 3,195,696 |
       | newpipe-0.29.1 | 15.84 / 14.13 / 1,122,928 |
       | vlc-3.7.2 | 36.05 / 33.04 / 2,664,380 |
       | mini | 0.07 / 0.05 / 98,844 |
    b. *Airbnb stack overflow (problem 1).*
       - **How it was found.** `gdb -batch -ex run -ex bt` on the release binary under the 8G cap.
         `SIGSEGV` hits thread `main`, the thread `jadx-cli/src/main.rs` spawns with
         `JAVA_MAIN_STACK` = 1 GiB. The stack pointer is at the bottom of the 1 GiB mapping, so
         the whole reservation was used.
       - **The recursion.** The innermost frame is `SSAVar::update_used_in_phi_list` <-
         `InsnNode::rebind_args_base` <- `TernaryInsn::rebind_args`, repeated. Each
         `TernaryInsn::rebind_args` frame is 96 B (6 pushes, the return address, `sub $0x28`),
         so 1 GiB holds about 11M frames. Each frame also keeps the `Vec` returned by
         `IfCondition::get_register_args` alive.
       - **Why it never ends.** Java `TernaryInsn.rebindArgs` (TernaryInsn.java:95-103) calls
         `parentInsn.rebindArgs()` for each register of its condition. A condition register whose
         parent instruction is the ternary itself (or a cycle back to it) recurses forever. Java
         recurses forever here too.
       - **Call path.** `ProcessClass.process` -> `DepthTraversal.visit(IfRegionVisitor, mth)` ->
         `IfRegionVisitor.process` -> `DepthRegionTraversal.traverseInternal` ->
         `TernaryMod.processRegion` -> `makeTernaryInsn` -> `ternInsn.rebindArgs()`
         (TernaryMod.java:134).
       - **The method.** `defpackage.yl52.ɪ(int, mj60, fj60, cfv0, tk60, eek, int):void`
         (Airbnb `base.apk`).
       - **What Java does.** jadx decompiles on executor threads (`Utils.simpleThreadFactory`, a
         plain `new Thread`). These get the JVM default stack (`ThreadStackSize` = 1024 KB on
         JDK 25 x86_64), and jadx sets no stack size anywhere. The overflow throws
         `StackOverflowError`. `DepthTraversal.visit(IDexTreeVisitor, MethodNode)` catches it and
         calls `mth.addError("StackOverflowError in pass: IfRegionVisitor", e)`. Java
         `--single-class yl52` (`-j 1`, `-Xmx6g`, 19 s) writes
         `/*  JADX ERROR: StackOverflowError in pass: IfRegionVisitor` /
         `java.lang.StackOverflowError` plus three frame lines, and reports 5 errors.
       - **Prototype (removed).** A temporary throw of `STACK_OVERFLOW_ERROR` at recursion depth
         20,000 in `TernaryInsn::rebind_args`. jadx-rs `--single-class yl52` was then
         byte-identical to Java except the three JVM frame lines, which
         `tools/apk-diff/normalize.py` drops (DIVERGENCES row 1). Both runs report 5 errors.
       - **Airbnb after the prototype.** The full run no longer aborts. It is now OOM-killed
         (84,087 `.java` written), so Airbnb is also a memory app (see c, d).
       - **How much stack real code needs.** Measured as the RSS of the main thread's stack
         mapping in `/proc/self/smaps`. Touched pages stay resident, so this is the high-water
         mark. It is at most 2 MB on oreo-a11y, AuroraStore, vlc, and on Reddit up to the kill.
         No recursion that completes today comes near the 1 GiB reservation.
       - **What the abort cost in memory.** Running to the end of 1 GiB leaves that 1 GiB of stack
         resident, plus about 11M small `Vec`s (~1.3 GB in all), at a point where Airbnb was
         already at 7.3 GB.
       - **Existing rule.** DIVERGENCES ("`StackOverflowError` catches") says: large-stack
         threads, no SOE emulation. So a recursion that is finite but deeper than Java's 1 MB
         stack gives the large-stack (`-Xss512m`) Java result, and that stays. What is missing is
         the case where the recursion is unbounded in Java too. Java gets its error comment there,
         and jadx-rs aborts the whole run.
    c. *How the memory was measured.* This follows 25b.
       - **Instrumentation.**
         - A counting `#[global_allocator]` wrapper around mimalloc: live bytes, plus live count
           and bytes per power-of-two size class.
         - Live bytes after each load phase (`JadxDecompiler.load`).
         - A timeline every N top-level `ProcessClass.generateCode` calls. Each line has: RSS,
           live bytes, the stack high-water mark, units, loaded bodies, and the units with a
           pinned or retired body. For each body arena it has the live count, the slot bytes and
           the sparse-map bytes. It also has the owned heap of blocks (lists, bitsets), insns
           (`arguments`), SSA vars (use list, `usedInPhi`, `TypeInfo` bounds), regions and
           conditions; the attribute storages with their attribute objects (`Arc` 16 B +
           `SharedCell` 24 B + payload), grouped by `AType`; CodeVars; the `MethodBody` structs;
           and the root-arena slot bytes.
         - Counters for: SSA vars listed in a body's `sVars`; SSA vars in units with escaped
           CodeVars or with pins; dense vs sparse arenas.
       - **Java.** `jcmd <pid> GC.class_histogram` every 25-40 s
         (`target/tmp/javahist.sh <app> <interval> [timeout]`). Each histogram forces a full GC,
         so its total is the live heap. The live `BlockNode` count is the common progress axis.
       - **Load-phase heap by allocation site.** A profiling build (`--cfg tmp_sys` swaps mimalloc
         for `System` in the counting wrapper; `--target-dir target/prof`, line tables, frame
         pointers) exits at the first `generateCode` (`TMP_EXIT_AT_FIRST`). Then:
         `heaptrack --record-only` (AuroraStore: 107 s, 24.7M allocations, 14 MB file), then
         `heaptrack_print --flamegraph-cost-type leaked -F` (70 MB RSS), then `htsum.py`. Leaked
         bytes are then the live set at the end of load, grouped by the first non-generic frame.
    d. *Findings (problem 2).* Values are MiB (`MB` below), live and RSS, unless noted.
       - **Reddit, jadx-rs.** OOM-killed after the sample at n = 90,001 (generateCode calls).
         - At the last sample: RSS 8,145, live 7,591, 4.57M live blocks, 484,016 loaded bodies.
         - Load phases (live): inputs 100, `load_classes` 1,312, resources 1,440, clsp 1,522,
           pre-decompile 1,784. At the first class: 1,831.
         - Timeline (n / live / blocks): 25,001 / 2,496 / 0.56M; 45,001 / 3,982 / 1.76M;
           65,001 / 5,885 / 3.35M; 75,001 / 6,885 / 4.22M; 85,001 / 7,443 / 4.52M;
           90,001 / 7,591 / 4.57M. Growth slows at the end.
       - **Reddit, Java `-Xmx6g`.** It does not finish either.
         - Live heap / blocks / progress: 1,882 / 0.48M / 18,712 at 40 s; 3,943 / 2.21M /
           38,725 at 81 s; 5,269 / 3.39M / 50,047 at 124 s; 5,909 / 4.01M at 166 s;
           6,066 / 4.14M / 56,248 at 297 s.
         - From there the heap stays at the cap. At 346 s it prints "finished with errors" (819)
           at progress 56,488 of 69,646, with 75,393 `.java` written and 6,875,936 KB max RSS.
         - At `-j 1` the TaskExecutor stops at the first `Error` (`wrapTask` ->
           `terminateWithError`). Spotify's Java reference run stopping at 60,214 of 75,061 (25f)
           fits the same pattern. So **Java cannot decompile Reddit in 6 GB**, and the 8 GB
           target needs jadx-rs below Java's live bytes per block.
       - **Reddit, per block.** At Java's last point (4.14M blocks), jadx-rs live is about 6,797
           (interpolated) against Java's 6,066, so **+12%**.
         - Slope from about 2.2M to 4.2M blocks: jadx-rs 1.17 KB/block, Java 1.10.
         - Implied base: jadx-rs about 1.95 GB, Java about 1.52.
       - **Uber Eats** (killed after n = 50,001: RSS 7,279, live 6,994, 2.91M blocks). Its
         problem is the base.
         - Load phases: inputs 182, `load_classes` 2,928, resources 3,171, clsp 3,267,
           pre-decompile 4,012. At the first class: 4,082 (228,861 classes, 1.35M methods).
         - Java on the same APK (its histograms, live / blocks): 3,221 / 0.28M; 3,798 / 0.86M;
           4,280 / 1.36M; 4,836 / 1.94M.
         - Slopes are equal (jadx-rs 0.99 KB/block, Java 0.97). At 1.36M blocks jadx-rs is at
           5,472 against Java's 4,280: **~1.2 GB more, all of it base**.
       - **Where Reddit's 7,591 is** (n = 90,001):
         - Base 1,831. Root arena slots are 447 of it, including about 100 of `Vec` doubling
           slack: methods 641k items in a 1M-slot buffer, method infos 718k in 1M.
         - Body arena slots 3,148: blocks 1,011, args 663 + 111 sparse map, insns 648 + 65,
           SSA 265 + 45, regions 135 + 14, **`LoopInfo` 120**, conditions 35 + 15, the rest
           small.
         - CodeVars 223 of slots + 67 of heap.
         - `MethodBody` structs 207 (448 B each), body lists 56.
         - Owned heap of body objects 1,107. Of that: `TypeInfo` bounds 439 (per-reference
           `Arc` bounds), block lists and bitsets 259, insn attributes 248 (of which
           `METHOD_DETAILS` is 2.02M objects / 108), regions 58, block attributes 52, insn
           argument lists 41.
         - About 950 is not attributed: class/method-level data built during decompilation,
           boxed insn payloads, `ArgType` and string heap.
         - RSS minus live is 554 (7.3%).
       - **Objects kept that Java has collected.** jadx-rs at 4.57M blocks against Java scaled
         from 4.14M to 4.57M blocks:
         - SSA vars 2.90M vs 2.20M. Only 2.11M of the 2.90M are in a `sVars` list, which matches
           Java.
         - CodeVars 2.81M vs 1.78M.
         - Args 14.5M vs 12.6M; insns 7.7M vs ~7.2M.
         - `IfCondition` 1.16M vs 0.93M; `Compare` 1.22M vs 0.85M.
         - **`LoopInfo` 873k vs 30.6k** (Java has 27,680 at 4.14M).
         - Blocks and regions match.
       - **Where those objects are.**
         1. `Unit::sweep` returns early for every unit with a pinned or retired body. On Reddit,
            1,145 units are never swept: 1,941 pins at the kill, against 7 at n = 10,001. The
            pins are `FieldReplaceAttr`s from `AnonymousClassVisitor`, and they pile up in
            large outer classes with many anonymous classes. These units hold 1.06M SSA vars
            (36% of all) and 4.22M args (29%), and almost all of the 0.79M excess SSA vars.
         2. The rare arenas, `loops` among them, are roots and are never swept (25e). Java
            recomputes loops, and every recomputation leaves dead `LoopInfo`s in the arena.
         3. The 448 units with `code_vars_escaped` keep all their CodeVars as roots: 228k, which
            also keeps their SSA vars.
         Uber Eats has the same pattern at a smaller scale (177 pinned units, 207k `LoopInfo`
         at n = 50,001).
       - **Load phase, AuroraStore** (303 MB live at the end of load, top sites):
         - `MethodInfo`: arena 47 MB with slack, short-id strings 14, `InfoStorage` map 10.
           That is ~445 B per method info. Java `MethodInfo` is 46 B plus its strings.
         - The `MethodNode` arena: 25.5.
         - `ArgType` objects: 22.
         - `methods_used` sets (`UsageInfo`): 18.
         - Dex buffers: 12. `DexCodeReader` copies: 8.
         - `OverrideMethodVisitor` attributes: 9.5. `FieldInfo` interning: 12.5.
           `ClassNode` / `FieldNode` builds: 8.
       - **Uber Eats load against Java.** jadx-rs root arena slots are 864 MB: methods 336
           (2M slots for 1.35M items), method infos 192 (2M for 1.42M), classes 114, fields 88,
           field infos 48, clsp classes 46. Java's node objects of the same kinds total about
           335 MB, and they do not include what Java keeps in separate objects (lists, maps,
           attribute storage). The doubling slack alone is about 200 MB. Java's base has 556 MB
           in `HashMap`s (9.85M nodes) and 846 MB of `byte[]` (dex data and string bytes).
    e. *Plan* (one agent per item, 21e protocol: module tests, `diff -r` against all seven goldens
       at `-j 1` and default `-j`, min-of-3 wall / user / RSS on AuroraStore and antennapod,
       Candy Crush / Spotify / the failing apps under `MemoryMax=8G`, revert on any output
       change; savings are at Reddit's kill point unless noted):
       - **B1. Java `StackOverflowError` for unbounded recursion (Airbnb).**
         - Add a stack-budget guard in `jadx-java` (`java::stack`). At thread start (the
           `main` thread in `jadx-cli/src/main.rs` and the `Thread` shim in `java/util.rs`),
           record the stack base in a thread-local. `stack::check()` compares the address of a
           local with `base - BUDGET` and throws `STACK_OVERFLOW_ERROR` (an unwinding Java
           throw) when past it.
         - Call it at the entry of `InsnNode::rebind_args`, the dispatcher that the
           `TernaryInsn` recursion goes through. Any other unbounded recursion found later gets
           the same one-line check at its entry.
         - `java_try` in `DepthTraversal` then records Java's exact
           `StackOverflowError in pass: IfRegionVisitor`, as in the prototype.
         - Budget: 64 MiB. That is 30 times the deepest stack any completed run uses (2 MB), and
           it bounds what the overflow leaves resident (64 MiB of stack plus about 0.7M small
           `Vec`s, against 1.3 GB at the 1 GiB abort). Keep the 1 GiB reservation, so nothing
           else changes.
         - Output can only change for runs that abort today. Add the Airbnb method to the
           DIVERGENCES "`StackOverflowError` catches" row (unbounded recursion: Java's error
           comment, frames aside).
         - Files: `jadx-java/src/java/` (new `stack.rs`, `util.rs` thread start),
           `jadx-cli/src/main.rs`, `jadx-core/src/core/dex/nodes/insn_node.rs`, `DIVERGENCES.md`.
         - Verify on Airbnb with `--single-class yl52` against Java. A full Airbnb run then needs
           B2-B5 to fit.
         - *Outcome (implemented).* `java::stack` (`enter_thread`, `check`, `JAVA_STACK_BUDGET`
           = 64 MiB): `enter_thread` records base minus budget in a thread-local at the start of
           jadx-cli `real_main` and of every `Thread` shim thread; `check` (address of a local
           against that limit, no-op on untracked threads) throws `StackOverflowError` from
           `InsnNode::rebind_args`. `--single-class yl52` (19.2 s, 2.50 GB, exit 3, 5 errors)
           writes the same file as the prototype: Java's output apart from the three JVM frame
           lines. Goldens: all 7 at `-j 1` and the 6 DEV APKs at default `-j` `diff -r`-identical;
           `cargo test -p jadx-core` passes. Full Airbnb at `-j 1` no longer aborts (exit 134 at
           184 s): it runs on to the 8 GB cap and is OOM-killed after 251 s (86.5k files), so
           it needs B2-B5. Min of 3 vs baseline, wall / max RSS: AuroraStore 12.93 s / 1,222,660 KB
           (baseline 12.97 s / 1,224,872 KB), antennapod 8.90 s / 969,396 KB (8.86 s /
           971,004 KB): noise.
       - **B2. Base after load (Uber Eats ~1.2 GB over Java, Reddit ~0.4).**
         - (1) Root arenas end the load at exact capacity, and grow by a bounded step afterwards
           instead of doubling. Uber ~200 MB, Reddit ~100. `method_infos` / `class_infos` still
           grow during decompilation, so a plain `shrink_exact` would double again on the next
           push.
         - (2) Per-entity heap of the load, largest first, measured with the heaptrack method
           of c and the Java after-load histogram, before changing anything: `MethodInfo`
           (~445 B against Java's ~100 B with strings), `ArgType` objects, `methods_used`
           sets, `OverrideMethodVisitor` attributes, per-method code readers.
         - Layout only: intern to IDs, exact sizes, box rare fields.
         - Target ≥ 0.5 GB on Uber Eats. Files: `ir/arena.rs`, `ir/context.rs` (`RootArenas`),
           `api/jadx_decompiler.rs`, `core/dex/info/method_info.rs`, `info_storage.rs`,
           `core/dex/instructions/args/arg_type.rs`, `core/dex/nodes/method_node.rs`.
         - *Outcome (implemented: (2); (1) tried and reverted).* Measured with the c timeline
           (`TMP_EXIT_AT_FIRST`, Uber Eats, RSS / live at the first `generateCode`; baseline
           4,165 / 4,082 MB, `uber-ms.log`).
           - **(1) reverted: the doubling slack is not resident.** Bounded growth (+1/8 from
             1 MiB buffers) plus `shrink_exact` of the root arenas at the end of load cut live
             bytes by ~250 MB (root slots 864 -> 624 MB) and RSS by 7 MB at every timeline point
             up to the kill (4,158 / 4,214 / 4,852 / ... / 7,272 against 4,165 / 4,224 / 4,858 /
             ... / 7,279). A doubled buffer is a fresh mapping whose tail past `len` is never
             written, so its pages were never resident. The "live" of c counted them; RSS did not.
           - **`MethodInfo.rawFullId` kept as two parts** (`method_info.rs`): `raw_cls_name`
             (the `makeRawFullName()` value at construction, shared per declaring class through the
             dense column `RootArenas.class_raw_name`, replaced when a renamed class gives a
             different value) plus the existing `short_id`. `get_raw_full_id` joins them;
             `raw_full_id_equals(root, id, &str)` compares without building the string, used by
             the four literal comparisons (`usage_info`, `switch_over_string_visitor` x2,
             `enum_visitor`). Removes one ~170 B UTF-16 string per method info. Uber: RSS
             4,165 -> 3,783 MB, load 43.5 -> 41.7 s.
           - **Interned `MethodInfo` name / short id and `FieldInfo` name** (`InfoStorage.strings`,
             a content-keyed set, never iterated; only on the miss path that allocates a new
             info, so the object and its storage key share one copy). Uber: 3,783 -> 3,678
             (method strings), 3,597 -> 3,556 (field names).
           - **`ArgTypeData` 64 -> 32 B** (`arg_type.rs`, size assertion): the rare
             `GenericType` / `WildcardType` / `GenericObject` / `OuterGenericObject` payloads are
             boxed, so object, array, primitive and unknown types (the parsed signature types)
             take a 48 B allocation instead of 80. Uber: 3,678 -> 3,597.
           - **Total on Uber Eats at the first class: RSS 4,165 -> 3,556 MB (-609), load
             (`TMP_EXIT_AT_FIRST`) 43.5 -> 38.5 s, max RSS of the load 5.58 -> 4.95 GB.**
           - Not done: interning `ArgType`s. `ArgType.same` (Java `==`) is used on non-constant
             types (`NewArrayNode` / `FilledNewArrayNode` `isSame`, alias resolution), so sharing
             equal objects could change results. `DexCodeReader` copies are the size of Java's.
           - Checks: `cargo test -p jadx-core` passes; all 7 goldens `diff -r`-identical at `-j 1`,
             the 6 DEV APKs also at default `-j`. Min of 3 alternating with
             `target/tmp/jadx-rs-baseline`, wall / max RSS: AuroraStore 13.67 s / 1,215,828 KB ->
             13.56 / 1,182,416 (-2.7%); antennapod 9.27 / 953,040 -> 9.24 / 908,536 (-4.7%).
             Single `-j 1` runs: Candy Crush 41.83 s / 3,097,052 KB (golden run 42.68 /
             3,195,696), vlc 35.34 / 2,556,112 (2,664,380), newpipe 15.31 / 1,092,796
             (1,122,928), oreo-a11y 3.25 / 361,304 (377,276).
           - **Reddit (`-j 1`, 8G cap) now finishes**: exit 3 ("finished with errors, count:
             1036"), 157.5 s, max RSS 8,221,568 KB (7.84 GiB, 2% under the cap), 91,351 `.java`.
             Before: OOM-killed at ~140 s. Uber Eats is still OOM-killed (115 s, 65,186 `.java`
             written); B3-B5 are still needed for it and for headroom on Reddit.
       - **B3. Sweep pinned units and the loop arena (Reddit ~0.6 GB).**
         - Remove the pinned/retired skip in `Unit::sweep`. Retired bodies are separate boxes,
           are never in `marks`, and stay whole. A pinned current body is swept with its pin
           holders as roots: the `FieldReplaceAttr` `BodyRef`s, already traced through the
           unit's field nodes.
         - Make `RareArenas.loops` sweepable. The roots are `loops_list`, `LOOP` attributes,
           `LoopRegion.info` and `LoopLabelAttr`, with `LoopInfo::trace`.
         - For `code_vars_escaped` units, trace CodeVars from the `InsnTree`s that hold them
           instead of making all of them roots.
         - First an audit build (`JADX_SWEEP_AUDIT=1`) on all 7 APKs and the play apps.
         - Expected: about 0.7M SSA vars, 1.9M args, 0.5M insns, 1.0M CodeVars and 0.84M
           `LoopInfo` freed, about 0.6 GB. Smaller on Uber Eats.
         - Files: `ir/context.rs`, `ir/sweep.rs`, `ir/arena.rs`, `core/dex/attributes/nodes/loop_info.rs`
           (+ trace impls), `tools/sweep_trace_audit.py`.
         - *Outcome (implemented).*
           - **Pinned and retired bodies** (`Unit::sweep`): the early return is gone. A pinned
             current body is swept like any other. Its pin holders are the `FieldReplaceAttr`s
             that `AnonymousClassVisitor` puts on the fields of the body's own class, which is
             always among the traced classes. Retired bodies are never swept.
             `MethodBody::trace_all` traces every live object in them with `cur = NO_BODY`, so
             bare IDs are ignored and their CodeVars and `BodyRef`s are marked. This matters
             because a retired body's `SSAVar`s hold CodeVars of the unit.
           - **Loops.** `Kind::Loop` is a seventh swept kind, and `LoopId::trace` marks it.
             `trace_roots` no longer makes every `LoopInfo` a root. Every holder already called
             `trace` on its `LoopId`: `loops_list`, `AttrList<LoopId>` (`LOOP` on blocks and
             insns), `LoopRegion.info`, `LoopLabelAttr` and `LoopInfo.parent_loop`.
           - **Escaped CodeVars.** The `code_vars_escaped: bool` flag is replaced by
             `Unit.escaped_code_vars`, a sorted list. `InsnTree::copy_from` adds each CodeVar
             recorded in a `ForeignSsaVar`, the only place one is built. Only those CodeVars are
             roots. Their holders (trees, and `s_var_views` of bodies in any unit) cannot all be
             reached from the unit, which is why they stay roots. A non-empty list still blocks
             `reset_code_vars_if_no_body`.
           - **Sweep deferral** (`process_class.rs`, `Unit.defer_sweep` / `sweep_pending`).
             Without it, antennapod was +3.05% wall (min of 3: 9.12 s against 8.85 s baseline).
             perf put sweep-related work at 4.2% against 1.7% before.
             - Cause: `generateCode` of `MediaControllerImplBase` swept its own unit 130 times.
               Its dependencies include about 130 top-level `$$ExternalSyntheticLambda`
               classes linked into the unit. Each `process(dep)` ends in `retained_unit`, which
               re-marks the whole large unit. Before B3 that unit had pins and was skipped.
             - Fix: `generate_code_with` sets `defer_sweep` on the current unit around its
               dependency and codegen-dependency loops, restoring it on escaping throws.
               While the flag is set, `retained_unit` only records `sweep_pending`. After the
               loops, one `retained_unit(cx, 0)` (busy 0: no `process` of the unit on the stack)
               sweeps, before the class's codegen.
             - The total freed is unchanged: audit dead-object totals are the same with and
               without deferral (antennapod 4,301,332), with fewer sweeps (7,929 -> 5,824).
           - **Tried and rejected: an allocation trigger.** It skipped the sweep while the unit
             had handed out fewer than 1/16 of its last live count in new IDs. User time on
             antennapod matched pre-B3, but Reddit was OOM-killed again (137 s): a skipped final
             sweep of a unit leaves its garbage for good, and Reddit has only about 8% headroom.
           - **Audit** (`JADX_SWEEP_AUDIT=1`): 0 "swept object" panics, 0 abandoned sweeps, and
             output identical on all 7 APKs. Examples: AuroraStore 11,411 sweeps / 6.90M dead
             (5.88M before B3), Candy Crush 33,452 / 19.0M (15.5M), vlc 16,434 / 16.1M (11.4M).
             Reddit in audit mode has 67,701 sweeps and 0 panics up to its expected OOM kill
             (audit frees nothing). `cargo test -p jadx-core` passes with and without the audit.
             `tools/sweep_trace_audit.py` finds 121 holders, 0 untraced.
           - **Checks:** all 7 goldens `diff -r`-identical at `-j 1`; the 6 DEV APKs also at
             default `-j`.
           - **Single `-j 1` runs, max RSS** (B2 build -> B3): Candy Crush 3,097,052 ->
             2,824,568 KB, vlc 2,556,112 -> 2,288,968, newpipe 1,092,796 -> 977,460,
             oreo-a11y 361,304 -> 328,932.
           - **Min of 3, wall / user / max RSS** (alternating baseline, B2 build and B3):
             - AuroraStore: baseline 13.00 s / 12.49 s / 1,224,616 KB; B2 12.97 / 12.43 /
               1,195,184; B3 13.02 / 12.51 / 1,104,536 (-7.6% RSS against B2).
             - antennapod: baseline 8.85 / 8.51 / 966,304; B2 8.89 / 8.52 / 924,268; B3 8.88 /
               8.54 / 843,216 (-8.8%).
           - **Reddit** (`-j 1`, 8G cap) finishes: exit 3, 1,036 errors, 91,351 `.java` (same as
             B2), 158.5 s, **max RSS 7,364,000 KB** against 8,221,568 after B2 (-858 MB, -10.4%).
           - **Uber Eats** is still OOM-killed (120 s), with 67,813 `.java` written against
             65,186 after B2. It needs B4/B5 and more base work.
       - **B4. One `METHOD_DETAILS` attribute object per method (Reddit ~0.1 GB).** Java's
         attribute value is the `MethodNode` / `ClspMethod` itself, one object per method. The
         port allocates a new `AttrRef<MethodDetailsAttr>` for every invoke (2.02M on Reddit,
         53 B each). Keep one handle per `MethodId` / `ClspMethodId` in a dense column, created
         at first use. That column is Java's object identity, not a memo of a computation.
         `SimpleMethodDetails` and `MutableMethodDetails` stay as Java creates them. Files:
         `core/dex/nodes/i_method_details.rs`, `core/dex/nodes/utils/method_utils.rs`,
         `ir/context.rs`.
         - **Done.** `RootArenas.method_details_attr` / `clsp_method_details_attr`
           (`IdVec<_, Option<AttrRef<MethodDetailsAttr>>>`, 8 B a slot, grown on first use).
           `MethodDetails::into_attr(root)` hands out the column's handle for `Mth` / `Clsp`
           and wraps `Simple` / `Mutable` per call. Call sites: `AttachMethodDetails`,
           `CustomLambdaCall`, and `InlineMethods`, which now re-adds the handle it read
           (Java re-adds the same object) instead of re-wrapping. `method_utils.rs` needed no
           change: it only reads.
         - **Checks:** `cargo test -p jadx-core` passes; all 7 goldens `diff -r`-identical at
           `-j 1`, the 6 DEV APKs also at default `-j`.
         - **Single `-j 1` runs, max RSS** (B3 -> B4): Candy Crush 2,824,568 -> 2,789,900 KB,
           vlc 2,288,968 -> 2,266,236, newpipe 977,460 -> 966,816, oreo-a11y 328,932 ->
           328,640.
         - **Min of 3, wall / user / max RSS** (alternating baseline and B4): AuroraStore
           baseline 12.94 s / 12.34 s / 1,225,336 KB, B4 12.96 / 12.42 / 1,100,972 (B3 was
           1,104,536); antennapod baseline 8.87 / 8.48 / 973,704, B4 8.88 / 8.50 / 837,408
           (B3 843,216). Wall within noise.
         - **Reddit** (`-j 1`, 8G cap) finishes: exit 3, 1,036 errors, 91,351 `.java` (same as
           B3), 159.6 s, **max RSS 7,284,008 KB** against 7,364,000 after B3 (-80 MB).
       - **B5. Smaller `MethodBody` (Reddit ~0.1 GB, 484k bodies at 448 B).** `Store` 32 -> 16 B
         (pointer plus `u32` length / capacity; the sparse box behind a tagged pointer), and the
         rarely non-empty body lists boxed. Target ≤ 256 B, with a size assertion. Files:
         `ir/arena.rs`, `ir/context.rs`.
         - **Done: `MethodBody` 448 -> 256 B** (`const` assertion `<= 256`).
           - **`Store<T>` 32 -> 16 B** (`arena.rs`): `NonNull<u8>` plus `u32` len / cap. Dense:
             the raw parts of a `Vec<T>`; sparse: a `Box<Sparse<T>>` with the pointer's low bit
             set and len = cap = 0 (a `const` assertion requires `align_of::<T>() >= 2` and a
             non-zero size). The read fast path is still the single `i < len` check; `push` writes
             in place while `len < cap` and goes through `take_dense` / `put_dense` (`Vec`
             growth) otherwise. Manual `Drop` / `Clone` / `Debug`, `unsafe impl Send / Sync`
             for `T: Send / Sync`. The unsafe code is confined to `Store`.
           - **`OptId<I>`** (`context.rs`): `this_arg`, `enter_block`, `exit_block` and `region`
             are 4 B each (`u32::MAX` = null) instead of 8; read with `.get()`.
           - **`exceptionHandlers` / `loops` moved into `RareArenas`** (each non-empty list holds
             IDs of a rare arena, so the box already exists). Accessors `exception_handlers()` /
             `loops_list()` (empty without rare arenas), `_mut` (creates them), `set_*` and
             `take_loops_list`. A `set_*` of an empty list on a body without rare arenas stores
             nothing, so the field stays `emptyList()` even where Java assigned `new
             ArrayList<>()` (`resetLoops`). The kind of an empty list is never observed: every
             writer (`registerLoop`, `addExceptionHandler`) replaces an empty list before adding,
             and `clearExceptionHandlers` on an empty list returns `false` (as `removeIf` does on
             both kinds) without creating the rare arenas. `RareArenas` grows by 64 B.
           - `args_list` was not boxed: it is set for every loaded method, so a box would cost
             more than it saves.
         - **Checks:** `cargo test -p jadx-core` passes; all 7 goldens `diff -r`-identical at
           `-j 1`, the 6 DEV APKs also at default `-j`.
         - **Single `-j 1` runs, max RSS** (B4 -> B5): Candy Crush 2,789,900 -> 2,723,972 KB,
           vlc 2,266,236 -> 2,213,612, newpipe 966,816 -> 948,160, oreo-a11y 328,640 -> 296,824.
         - **Min of 3, wall / user / max RSS** (alternating baseline, B4 and B5; the machine was
           ~1 s slower than in the B4 runs):
           - AuroraStore: baseline 14.28 s / 12.67 s / 1,200,824 KB; B4 14.15 / 12.70 /
             1,069,136; B5 13.97 / 12.62 / 1,049,608 (-1.8% RSS against B4).
           - antennapod: baseline 9.78 / 8.68 / 937,220; B4 9.67 / 8.68 / 811,648; B5 9.38 /
             8.64 / 796,144 (-1.9%). No wall or user regression.
         - **Reddit** (`-j 1`, 8G cap) finishes: exit 3, 1,036 errors, 91,351 `.java` (same as
           B4), 159.9 s, **max RSS 7,143,504 KB** against 7,284,008 after B4 (-140 MB).
         - **Uber Eats** is still OOM-killed (124.6 s, 70,470 `.java` written against 67,813
           after B3).
       - **State after B1-B5** (release build, `-j 1`, 8G cap): WhatsApp finishes (exit 3, 864
         errors, 105,010 `.java`, 860.7 s wall, max RSS 7,607,004 KB; most of the wall time is
         one method in `ProcessVariables.isAllUseAfter`, the same quadratic loop as Java's).
         Airbnb (exit 143 at 319 s, 99,684 `.java`), DoorDash (159 s, 75,369) and Uber Eats are
         OOM-killed. Timeline (c, instrumentation re-applied to this tree and removed again;
         `n` = top-level `generateCode` calls, units = top-level classes):
         - Uber Eats: 136,820 units; RSS 3,556 MB at n = 1, 4,871 at 30,001, 6,388 at 50,001,
           8,133 at 70,001 (668k loaded bodies, 4.70M blocks), killed soon after.
         - DoorDash: 139,865 units; RSS 3,562 at n = 1, 5,991 at 50,001, 7,841 at 70,001
           (509k bodies).
         - Both die about halfway through, still growing ~0.8-1.0 GB per 10k classes, with the
           loaded-body count rising in step (the dependency retention of 25c, which is Java's).
           At 70k the body-related live bytes are 0.90 KB per block on Uber Eats, below the
           0.97-1.10 KB per block of Java's own slope (d); the base after load is ~0.5 GB above
           Java's. Finishing them under 8 GB would take roughly half the current bytes per
           retained body, which no layout item below reaches.
         - Body breakdown at Uber Eats n = 70,001 (MB, arena slots + owned heap): blocks 1,040 +
           204 (232 B each), insns 472 + 30 + attributes, args 449 + 111 sparse map, SSA vars 173
           + 311 (type bounds, counted per reference), regions 101 + 51, CodeVars 113 + 35,
           `MethodBody` structs 163. Root arena slots 864.
       - **B6. `JList` 32 -> 24 B** (`jadx-java/src/java/list.rs`). The elements are stored as
         the raw parts of their `Vec<T>` (pointer, `u32` length, `u32` capacity) next to the
         modCount and kind, with a `const` size assertion. Reads go through the slice; every
         mutation goes through `with_vec`, which rebuilds the `Vec`, runs the `Vec` operation,
         and stores the parts back from a drop guard (also when the operation unwinds with a Java
         throw), so growth, order and panic behavior are unchanged. `into_items` / owned
         `into_iter` hand the `Vec` out without a copy. The unused `as_vec` is gone. 8 B less
         in every list: `BlockNode` 232 -> 200 B (four lists), `InsnNode` 88 -> 80, `SSAVar`
         96 -> 88, `FieldNode` 88 -> 80, `MethodNode` 168 -> 160.
         - Uber Eats timeline (instrumented build): n = 70,001 RSS 8,133 -> 7,850 MB, live
           7,757 -> 7,466; at n = 1 3,556 -> 3,502.
         - Airbnb (release, 8G cap) now finishes: exit 3, 1,056 errors, 107,302 `.java`,
           342.3 s, max RSS 8,366,320 KB (22 MB under the cap).
       - **B7. `BitSet` 24 -> 16 B** (`jadx-java/src/java/util.rs`). The words are the raw parts
         of their exact-length `Box<[u64]>` (pointer, `u32` length) and one `u32` holds
         `wordsInUse` (30 bits) plus the `sizeIsSticky` and EmptyBitSet-kind flags. Accessors
         `words()` / `words_mut()` / `set_words` replace the field; the JDK algorithm is
         unchanged. `BlockNode` 200 -> 184 B (`doms`, `domFrontier` inline).
         - Airbnb: max RSS 8,366,320 -> 8,272,972 KB (343.2 s, same output counts).
       - Checks for B6 + B7: `cargo test --workspace` passes; all 7 goldens `diff -r`-identical at
         `-j 1` and at default `-j`. Single `-j 1` runs, max RSS (B5 -> B6 -> B7): Candy Crush
         2,723,972 -> 2,641,504 -> 2,599,608 KB, vlc 2,213,612 -> 2,138,432 -> 2,105,976,
         newpipe 948,160 -> 921,520 -> 908,900, antennapod -> 803,916 -> 790,032, AuroraStore
         -> 1,031,208 -> 1,020,428.
         Min of 3 alternating with `target/tmp/jadx-rs-baseline` (wall / user / max RSS):
         oreo-a11y 3.15 / 3.03 / 389,800 -> 3.22 / 3.11 / 324,312; AuroraStore 12.93 / 12.43 /
         1,229,612 -> 13.02 / 12.49 / 1,018,468; antennapod 8.87 / 8.51 / 975,132 -> 8.89 / 8.53 /
         791,104; newpipe 14.46 / 13.95 / 1,134,448 -> 14.54 / 14.06 / 909,632; vlc 34.63 / 32.26 /
         2,680,372 -> 34.03 / 32.48 / 2,111,856; mini 0.07 / 0.05 / 98,808 -> 0.08 / 0.06 /
         92,796. User time within 1% except oreo-a11y (+2.6%, a 3 s run). Bridge: 1011 pass,
         7 fail, 0 regressions. The instrumentation used for the timeline is kept as
         `target/tmp/crates-instr` (a copy of the instrumented tree), not in the sources.
       - **Final state after B1-B7** (release build, `-j 1`, `MemoryMax=8G MemorySwapMax=0`,
         `timeout 45m`, one at a time; wall / user / max RSS):
         | app | exit | wall / user | max RSS | errors | `.java` |
         |---|---|---|---|---|---|
         | Spotify | 3 | 129.9 / 120.5 s | 6,561,424 KB (25: 7.73 GB) | 909 | 101,680 |
         | Candy Crush | 3 | 42.7 / 38.0 | 2,602,676 (25: 3.22 GB) | 681 | 27,461 |
         | Reddit | 3 | 157.8 / 146.5 | 6,777,384 (25: OOM) | 1,036 | 91,351 |
         | WhatsApp | 3 | 842.8 / 827.1 | 7,211,620 (25: OOM) | 864 | 105,010 |
         | Airbnb | 3 | 343.2 / 329.3 | 8,272,972 (25: stack overflow) | 1,056 | 107,302 |
         | Duolingo | 3 | 119.7 / 110.4 | 5,418,980 (25: 6.78 GB) | 723 | 78,870 |
         | Uber Eats | 143 (OOM) | ~135 s | 8 GB cap | - | 81,125 written |
         | DoorDash | 143 (OOM) | ~170 s | 8 GB cap | - | 85,707 written |
         Six of eight finish. Spotify is now below Java `-Xmx6g`'s 6.87 GB, and Java stalls at
         60,214 of 75,061 classes there. Airbnb finishes with only ~1.4% headroom. Uber Eats and
         DoorDash still die about two thirds of the way through: per the timeline above they need
         roughly 11-12 GB at today's bytes per retained body. That is the next round's problem,
         starting from the n = 70,001 body breakdown.
       - **Not planned.** Lowering the thread stack to Java's 1 MB depth. That would change the
         large-stack outputs DIVERGENCES records (e.g. AuroraStore `GridLayoutManager`).
         Allocator purge tuning for the 7% RSS slack is still rejected (25d).
27. **Retained dependency classes (design study, revised once after review; implemented, i).** The question: Java
    (and jadx-rs, faithfully) keeps the full IR of every dependency class that reached
    `PROCESS_COMPLETE`. Can jadx-rs keep only what later readers actually read, with byte-identical
    output, no caches, and get Uber Eats and DoorDash to finish at `-j 1` under 8 GB? **Answer: yes
    for one part of the retention, under the corrected keep rules in d.** That part (K2 below) is
    the dependency classes that were re-processed *after* their own codegen. It is about 40-47% of the
    mid-run growth, not most of it. A prototype that drops them finishes both apps (Uber Eats
    6,569,704 KB = 6.27 GiB, DoorDash 6,171,712 KB = 5.89 GiB max RSS, same boot, THP makes no
    difference). Output was identical wherever it could be diffed, and no run read a dropped body.
    The prototype's keep rules have two holes (b4, b5) that these APKs never hit; the design in d
    closes them. This is a design study (worktree `wf/study` at c047ea2). The instrumentation and
    the prototype are removed from the tree and saved in
    `/home/cbass/Code/jadx-rs-wt/artifacts/study/`: `study-instrumentation-and-k2-drop-prototype.patch` (everything; `git apply` on c047ea2),
    `k2-drop-prototype-process_class-only.patch`, `tmp_study.rs`, and the first-round run logs.
    The review round's same-binary runs are in `artifacts/study/r2/` (`run.sh` = the run protocol:
    8G scope, `/usr/bin/time -v`, cgroup `memory.peak`, THP mode; `nothp.py` = THP off for the
    process via `prctl(PR_SET_THP_DISABLE)`; logs and diff summaries).
    a. *Three kinds of retained class.* `ProcessClass.process(cls, false)` leaves a class at
       `PROCESS_COMPLETE` and loaded (ProcessClass.java:80-96). A top class is retained in one of
       three ways:
       - **K1, not generated yet.** The class was processed as a transitive dependency
         before its own batch (DecompilerScheduler.java:50-88 only pulls a class's *direct*
         dependencies into its batch). Its own `generateCode` later finds `PROCESS_COMPLETE`, so
         the passes are skipped and codegen reads the whole retained IR, then unloads it. This
         must stay whole until that codegen. Re-processing it instead is the ~36% extra work that
         changes output (22a).
       - **K2, re-processed after its own codegen.** The class was `GENERATED_AND_UNLOADED`,
         then `process(dep, false)` reloaded and re-processed it (ProcessClass.java:64-66) for a
         later class. Nothing unloads it again. In a CLI run, its own codegen never runs again:
         each class is generated once from the save loop (`JadxDecompiler.save` batches, NoOp
         code cache).
       - **K3, `DONT_GENERATE` and never generated.** Anonymous classes, lambda classes and
         similar, processed as a codegen dependency. Their outer class's codegen reads them.
    b. *Reader map.* These are the places where processing or codegen of class X reads state of
       another class Y that is already complete. Java file:line, then the Rust counterpart.
       **How complete it is.** The list comes from a Java grep for body accessors
       (`getBasicBlocks`, `getRegion`, `getArgRegs`, `getPreExitBlocks`, ...) called on a method
       other than `mth`, plus the dynamic audit (c, e). A Rust grep cannot prove it complete:
       besides `Ctx::with_unit` (18e), a foreign body is also read through a *linked* unit
       (`RootNode::link_units`, root_node.rs:336) or a unit that is already current or parked
       (`with_anon_unit` insn_gen.rs skips `with_unit` when `anon_unit == None`;
       `enum_visitor.rs` `with_body_unit` / `with_class_init_body` read directly when
       `cx.unit.has_body`). Those reads are plain `cx.unit.body()` calls, the same as a read of
       the class's own body. So completeness rests on the audit, and the audit classifies a read
       by the top of the innermost `ProcessClass.process` frame (processing or codegen), not by
       unit. The first version of this section claimed the call-site list was complete for Rust;
       that was wrong, and b4 below is a hole that the static list missed.
       - **State only, no IR:** `process(dep, false)` `PROCESS_COMPLETE` check
         (ProcessClass.java:48, `process_class.rs` `process`); `checkProcessed` / `ensureProcessed`
         (ClassNode.java:298-308); `isProcessComplete` of `useIn` tops (ClassGen.java:374,
         `class_gen.rs:598`).
       - **Root-node attributes (a small summary that Java keeps on the `MethodNode` /
         `ClassNode` / `FieldNode` anyway).** None of these reads touches a body:
         - `METHOD_INLINE` (MethodInlineAttr, an insn-tree copy) in InlineMethods, InsnGen and
           FixAccessModifiers.java:76.
         - `METHOD_THROWS` once visited.
         - `SKIP_MTH_ARGS` (ModVisitor.java:518, MethodUtils.java:64, InsnGen.java:1127,
           ClassGen.java:542).
         - `ENUM_CLASS` fields (FixSwitchOverEnum.java:118, `fix_switch_over_enum.rs:244`).
         - `ENUM_MAP` (FixSwitchOverEnum.java:199, `:373`).
         - `ANONYMOUS_CLASS` (TypeInferenceVisitor.java:260, EnumVisitor.java:460).
         - `FIELD_REPLACE` / `FIELD_INIT_INSN` (InsnGen.java:190/220, `insn_gen.rs:389/435`;
           pinned `BodyRef` or `InsnTree`).
         - Callee `MethodNode` types (MethodInvokeVisitor, TypeInference).
         - CodeVar names through `ForeignSsaVar` (`register_arg.rs:347`, the unit's
           `escaped_code_vars`, not a body).
       - **Reads of another class's method body**, each with its entry condition:
         1. `InlineMethods` -> `MarkMethodsForInline.process(callMth)` (InlineMethods.java:60-70,
            MarkMethodsForInline.java:45-63; `inline_methods.rs:468`,
            `mark_methods_for_inline.rs:96`). Reads the body only if the method has
            `METHOD_CANDIDATE_FOR_INLINE` (set once by the prepare pass
            ProcessMethodsForInline.java:35) and no `METHOD_INLINE` yet. The pass visits every
            method of a completed class and always leaves the attribute (`inlineNotNeeded`
            included), except methods skipped by `DepthTraversal` (`JADX_ERROR`).
         2. `MethodThrowsVisitor.visit(cMth)` from a caller (MethodThrowsVisitor.java:60-68,
            112-136; `method_throws_visitor.rs:306-340`). Reads the body only while `METHOD_THROWS`
            is missing or not visited, which again means `JADX_ERROR` methods.
         3. `ProcessVariables.isArgUnused` (ProcessVariables.java:134-153;
            `process_variables.rs:217-235`). Reads `resolveMth.getArgRegs()` (REMOVE flag and
            type) of a constructor with `SKIP_MTH_ARGS`. `SKIP_MTH_ARGS` is only added by the
            constructor's own class's passes (ClassModifier.java:221/229,
            AnonymousClassVisitor.java:67, EnumVisitor.java:655).
         4. Codegen of an inlined anonymous or lambda class from the class it is inlined into,
            **including everything nested in it** (InsnGen.java:806-847
            `inlineAnonymousConstructor` runs `new ClassGen(cls, ...).addClassBody(code, true)`;
            `insn_gen.rs:1165`, `with_anon_unit`). Reads every body of the inlined class A. That
            ClassGen also generates A's inner classes (ClassGen.java:297 `addInnerClass`), and a
            `new B()` inside A's methods inlines B in turn (`makeConstructor`,
            InsnGen.java:728-731), reading `ctor.getRegion()` (:819) and `getArgRegs()` (:829) of
            B. So when A is inlined into a class X of another top, the codegen of X reads the
            bodies of A, of anonymous classes whose outer is A, and of named or local inner
            classes of A, transitively. ProcessAnonymous.java:89-109 (`addCodegenDep`) and
            `mergeAnonymousDeps` / `updateDeps` (:127-190, chains of more than 2 levels) are Java's
            own record of these chains. **The prototype checked only the class itself**
            (`class_read_elsewhere` compares `top(ANONYMOUS_CLASS.outer)` /
            `top(INLINED.inlineCls)` with the K2 top, per class), so it would drop B (whose
            outer A has the same top) while X's codegen still reads B. These APKs never hit it
            (0 dropped-body lookups, e), but the one cross-top anonymous class seen
            (`AppRatingEntryPoint$1`, Uber Eats) shows the pattern exists, and an anonymous class
            inside an anonymous class is common in Android code. Fixed rule in d (4).
         5. `EnumVisitor.extractEnumFieldsFromInvoke` (EnumVisitor.java:303-322) reads
            `valuesMth.getPreExitBlocks()` of whatever method the enum's `<clinit>` calls to fill
            `$VALUES` (possibly in another class), and `searchEnumSuperCtrInsn` reads an external
            anonymous constant class (EnumVisitor.java:455-495; `enum_visitor.rs:615/898`,
            `with_body_unit`). The invoke result is stored straight into the `$VALUES` array
            field (`getValuesInitInsn`, :327; a check-cast in between makes `getWrappedInsn` give
            up), so the values method returns an array type.
         - Same class only (not a cross-class read): FixSwitchOverEnum `initClsEnumMap`
           (`visit(cls)`), ExtractFieldInit, EnumVisitor's own `<clinit>`, lambda inlining
           (CustomLambdaCall.java:97-101: "inline only synthetic methods from same class"),
           MethodGen fallback.
       - **Monotone conditions.** Conditions 1-3 only change in one direction after the class
         completes: no Java code removes `METHOD_INLINE` or `METHOD_THROWS` (grep), and
         `METHOD_CANDIDATE_FOR_INLINE` / `SKIP_MTH_ARGS` are set before or during the class's own
         passes. Attributes are dropped only by `unload`, which a K2 class never gets again.
         **`useIn` is not monotone.** The prototype's condition (5) ("a `useIn` method is a
         `<clinit>` of another top") is decided at completion, but `useIn` lists are rewritten
         afterwards: `InlineMethods.updateUsageInfo` (InlineMethods.java:160-194) replaces an
         inlined accessor with its caller in the callee's `useIn`
         (`callMthNode.setUseIn(ListUtils.safeReplace(..., inlinedMth, mth))`). InlineMethods runs
         before EnumVisitor (Jadx.java:164 / :193), so while enum E is processed, a values method
         V in a K2 class, called from E's `<clinit>` only through a synthetic accessor of V's
         top, gains `E.<clinit>` in `useIn` after V was dropped, and EnumVisitor then reads V's
         pre-exit blocks. Fixed rule in d (5): a structural test that `useIn` cannot change.
    c. *Measurement* (temporary instrumentation, `tmp_study.rs`):
       - **What it hooks.** `Unit::body` / `body_mut` / `has_body` check a per-method bit "top
         class is `PROCESS_COMPLETE`". A hit is classified against the innermost
         `ProcessClass.process` frame: *own* (same top) or *foreign*. A foreign hit is keyed by
         the innermost `with_unit` caller (`#[track_caller]`, or `same-unit` for linked / current
         units) and sampled backtraces.
       - **How bytes are measured.** A counting allocator. At the final sample, every retained
         body is freed one arena at a time and the freed bytes are recorded by kind, by class kind
         (K1/K2/K3), and by whether the body was ever read by a foreign reader. This is a
         *destructive upper bound*: the last three buckets free more than the drop does.
       - **Uber Eats, unmodified tree, stopped at n = 60,001** (`study-uber.log`; RSS 7,060 MB,
         live 6,767 MB). MB freed:
         | kind | K1 (234,676 bodies) | K2 (309,895 bodies) | K3 (2,283 bodies) |
         |---|---|---|---|
         | blocks | 436.4 | 443.7 | 3.4 |
         | insns | 296.1 | 271.5 | 2.9 |
         | args | 245.5 | 231.2 | 2.9 |
         | SSA vars | 212.8 | 210.4 | 2.6 |
         | regions | 78.1 | 66.7 | 0.7 |
         | conds + compares + rare | 33.1 | 26.6 | 0.3 |
         | `MethodBody` + lists | 72.4 | 89.4 | 0.7 |
         | **body slots (rows above)** | **1,374.4** | **1,339.5** | **13.5** |
         | unit (`drop(u)`: CodeVars, `escaped_code_vars`, retired bodies, slot vectors) | 89.4 | 93.6 | 0.0 |
         | method attrs (non-keep) | 80.0 | 32.2 | 0.7 |
         | class + field attrs | 10.7 | 5.1 | 0.2 |
         | **destructive total** | **1,554.9** | **1,470.4** | **14.3** |
         The drop frees the body slots (1,339.5 MB for K2) plus the part of the unit bucket that
         the sweep can reach once those bodies are gone (CodeVars reachable only from them). It
         does not free the attribute buckets (the drop keeps every attribute, d) or the rest of
         the unit bucket. **Measured saving** at the same n, drop run vs baseline run (both
         `TMP_STUDY=1`): live 6,767 -> 5,544 MB, **-1,223 MB** (83% of the destructive 1,470, 91%
         of the slot bytes; 8,257 K2 bodies, 36 MB of slots, are still kept by d's rules then).
       - **Foreign reads** (b, whole run up to n = 60,001):
         - K2: **3 of 309,895 bodies**. MethodThrowsVisitor read one unvisited method (314
           hits), and codegen read the two methods of one anonymous class of a K2 top that is
           inlined into another top (`AppRatingEntryPoint$1`).
         - K3: 1,539 of 2,283 bodies, by the outer class's codegen (about 978k hits, read within
           one class of completion) and by `ProcessVariables.isArgUnused` on anonymous
           constructors.
         - K1: 4 bodies, by MethodThrowsVisitor. K1 bodies are read in full later by their own
           codegen anyway.
         - **The read subset of K2 is 0.1 MB.** AuroraStore at the end of its run gives the same
           picture: K2 84,548 bodies (426 MB of slots), of which 10 were read.
       - **Share of the growth.** Measured as same-n live deltas between the baseline run
         (`study-uber.log`) and the drop run (`drop-uber.log`), live MB per 10k classes:
         | n | baseline | drop | K2 part |
         |---|---|---|---|
         | 30k -> 40k | +556 | +338 | 218 (39%) |
         | 40k -> 50k | +718 | +431 | 287 (40%) |
         | 50k -> 60k | +818 | +432 | 386 (47%) |
         So K2 is about 40-47% of the "~0.8-1.0 GB per 10k classes" of 26, and K1 plus everything
         else is the other 53-60%, which stays with the drop. (The first version said "55% K2,
         40% K1"; that came from scaling slot MB by the destructive totals, not from a
         measurement.) K1 timeline (tops / bodies at each 10k step, baseline): 433 / 11k,
         2,856 / 57k, 5,615 / 104k, 8,007 / 143k, 11,617 / 194k, 15,043 / 235k. K2 bodies: 5k,
         43k, 95k, 156k, 224k, 310k.
    d. *Design (K2 drop).* Only K2 bodies are dropped. K1 stays whole until its codegen, and K3
       stays (see g).
       - **Where.** In `ProcessClass.process`, take `was_generated = (state ==
         GENERATED_AND_UNLOADED)` at entry. After the passes set `PROCESS_COMPLETE` on the
         non-codegen path, and before `retained_unit` (the sweep), drop the body of every method
         of the class and of its inner classes (recursively) that has a body in the current unit,
         unless one of these holds:
         - (1) `METHOD_CANDIDATE_FOR_INLINE` and no `METHOD_INLINE`;
         - (2) `METHOD_THROWS` missing or not visited;
         - (3) `SKIP_MTH_ARGS`;
         - (4) **the class's codegen host is in another top.** `codegen_host(c)`: follow
           `ANONYMOUS_CLASS.outer` or `INLINED.inlineCls` if `c` has one, else the parent class
           if `c` is inner, until a top class; that top is the host (step-bounded; a loop is
           impossible after ProcessAnonymous's `undoAnonymousMark`, but the walk must not hang).
           All bodies of `c` are kept when `codegen_host(c) != top`. This covers b4 at any
           depth: an anonymous class B whose outer is A, and named or local inner classes of A,
           when A is inlined into another top. Equivalently: keep a class when any class on its
           parent / anonymous-outer / inlined chain ends in a different top. The prototype only
           looked at the class's own attribute (the hole in b4).
         - (5) **structural values-provider test:** the method is non-void and returns an array
           type. That is every method `extractEnumFieldsFromInvoke` can read (b5), and it depends
           only on the method's signature, so it cannot change after the decision. This replaces
           the prototype's `useIn` test (not monotone, b). Not measured: methods returning an
           array are a small part of a class; at ~4.3 KB per K2 body, keeping even 2% more of the
           310k K2 bodies at n = 60k would be ~27 MB. The implementation must count them.
         - Every condition is decided from data that does not change afterwards (b, monotone),
           and a lookup of a dropped body panics (below), so a hole in these rules fails loudly
           instead of changing output.
       - **Guard.** The same stack guard as the sweep: `Unit.busy == 1` and the unit is not
         parked up the `with_unit` chain. Otherwise nothing is dropped (never hit: 0 skips).
       - **The dropped slot.** The slot stays and holds a `Dropped` marker:
         - `Unit::body` / `body_mut` (the non-epoch accessors used by `body_of` and the passes)
           **panic** on `Dropped` ("dropped body"); `java_try` re-raises it like a swept object
           (25e).
         - `has_body` stays true, so unit lookup is unchanged.
         - The epoch accessors `Ctx::body_at` / `with_body_at` (context.rs:1055-1080) must treat
           `Dropped` like a non-matching current body and go straight to the pinned `retired`
           copy. A pinned K2 body (EnumField `constr_insn`, FIELD_REPLACE VAR, FIELD_INIT_INSN
           `BodyRef`s) moves to `retired` on the drop, as on unload (`Unit::replace_body`), and is
           read there, as Java reads the still-reachable object. They must not call the
           panicking `body()` first, as today's code does. `with_body_at` swaps the retired body
           into the slot for `f` and must put `Dropped` back after it.
         - Unit-internal code (unload, sweep roots, `reset_code_vars_if_no_body`,
           `compact_bodies`, the drop loop itself) uses an internal `raw_slot` / `is_dropped`
           probe that treats `Dropped` as no body and never panics.
         - `MethodNode.loaded` stays true and the epoch is not bumped, so no load can run for it.
         - Root attributes are not touched: they are exactly the summary the readers in b use,
           and Java keeps them too.
       - **Not a cache (21c).** Nothing is copied or added. The retained IR is freed, and what
         stays is the root data Java already holds.
       - **IDs.** Body arenas are per body and simply go away. Root IDs, CodeVar IDs
         (`GenArena`) and slots are never renumbered or reused, so identity-hash order is
         unchanged.
       - **Sweep.** It runs right after the drop, so CodeVars reachable only from dropped bodies
         are freed. `escaped_code_vars` (insn trees) stay roots.
       - **Unload and re-processing.** Re-processing is unchanged: the class is still re-processed
         when Java re-processes it, and the drop happens only after that. Nothing reloads a K2
         class in a CLI run.
       - **`-j`.** Same serial program; unaffected.
       - **Cost.** One pass over the class's methods per K2 completion, plus the `codegen_host`
         walk per class. Not measurable in the prototype: AuroraStore, same prof binary,
         `TMP_DROP` unset vs 1, 13.89 / 13.95 s user (r2). The prof build is +7% over the clean
         baseline because of its counting allocator and hooks, not because of the drop.
    e. *Prototype results* (`TMP_DROP=1`; `TMP_DROP=audit` only marks). The prototype has the
       first-round keep rules, not d's (4)/(5).
       - **Audit.** A lookup of a dropped method's body through `Unit::body` / `body_mut` (`Some`
         in audit mode, `None` after a real drop; the epoch accessors call `body()` first, so a
         pinned dropped body read through `body_at` counts too) is recorded with a backtrace. The
         count was **0** on oreo-a11y, AuroraStore, antennapod, Reddit, and over the **full**
         runs of Uber Eats and DoorDash. Dropped / kept: AuroraStore 83,085 / 1,463, Reddit
         474,588 / 7,552, DoorDash 662,930 / 9,835, Uber Eats 1,109,111 / 15,393. This 0 shows
         only that no dropped body was read *on these APKs*; it does not prove the prototype's
         rules (b4, b5 are holes these APKs never exercise).
       - **Output.**
         - The three DEV APKs are `diff -r`-identical to goldens built first from the unmodified
           tree (`target/tmp/golden/<N>`, release `-j 1`). AuroraStore again in r2: same prof
           binary, `TMP_DROP` 0 vs 1, THP on vs off, all four outputs identical to each other and
           to the golden (9,203 `.java`).
         - **Reddit** (r2, `reddit-diff.txt`): same prof binary, `TMP_DROP` 0 vs 1, full
           output `diff -rq` empty (94,596 files, 416,112,946 bytes each). (The first round's
           Reddit golden was deleted without a saved diff record; r2 replaces it.)
         - **Uber Eats**: the first round compared 94,056 files a baseline wrote before it
           stalled at the cap, all identical. Its log (`base-uber.log`) kept no time or
           file-count output, so neither that count's kind nor "thrashed at 8.37 GB for 10
           minutes" is backed by an artifact. r2 re-ran it (`uber-thpon-drop0-timeout.log`,
           `uber-baseline-vs-drop.txt`): same prof binary, `TMP_DROP=0`; the kernel OOM-killed
           the scope after 150 s (journal: `oom-kill`, 8G memory peak), having written 94,081
           files (80,670 `.java`). All 94,081 are byte-identical to the drop run's, which wrote
           143,509 files (130,098 `.java`). So the diff covers 62% of the `.java` files, and
           about half of all drops (542,314 of 1,109,111 by n = 90k) happen after that range.
           The THP-on and THP-off drop runs are identical to each other (r2).
         - **DoorDash**: no baseline to diff (it OOMs under the cap, 26). THP-on and THP-off drop
           runs: identical to each other (109,998 `.java`, r2).
         - A full Uber Eats / DoorDash baseline needs more than the 8 GB cap, which the run rules
           forbid on this machine, and Java `-Xmx6g` output is not byte-comparable (DIVERGENCES).
           What carries the output claim for the remaining 28% / 100% is the argument: the drop
           changes no attribute, ID or traversal order, and a run that reads no dropped body
           (0 above; in the implementation, a run that does not panic) has the same inputs to
           every pass as the baseline. With d's panicking marker every run checks this itself.
       - **Peak RSS, `-j 1`, `MemoryMax=8G`, same prof binary and same boot** (r2;
         `TMP_DROP` unset vs 1, `TMP_STUDY` unset; THP system setting `madvise`, "THP off" =
         `nothp.py`). The first-round table mixed a release-binary baseline with a prof-binary
         prototype, and two of its DEV numbers did not match the saved logs (AuroraStore
         1,020,516 / 628,072 vs logs 996,232 / 633,712); it is replaced by:
         | app | THP | baseline max RSS | K2 drop max RSS | cgroup `memory.peak` base -> drop |
         |---|---|---|---|---|
         | AuroraStore | on | 985,012 KB | 605,004 (-38.6%) | 1,098,711,040 -> 756,367,360 B |
         | AuroraStore | off | 983,060 | 589,564 (-40.0%) | 1,091,293,184 -> 687,255,552 |
         | Reddit | on | 6,763,640 (171.7 s) | 4,088,948 (170.1 s, -39.5%) | 7,131,779,072 -> 5,175,468,032 |
         | **Uber Eats** | on | OOM-killed at 150 s, 80,670 `.java` (r2) | **6,569,704 = 6.27 GiB, 250.9 s** | - -> 7,321,419,776 |
         | **Uber Eats** | off | | **6,567,036, 248.9 s** | - -> 6,972,653,568 |
         | **DoorDash** | on | OOM (26) | **6,171,712 = 5.89 GiB, 376.8 s** | - -> 6,481,592,320 |
         | **DoorDash** | off | | **6,141,396, 419.7 s** | - -> 6,436,634,624 |
         Exit 3 everywhere; Uber Eats 979 errors, 130,098 `.java`; DoorDash 1,062 errors.
         Max RSS does not depend on THP here (Uber Eats 6,569,704 vs 6,567,036 KB). The
         first-round DEV logs at 15-76 KiB per fault came from a different boot; this boot faults
         at ~4-7 KiB per fault with THP on and the same RSS. The cgroup peak includes page cache
         of the written output (reclaimable under the cap, so not an OOM risk, but it is why
         `memory.peak` sits above max RSS). Headroom of max RSS against 8 GiB (8,388,608 KB):
         Uber Eats 21.7%, DoorDash 26.4%.
       - **Uber Eats timeline with the drop** (`drop-uber.log`, `TMP_STUDY=1`; RSS / live MB,
         gap = RSS - live; K1 bodies):
         | n | RSS | live | gap | K1 bodies |
         |---|---|---|---|---|
         | 10k | 3,587 | 3,596 | -9 | 11k |
         | 30k | 4,402 | 4,343 | 59 | 104k |
         | 50k | 5,251 | 5,112 | 139 | 194k |
         | 70k | 5,995 | 5,776 | 219 | 243k |
         | 80k | 6,110 | 5,868 | 242 | 236k |
         | 90k | 6,222 | **5,927** | 295 | 220k |
         | 100k | 6,279 | 5,893 | 386 | 192k |
         | 110k | 6,339 | 5,796 | 543 | 154k |
         | 120k | 6,389 | 5,591 | 798 | 112k |
         | 130k | 6,401 | 5,040 | 1,361 | 17k |
         | end (max RSS) | 6,466 | - | - | 0 |
         **Live peaks at 5.93 GB at n = 90k; RSS keeps climbing to the end while live falls**, so
         the max RSS is set at or after n = 130k by allocator retention (the RSS - live slack grows
         from 219 MB to 1,361 MB as K1 drains), not by the K1 hump. (The first version said the
         peak was the K1 hump at n = 70-80k; that mixed up RSS and live, as 26 B2 warned.) There
         is no end-of-run live sample; the implementation round must record one, and the gap at
         every sample. K2 bodies left over the whole run: 15.4k (105 MB of slots). K3 grows to
         31.8k bodies (148 MB of slots) by the end.
       - Not run with the prototype: Spotify, WhatsApp, Airbnb, Duolingo, Candy Crush. Each of
         them retains K2 the same way, so a drop is expected on all of them. That matters most for
         Airbnb, which has 1.4% headroom today. Unmeasured.
       - Timing: 4.2 / 6.3 min wall on Uber Eats / DoorDash with the prof binary; Reddit and
         AuroraStore show no time cost (above). A clean (uninstrumented) build should be timed in
         the implementation round.
    f. *Risks.*
       - (1) **Completeness is by reader map plus audit, not by types or grep** (b). A reader
         missing from b, or one these APKs never exercise (b4's nested case and b5's accessor
         case were two), would read a dropped body. Required for the implementation:
         - The `Dropped` marker of d: `body` / `body_mut` panic, the epoch accessors fall through
           to `retired`, internal code uses `is_dropped` / `raw_slot`.
         - A `JADX_DROP_AUDIT=1` mode that marks without dropping and reports kept-vs-read per
           keep condition, with (4) split into "own attribute" and "inherited from the chain"
           (nested classes), classified by the `ProcessClass` frame's top.
         - Unit tests that re-process a generated class and then run each reader of b on it:
           an anonymous class nested in a cross-top anonymous class (b4, inlined codegen of X
           must not panic), a values method reached through a synthetic accessor (b5), and a
           pinned FIELD_INIT_INSN / EnumField `constr_insn` on a K2 class read through `body_at`
           (must come from `retired`, must not panic).
       - (2) **Paths that generate a complete class again.** With a NoOp code cache, the API
         re-runs codegen of a `PROCESS_COMPLETE` class on its retained IR: `JavaClass` /
         `ClassNode.decompile`, `MethodNode.getCodeStr` / `collectArgNodes` (the mapping
         exporter), `decompileWithMode`. With dropped bodies that is a panic per (1), not Java's
         output. So the drop must be enabled only by the CLI batch save (`JadxDecompiler.save`
         when nothing calls `getCode` afterwards), with a root flag, and off for API and plugin
         use. (`reloadCode` / `unloadCode` deep-unload first and are safe.)
       - (3) Pinned K2 bodies stay as retired bodies (rare; 25e/B3).
       - (4) Keep conditions (2), (4) and (5) are broader than the reads seen (3 bodies). The
         prototype kept about 1.4% of K2 bodies; d's (4)/(5) keep somewhat more, unmeasured.
       - (5) **Headroom is RSS slack, not live.** The Uber Eats max RSS is end-of-run allocator
         retention on top of a falling live set (e). 21.7% headroom was measured on this boot
         with THP on and off; it has not been measured with other apps running alongside, and
         the cgroup peak with page cache is 7.32 GB of the 8 GiB cap.
       - (6) The first-round baseline and goldens were built with the toolchain from before a
         mid-session `rustup` update (rustc 1.99.1 after it), and the prototype with the new one.
         The identical outputs cover that too; the r2 A/B pairs use one binary.
    g. *Not done, next levers (unmeasured for readers).*
       - **K1.** About 1.4-1.6 GB at the Uber Eats live peak, read only by its own codegen and the
         rare readers 1-2. A K1 body could drop what no reader touches after completion (block
         dominance sets `doms`, `domFrontier`, `postDoms`, `TypeInfo` bounds, SSA use lists);
         each field needs its own reader audit (codegen, MethodThrowsVisitor, `DotGraphVisitor`
         under `--cfg`). **It is not a proven RSS lever.** It would lower the live peak at
         n = 70-90k, but the max RSS is set at the end of the run by the RSS - live slack
         (1.36 GB at n = 130k), and freeing K1 sooner may not lower that high-water mark by its
         byte count. It must be judged by an A/B max RSS run, not by freed bytes.
       - **Allocator slack** (the actual end-of-run driver) is still out of scope (25d rejected
         purge tuning); recorded here only because it, not K1, is what sets the Uber Eats peak.
       - **K3.** Bodies whose outer top is K2-complete or already generated and will not be
         processed again (148 MB of slots at the end of Uber Eats). Reader 3 needs only the
         constructor's argument registers; reader 4 needs d (4)'s chain rule.
    h. *Go / no-go:* **GO for the K2 drop as the next implementation round, with d's corrected
       keep rules (4) chain / (5) structural, not the prototype's.** It is the smallest retained
       form: K2 bodies dropped after re-processing, readers served by the root attributes Java
       already keeps. No run read a dropped body, and output was identical on every APK that
       could be diffed (three DEV goldens, AuroraStore and Reddit same-binary A/B, 62% of Uber
       Eats (`.java`)). Uber Eats and DoorDash finish at `-j 1` under the 8 GiB cap with 21.7% / 26.4%
       max-RSS headroom, THP on or off. The headroom is end-of-run allocator slack over a falling
       live set, so it should be re-checked on the clean build. The implementation must include
       f(1) (panicking `Dropped` marker that spares the epoch accessors, audit mode per keep
       condition, the three unit tests) and f(2) (CLI save only). Then re-run all eight play apps
       and the seven goldens under the 21e protocol, recording max RSS, cgroup `memory.peak`,
       THP mode, and live / gap at every timeline sample and at the end. K1 trimming is not
       justified as the next RSS lever until an A/B run shows it lowers max RSS (g).
    i. *Implementation (worktree `wf/drop` from dfbd7d2).* The K2 drop of d, with the keep rules
       as corrected (d(4) chain walk, d(5) structural), the `Dropped` marker and the audit of f(1),
       and the CLI-only switch of f(2). It changes only what is retained, never what is computed.
       Patch and run logs: `/home/cbass/Code/jadx-rs-wt/artifacts/drop/` (`k2-body-drop.patch`,
       `logs/`).
       - **Where.**
         - `core/process_class.rs`: `drop_completed_bodies` (the d loop over the class and its inner
           classes, recursively), `keep_rule` (d(1)-(3) and (5)), `codegen_host_elsewhere` /
           `codegen_link` (d(4)), and `unit_on_stack` (the sweep guard, shared with
           `retained_unit`). `process` takes `was_generated` at entry and calls the drop on the
           non-codegen path before `retained_unit`, so the sweep that follows frees the CodeVars
           that only dropped bodies held.
         - d(4) walk: `ANONYMOUS_CLASS.outer`, else `INLINED.inlineCls`, else the parent while
           inner, until a class with none of them. It is bounded by the class count (going over
           the bound keeps the class). It reports "own attribute" (the class's own link already
           leaves the top) or "inherited from the chain".
         - d(5): `ret_type.is_array() || MethodInfo` return type `is_array()` (current and
           signature return type; both are fixed by then).
         - d(6) (added after review, retention only): a body that a holder pinned at its current
           epoch (`Unit::is_pinned_current`; the holders are FIELD_REPLACE VAR `BodyRef`s) is kept.
           Dropping it would only move it whole to `BodyPins.retired`. Retired bodies are sweep
           roots, never swept or shrunk, so the drop would keep more than the baseline, whose
           `retained_unit` sweeps and shrinks the same current body. Checked after d(1)-d(5), so
           its row counts only bodies that would otherwise be dropped. It kept 0 bodies on
           AuroraStore and newpipe, so no earlier run had a pinned drop either.
         - d(7) (added in round 28 b, a hole of b4; reworked in 28 e): a constructor (`<init>`)
           of a class that has a class with exactly one constructor below it on that class's
           superclass chain is kept (`anonymous_ctor_ancestors`, an `IdBitSet<ClassId>` built
           once when the drop is enabled, `RootNode::is_anon_ctor_ancestor`). Reader:
           InsnGen.inlineAnonymousConstructor (InsnGen.java:827-838) resolves the called
           constructor with `RootNode.resolveMethod`, which falls back to `deepResolveMethod`
           through the superclasses when the anonymous class does not declare that signature
           (RootNode.java:592-644), then reads `callMth.getArgRegs()` and sets their CodeVars,
           from the codegen of the class that holds the `new`. That body belongs to the
           superclass, not to the anonymous class, so d(4) (which looks at the anonymous class's
           own chain) never covers it. The set is built only from data that is fixed during the
           save: `super_class` (read at load) and the method list. `useIn` is not:
           InlineMethods.replaceClsUsage (InlineMethods.java:192-195) rewrites it while classes
           are processed. Nor is `ANONYMOUS_CLASS`: codegen removes it (InsnGen.java:809) and
           ProcessAnonymous.visit sets it again on a class reload (ProcessAnonymous.java:50-55),
           from usage lists that change too. Exactly one constructor is ProcessAnonymous's
           structural precondition (`filterOnlyOne(..., isConstructor)`, :76), so the set covers
           every class that can ever be marked anonymous. A superclass is matched by raw type
           name (every class of that name), without interning a ClassInfo. A class created after
           the set was built is kept.
       - **The marker** (`ir/context.rs`, `ir/body_drop.rs`).
         - `BodyEntry.mark: Cell<u8>` lives in the slot's padding (the entry stays 24 B, asserted).
           `Unit::drop_body` runs `replace_body(None)` (a pinned body moves to `retired`, as on
           unload) and sets `DROPPED`.
         - The mark is looked at **only when the slot has no current body**. `Unit::body` /
           `body_mut` return a loaded body exactly as before. On `None` they call a cold
           `marked_body`, which panics with `dropped body: <cls>.<mth> ...` on `DROPPED`.
           `is_guard_conflict_panic` (jadx-java `exceptions.rs`) re-raises that message past
           `java_try`, like `swept object:`, so no Java catch swallows it.
         - Unaffected: `has_body` is unchanged and `MethodNode.loaded` stays true. Every
           `put_body` (unload / load) resets the mark.
         - `Ctx::body_at` and `with_body_at` (and `with_body_at_view`, through `body_at`) probe the
           slot without the panic. A matching live body is served. Otherwise the retired copy at
           that epoch is served. If there is no retired copy and the slot is `DROPPED`,
           `body_drop::dropped_read` panics `dropped body: ...` (fix after review). Before the fix,
           an unpinned `BodyRef` at the dropped body's epoch (EnumField `constr_insn`, CodeVar
           `ssa_vars`), which the baseline serves from the current body, fell through to
           `stale body reference: ... was not pinned`. That message is not in
           `is_guard_conflict_panic`, so `java_try` turned it into a catchable RuntimeException,
           and a silent output change was possible. `with_body_at` takes the mark off for `f`
           and puts it back after (also when `f` unwinds). Its retired-swap path restores
           `DROPPED` after the swap back.
         - `Unit::is_dropped` / `raw_body` are the non-panicking probes. The sweep, compaction and
           `reset_code_vars_if_no_body` read the slot directly (`BodyEntry::live`).
       - **Enabling.** `RootNode::set_drop_completed_bodies` (default off) is set by `jadx-cli`
         `save` around `JadxDecompiler.save` and cleared after it, also when the save throws. API
         and plugin paths never set it, so a regenerated class (`JavaClass.decompile`,
         `getCodeStr`, `decompileWithMode`) never sees a dropped slot. Single-class mode does not go
         through `save` and is unaffected.
       - **`JADX_DROP_AUDIT`** (read once; `ir/body_drop.rs` module doc).
         - Unset: drop.
         - `stats`: drop, and print the decision counts per keep rule after the save.
         - `1`: audit. Nothing is dropped. Each decided body is marked with its decision and its
           body is parked in `BodyPins.audit`, so a read takes the cold `None` path, is recorded
           and gets the body back. The sweep and the other unit-internal readers see it as loaded
           (`live`), so an audit run sweeps exactly like a normal run, and its output was
           identical to the goldens (AuroraStore, oreo, antennapod, newpipe).
           - Reads are classified by the innermost `ProcessClass.process` frame's top (a
             thread-local set in `process` only in audit mode): own vs foreign.
           - Epoch-accessor reads (`body_at`, `with_body_at`, `with_body_at_view`) of a marked
             body are recorded the same way unless a holder pinned that epoch (`Unit::epoch_read`;
             fix after review). Before the fix they were never recorded, so "dropped-body reads 0"
             covered only `Unit::body` / `body_mut`, and an unpinned epoch read that would fail
             after a real drop was invisible. Re-run after the fix: AuroraStore and newpipe still
             have 0 dropped-body reads, with the same per-rule rows as before.
           - The report gives, per decision, bodies, bodies read and hits. The first 10 reads of
             would-be-dropped bodies are printed with a backtrace.
         - The audit stash (rather than a mark check on the loaded-body path) keeps the hot
           accessor unchanged in normal runs: a check on that path cost about +0.5 s user on
           AuroraStore (`Ctx::body` stopped being inlined: 8.3% self time in perf).
       - **Unit tests** (`process_class.rs` `tests`; fixture: K2 top `T`, other top `X`,
         `A` = anonymous class of `T` with outer `X`, `B` = anonymous class of `A`, `C` = named
         inner class of `A`, `D` = anonymous class of `T` with outer `T`, `E` = named inner class
         of `T`, `T.values(): String[]`, `T.run(): void`):
         - `k2_keep_rules`: A own, B and C chain, `values` (5), others drop.
         - `k2_drop_keeps_nested_cross_top_and_values_provider`: after the drop, A/B/C/values are
           loaded and readable; run/D/E are dropped with `has_body` still true.
         - `k2_drop_skipped_when_unit_busy`: the guard.
         - `k2_pinned_current_body_is_kept`: d(6). A pinned `T.run` is kept and read through
           `with_body_at`. Once unpinned, the next decision drops it.
         - `k2_unpinned_epoch_read_of_dropped_body_panics`: an unpinned read of dropped `T.run`
           at its epoch through `body_at`, `with_body_at_view` and `with_body_at` (the last two
           inside `java_try`) panics `dropped body:`, which is re-raised, and the mark stays.
         - `k2_audit_records_unpinned_epoch_read`: an unpinned epoch read of an audit-marked
           would-be-dropped body raises `dropped_reads()` on all three accessors.
         - `k2_pinned_body_ref_read_through_body_at`: a FIELD_REPLACE VAR `BodyRef` into `T.run`,
           dropped directly with `Unit::drop_body` (d(6) keeps it in `drop_completed_bodies`), is
           read through `body_at`, `with_body_at_view` and `with_body_at` from `retired`, with no
           panic, and the slot is still dropped afterwards. In the port
           FIELD_INIT_INSN holds a detached `InsnTree` and reads no body; the `BodyRef` holders
           are FIELD_REPLACE VAR and EnumField `constr_insn`.
         - `k2_dropped_body_lookup_panics`: `body` / `body_mut` panic with `dropped body:`,
           `java_try` re-raises it, and a put clears the mark.
         - `k2_audit_mark_keeps_body_readable`: the audit stash path.
         - `k2_keeps_constructors_of_anonymous_superclass`: d(7). `<init>` of `Base` (`Anon`, one
           constructor and not marked anonymous, extends named `Mid` extends `Base`; `Base.useIn`
           lists no subclass, as after replaceClsUsage), of `Mid`, and of `Outer` (its anonymous
           inner class extends it) are kept; `Base.run`, `Anon.run` and `<init>` of `Lone` (its
           only subclass has two constructors) are dropped.
         - Not covered: the b5 accessor path, i.e. EnumVisitor reading a values method through a
           synthetic accessor. It needs a real enum `<clinit>`; rule (5) covers it by signature
           and `k2_keep_rules` covers the rule.
       - **Audit** (`JADX_DROP_AUDIT=1`, same binary). 0 dropped-body reads on all four.
         Columns: bodies kept per rule, then bodies read (all foreign):
         | APK | K2 classes | dropped | (2) | (3) | (4) own | (4) chain | (5) | read (2)/(3)/(4)own/(4)chain |
         |---|---|---|---|---|---|---|---|---|
         | oreo-a11y | 1,009 | 16,018 | 12 | 105 | 0 | 0 | 537 | 0/0/0/0 |
         | AuroraStore | 7,583 | 83,156 | 53 | 273 | 2 | 0 | 1,064 | 6/2/2/0 |
         | antennapod | 4,363 | 54,564 | 4 | 645 | 0 | 0 | 1,119 | 0/0/0/0 |
         | newpipe | 5,833 | 52,321 | 30 | 331 | 10 | **5** | 865 | 3/6/8/**5** |
         Rule (1) kept 0 everywhere. Rule (5) bodies were never read (it is the safety rule for
         b5). **newpipe exercises b4.** 5 bodies are kept only by the inherited chain rule, and
         all 5 are read by another top's codegen (11,298 hits). The prototype's per-class check
         would have dropped them. (newpipe was not in the study's APK set.)
       - **Output.** Every DEV APK (oreo-a11y, AuroraStore, antennapod, newpipe, vlc, mini, Candy
         Crush) at `-j 1` and at the default `-j` is `diff -r` identical to goldens built first
         from the unmodified tree (`target/tmp/golden/<N>`, baseline binary, `-j 1`). Reddit's
         full output is `diff -r` identical to its baseline (94,596 files, 416,112,946 B each).
         No run panicked with `dropped body`, so no run read a dropped body.
       - **Peak RSS, `-j 1`, release, 8G cap, THP `madvise`.** Baseline = unmodified build
         (`target/tmp/jadx-rs-baseline`). DEV rows are single runs; the two timed apps are below.
         | APK | baseline max RSS | drop max RSS | change |
         |---|---|---|---|
         | oreo-a11y | 321,524 KB | 227,448 | -29.3% |
         | AuroraStore | 1,001,340 | 587,964 | -41.3% |
         | antennapod | 771,528 | 443,852 | -42.5% |
         | newpipe | 900,524 | 592,268 | -34.2% |
         | vlc | 2,100,748 | 1,194,136 | -43.2% |
         | Candy Crush | 2,581,660 | 1,477,384 | -42.8% |
         | Reddit | 6,735,444 (2:38.5) | 4,094,112 (2:41.3) | -39.2% |
         | **Uber Eats** | OOM under the cap (26, 27 e) | **6,585,388 = 6.28 GiB**, 4:01, exit 3, 979 errors, 130,098 `.java` | |
         | **DoorDash** | OOM under the cap (26) | **6,146,740 = 5.86 GiB**, 6:02, exit 3, 1,062 errors, 109,998 `.java` | |
         - Uber Eats and DoorDash ran with `JADX_DROP_AUDIT=stats`, which drops exactly as the
           default mode does. They finished with 0 `dropped body` panics. Their cgroup
           `memory.peak` (page cache included) was 6,911,307,776 / 7,269,367,808 B.
         - Max-RSS headroom against 8 GiB: Uber Eats 21.5%, DoorDash 26.7%. These match the
           prototype (6,569,704 / 6,171,712 KB), so rule (5)'s extra keeps cost nothing visible in
           RSS.
         - Decisions:
           | app | K2 classes | dropped | kept (2) / (3) / (4) own / (5) | kept share |
           |---|---|---|---|---|
           | Uber Eats | 106,620 | 1,087,077 | 356 / 11,045 / 2 / 26,024 | 3.3% |
           | DoorDash | 80,975 | 654,260 | 300 / 4,846 / 0 / 13,359 | 2.8% |
           | Reddit | 71,491 | 470,429 | 294 / 3,632 / 1 / 7,784 | 2.5% |
           - The prototype kept 1.4%. Rule (5) is most of the difference (2.3% of Uber Eats'
             K2 bodies).
         - Guard skips: 0 everywhere.
         - No audit (`JADX_DROP_AUDIT=1`) run was done for Uber Eats or DoorDash: audit mode
           frees nothing, so it would hit the baseline's OOM.
         - Not run this round: Spotify, WhatsApp, Airbnb, Duolingo; per-sample live / gap
           timelines (no instrumentation in the tree).
       - **Time** (AuroraStore / antennapod, min of 3 interleaved runs, same boot, each column's
         minimum taken separately):
         | | max RSS | wall | user |
         |---|---|---|---|
         | AuroraStore baseline | 1,015,484 KB | 12.95 s | 12.42 s |
         | AuroraStore drop | 624,484 (-38.5%) | 13.36 (+3.2%) | 12.86 (+3.5%) |
         | antennapod baseline | 782,140 | 8.85 | 8.49 |
         | antennapod drop | 460,524 (-41.1%) | 9.10 (+2.8%) | 8.75 (+3.1%) |
         - **Where the time goes.** The work the drop adds is small, and freeing the bodies is
           about offset by lower system time (fewer page faults, -0.1 to -0.3 s sys).
         - **Code layout.** A build of the same source with the drop never enabled was already
           +0.33 s user on AuroraStore. Every accessor variant tried came out the same:
           - mark check on the loaded path: +0.5 s;
           - check on the `None` path only (the final code): +0.35 s;
           - `Ctx::body_of` reshaped to a single cold fallback: +0.4 s, and it put `Ctx::body`
             back inline;
           - a noreturn cold path: +0.4 s.
           An inert `mark` field alone on the baseline source gave +0.0 to +0.2 s (the noise
           floor of a fat-LTO rebuild).
         - So the remaining ~3% user is code layout and inlining under fat LTO
           (`MethodNode::get_basic_blocks`, `BlockNode::get_instructions` etc. now out of line),
           not drop work. It is not worth chasing with `#[inline(always)]`. Some of the later
           timing runs had a host load average of ~2.
         - Reddit: +3.5% user, +1.8% wall.
       - **Review round (4 findings, all confirmed and fixed).** (1)+(2) The epoch accessors
         panicked catchably on an unpinned read of a dropped body; now they panic
         `dropped body`. (3) Audit did not see epoch-accessor reads; now unpinned ones are
         recorded. (4) A pinned drop freed nothing and escaped the sweep; now d(6) keeps it.
         - Checks after the fixes: `cargo test -p jadx-core -p jadx-java` passes (34 + 112 + 3 +
           131 tests). All 7 DEV APKs (mini, oreo-a11y, AuroraStore, antennapod, newpipe, vlc,
           Candy Crush) are `diff -r` identical to `target/tmp/golden/<N>` at `-j 1` and at the
           default `-j`, with 0 `dropped body` panics. Audit (`JADX_DROP_AUDIT=1`) output is also
           identical.
         - `-j 1` max RSS is unchanged within noise: AuroraStore 589,492 KB, antennapod 438,284,
           newpipe 593,900, vlc 1,190,264, Candy Crush 1,453,856.
       - **IDs and output.** Nothing is renumbered or reused: dropped slots stay, root and CodeVar
         IDs are untouched, and no attribute changes. No observable behavior differs from Java,
         so there is no DIVERGENCES.md row. The `JADX_DROP_AUDIT` report goes to stderr and only
         when the variable is set.
28. **Accuracy vs Java: exceptions and Candy Crush.** From this round on the oracle is Java jadx
    output (F-Droid refs in `jadx-rs-wt/ref/`, Candy Crush in `play-out/java/candycrush`), scored
    with `tools/apk-diff/normalize.py`. Output may change, but only toward Java. Baseline (main
    0251d99), triage and scripts are in `jadx-rs-wt/artifacts/exc/` (`triage.md`,
    `baseline/counts.tsv`).
    a. **Java array index -> ArrayIndexOutOfBoundsException (item 1).** A Rust slice index panic
       is reported as `IndexOutOfBoundsException` (`exceptions.rs`), which is right for a Java
       `List.get` but wrong where Java indexes an array. The shared core now has
       `java::lang::{aget, aget_mut, aset}` (index `i32`). They throw
       `java.lang.ArrayIndexOutOfBoundsException: Index N out of bounds for length M` (HotSpot's
       text; negative indexes too) as a Java throw, so the panic hook prints nothing.
       Rule: use them where the Java source indexes an array. Keep plain indexing for a `List`
       site and for an index that is in range by construction. Applied in `DebugInfoParser`:
       `argRegs[i]` (Java :99), `locals[regNum]` in `DBG_END_LOCAL` (:147), `restartVar` (:193),
       `startVar` (:203 read, :208 store; the read still comes before any mutation), `endVar` and
       the `markAsParameter` slot. `argTypes.get(i)` keeps IOOBE, and the `for (var : locals)` loop
       is still plain iteration. `BinaryXMLStrings`' private `byte[]` `aget` now uses the shared one.
       Java prints the message, or none at all once C2 has compiled the site
       (OmitStackTraceInFastThrow; Candy Crush ref: 358 bare, 120 with message). That is
       JAVA-NONDET: it is not emulated, it is a DIVERGENCES.md row, and `normalize.py` accepts a bare
       AIOOBE line in the ref against the same line with the implicit-exception message in jadx-rs
       (one-way, narrowed in 28 e).
       - **Result** (release, `-j 1`, all 13 F-Droid APKs with a Java ref plus Candy Crush;
         libretube with `JADX_DROP_AUDIT=1` as in the baseline, because the default run hits the
         K2 drop panic, a separate item). Candy Crush goes from 251 to 20 differing files. 232 raw
         files changed: 231 are now equal to Java, and `C2985lh` lost its 3 AIOOBE hunks and keeps
         only its TryEdge hunk. The remaining 20 are exactly the set triage marked as JAVA-NONDET
         (TryEdge identity hash). The 653 stderr `panicked at debug_info_parser.rs` blocks are gone,
         and `candycrush.log` now ends like Java's, `finished with errors, count: 681`. Every F-Droid
         output is byte-identical to the baseline output, so those scores are unchanged (none
         contains an AIOOBE). No normalized diff was added anywhere. Scoreboard:
         `artifacts/exc/after-1/counts.tsv`.
    b. **K2 body drop: constructors read through an anonymous subclass (item 2).** Not a Java
       behaviour change: on main (0251d99) the default libretube-32.1 run panicked after 2 s
       (rc=101, no sources) with `dropped body:
       androidx.media3.session.legacy.MediaSessionManager$RemoteUserInfoImplBase.<init> was
       dropped by the K2 body drop (PORTING.md 27) and read again`. The audit run had exactly one
       foreign read, from the codegen of `MediaSessionManager$RemoteUserInfo`:
       `new MediaSessionManager$RemoteUserInfoImplApi28(str, i, i2)` calls `<init>(String, int,
       int)`, which the anonymous class (outer `RemoteUserInfo`) does not declare (R8; its only
       constructor takes a `MediaSessionManager.RemoteUserInfo`), so
       `inlineAnonymousConstructor`'s `resolveMethod` returns the superclass constructor
       `RemoteUserInfoImplBase.<init>(String, int, int)` and reads its `getArgRegs()`. The d(4)
       codegen-host walk is about the anonymous class's own bodies (its outer is the host, and it
       is kept: "own attribute"), not about a superclass of it, which is a plain top class with no
       `ANONYMOUS_CLASS` / `INLINED`. Fix: keep rule d(7) (27 i). The reader is unchanged.
       - **Result.** libretube default run: rc=3, output `diff -r` identical to the
         `JADX_DROP_AUDIT=1` run of the same binary (audit: `dropped-body reads 0`, d(7) 63
         bodies, 1 read foreign with 22 hits), 1 differing file vs the ref
         (`androidx/core/app/Person.java`, TryEdge JAVA-NONDET). All 14 APKs re-run at `-j 1`:
         every normalized diff (`after-2/<name>.udiff.gz`) is byte-identical to after-1, so no
         score changed and no diff was added; `JADX_DROP_AUDIT=stats` output of vlc and Candy
         Crush is identical to the default run. Max RSS unchanged within noise (libretube
         502,700 KB default vs 716,108 KB audit). Scoreboard: `artifacts/exc/after-2/counts.tsv`.
       - Not measured: the d(7) keep counts on the large play apps (Uber Eats, DoorDash), which
         run near the 8 GB cap; on the APKs above d(7) keeps 0.13-0.24% as many bodies as are dropped.
    c. **The other Java array index sites (item 3).** Faithfulness only: the 28 a helpers now
       replace the "a slice index panic stands in for ArrayIndexOutOfBoundsException" comments at
       the sites where the Java source indexes an array and a jadx catch can see the exception.
       Before, these sites were reported as `IndexOutOfBoundsException`, and a negative `i32` cast
       with `as usize` printed a wrong index in the message.
       - Decode and input: `InsnDecoder.process` `instructions[offset] = insn` (InsnDecoder.java:63,
         `aset`); dex `DataReader.readU4` (DataReader.java:6-9, reached from DexHeaderV41 /
         DexCheckSum under DexFileLoader's catches); java-input `DataReader` `data[pos]`
         (DataReader.java:40-86, the one `byte_at`), `ConstantType.getTypeByTag` `TAG_MAP[tag]`
         (:43), `ClassOffsets.getOffsetOfConstEntry` `constPoolOffsets[num]` (:73),
         `JavaInsnsRegister.get` `INSN_INFO[opcode]` (:415; the array has length 0xCA, a `readU1`
         opcode goes to 0xFF).
       - Visitors: `ProcessInstructionsVisitor.addJump` `insnByOffset[target]` (:153, caught
         there and printed in the "Failed to set jump" error) and `getInsnAtOffset`
         `insnByOffset[i]` (:174, a negative switch data target); `InlineMethods.replaceRegs`
         `regs[regNums[i]] = arg` (:111, caught at :141).
       - `ClsSet`: `TypeEnum.values()[ordinal]` (:413) and `clspClassSources[source]` (:344,
         `source == length` passes the range check), under `RootNode.initClassPath`'s catch.
       - `XMLChar` `CHARS[c]` (:800-895): `chars_at` panicked with the text
         `ArrayIndexOutOfBoundsException: XMLChar.CHARS`, which the JDK never prints; it now
         throws the JDK's AIOOBE. Java guards every read with `c < 0x10000` and `c` is a `char`,
         so it cannot throw in practice.
       - Left as they are: `AttachCommentsVisitor.getInsnByOffset` (Java catches any Exception
         and logs only the offset; the explicit range check gives the same warn and null),
         loop-bounded reads that are in range by construction
         (`getNextInsnOffset`, `removeInsn`, `regNums[i]`, the `TAG_MAP` / `INSN_INFO` fill), and
         `List` sites. Array sites in files outside this item (`stack_frame_type.rs`,
         `stack_state.rs`, `file_type_detector.rs`, `WildcardBound.getByNum`) are not changed.
       - **Result.** All 14 APKs re-run at `-j 1`: every output tree is byte-identical to the
         after-2 run (`diff -rq` empty), so every normalized diff (`after-3/<name>.udiff.gz`)
         equals after-2 and the scoreboard (`artifacts/exc/after-3/counts.tsv`) is unchanged:
         no diff added, none fixed, as expected (no ref contains one of these exceptions). No
         panics in any log. Wall time and max RSS within noise (`after-3/timings.txt`). No
         DIVERGENCES.md row: the change only removes a divergence.
    d. **Remaining diffs are Java nondeterminism (item 4, documentation only).** After a-c every
       normalized diff left is JAVA-NONDET: Candy Crush 20 files, F-Droid 63 (oreo 15, k9 1,
       opencamera 1, antennapod 4, libretube 1, newpipe 8, seal 5, AuroraStore 17, vlc 1,
       connectbot-1.11.1 6). Classification: `artifacts/exc/baseline/fdroid-classified.txt`,
       `triage.md`. DIVERGENCES.md rows extended:
       - `TryEdge.hashCode`: the 20 Candy Crush files (16 byte-identical to Java under
         `-XX:hashCode=2`; `zzxh`, `zzfxa` equal to a fresh default Java run; `zzo` matches Java
         `--single-class` under `-XX:hashCode=0/3/4`; `zzk` matches Java `--single-class`), and the
         F-Droid files not yet named (newpipe `MultiInstanceInvalidationService$binder$1`, coil3
         `DiskLruCache`, which flip in seal between the ref and a fresh Java run; connectbot-1.11.1
         `GapComposer`, `RememberEventDispatcher`, by shape, not rerun).
       - `StackOverflowError`: SOE depth varies between runs of the same JVM, jar and flags. The
         AuroraStore ref has 10 RegionMakerVisitor SOE comments, a fresh default run of the
         pinned jar none (oreo: 4 vs 2), and the knock-on diffs in other classes go with them
         (oreo 11 kotlinx files: getter renames through `renameGetters` → `MethodNode.rename`
         over `relatedMthNodes`; AuroraStore `c1/z4`, `CodedInputStream`, `mg/k`, `z/o1`,
         `xb/b`, `xb/d`, `xb/f`). Against that fresh run jadx-rs differs in 2 AuroraStore files
         (TryEdge) and 1 oreo file (SOE).
       - The refs are a single sample of Java's identity-hash sequence and JIT/stack state:
         regenerating them, or keeping a second fresh default Java run as an alternate oracle
         (a file counts as matching if it matches either run), would shrink the F-Droid list
         (AuroraStore 17 -> 2, oreo 15 -> 1 against the fresh run) but not remove the class.
       - **Result.** No code change, so the outputs are those of after-3; the scoreboard
         (`artifacts/exc/after-4/counts.tsv`) is a copy of `after-3/counts.tsv`: Candy Crush 251
         -> 20 over the round, every F-Droid row unchanged, no diff added.
    e. **Review fixes.** Three findings on a-d, all verified against the code and the Java source,
       all real, all fixed.
       - `normalize.py`'s AIOOBE rule was too broad: it stripped every AIOOBE message on both
         sides, so a wrong index or length in jadx-rs, or an explicit message (System.arraycopy),
         would compare equal, and rule 3 could collapse two WARN blocks that differ only in their
         AIOOBE message. Fast-throw only ever drops the whole message. Now the normalization no
         longer touches AIOOBE lines, and `compare_dirs` adds a one-way tolerance: a file that
         still differs is equal when the normalized line counts are equal and every differing
         line pair is a bare AIOOBE line in ref (optionally `Caused by: `) against the same line
         plus `: Index <i> out of bounds for length <n>` in rs. A ref line with a message must
         match exactly. Re-scoring after-3 with it gives the same lists. `-u` now also prints
         the tolerated hunks of a file that differs for another reason (Candy Crush `C2985lh`).
       - `MUtf8.decode` (MUtf8.java:17, 25, 33) stores into `char[] out = new char[len]` with `len`
         the declared utf16 size from the dex: a string longer than declared throws AIOOBE in
         Java. The three stores now use `aset` (was plain slice indexing: IOOBE and a panic block
         in the log).
       - d(7) relied on `useIn`, which InlineMethods.replaceClsUsage (InlineMethods.java:192-195)
         rewrites while classes are processed, and on `ANONYMOUS_CLASS`, which ProcessAnonymous.visit
         sets again on a class reload (ProcessAnonymous.java:50-55) from usage lists that change
         too. So the anonymous class could vanish from its superclass's `useIn` before the drop
         decision, and its constructors would be dropped and read later (`dropped body:` panic).
         Now d(7) is decided from `anonymous_ctor_ancestors`: the classes above any class with
         exactly one constructor (ProcessAnonymous's structural precondition, :76) on its
         superclass chain, built once from `super_class` and the method lists when the drop is
         enabled (an `IdBitSet<ClassId>` on RootNode, cleared when it is disabled; no interning,
         so ClassInfo IDs are unchanged). See 27 i d(7); the test now sets `Base.useIn` to no
         subclass and leaves `Anon` unmarked.
       - **Result.** Unit tests pass (`cargo test --workspace`). All 14 APKs re-run at `-j 1`
         (libretube, vlc, Candy Crush with `JADX_DROP_AUDIT=stats`): every output tree is
         byte-identical to after-3 (`diff -rq` empty), no `panicked` in any log, every `.list`
         and the scoreboard (`artifacts/exc/after-5/counts.tsv`) equal after-3, and no file is
         added against the baseline. d(7) now keeps more: libretube 385 bodies (was 63), vlc
         2,292 (401), Candy Crush 2,290 (275), against 36,323 / 163,807 / 210,870 dropped
         (`after-5/drop-stats.txt`); max RSS within noise (`after-5/timings.txt`: libretube
         495,808 KB, vlc 1,183,344, Candy Crush 1,457,160).
    f. **Exception stand-in audit, group 1: array sites.** A file-by-file audit compared each
       Rust exception stand-in with the Java site (`artifacts/audit/`). Group 1 has 12 findings,
       each checked again against the Java source. The JDK 25 messages were checked by running
       a small program on the local JDK. Per-finding outcome:
       `artifacts/audfix/outcome-1-array-sites.md`.
       - Fixed with `aget` / `aget_mut` / `aset` (rule from 28 a):
         - `AttachTryCatchVisitor`: `insnByOffset` reads and the NOP store, plus `handlerOffsetArr[i]`
           and `handlerTypes[i]`.
         - `DominatorTree`: `doms[id]`, `doms[predId]`, `doms[f1]` / `doms[f2]` and `collectDoms`.
           PostDominatorTree reaches these with an old pos.
         - `DebugInfoAttachVisitor`: both `insnArr` reads.
         - `LiveVarAnalysis`: every `BitSet[]` read, in Java's order. `uses` / `defs[blockId]` are
           read when a block starts, and `prevIn` is read before the successors.
         - `RenameState`: `vars` and `versions`.
         - `DexInsnData`: `argsReg` in `getReg` and `toString`.
         - `InlineMethods`: the `regs[regNum]` read. Java checks only the upper bound there.
       - New shared `java::lang::System::arraycopy` / `arraycopy_within`. They follow HotSpot's
         check order and AIOOBE messages: the negative source index, destination index or length
         first, then `last source/destination index N out of bounds for object array[L]` /
         `byte[L]`, and a zero-length copy at `pos == length` passes. They are used in java-input
         `StackState.fillFromFrame` / `insert`. Before, `insert` after a `push` past `maxStack` hit
         copy_within's `dest is out of bounds` assert, which was reported as a plain
         RuntimeException.
       - Collection constructors with a negative size now throw `IllegalArgumentException` with
         the JDK text before allocating, as Java does:
         - `FillArrayData.getLiteralArgs` throws `Illegal Capacity: N`. It runs before the
           elemSize switch, and an elemSize 0 payload keeps the raw signed size.
         - dex `AnnotationsParser` throws `Illegal initial capacity: N` for the three offset maps.
           Before, Rust returned an empty map. It throws `Illegal Capacity: N` for both annotation
           lists. Before, that was a `capacity overflow` panic.
       - Skipped, already fixed by 28 c / e: `InlineMethods` `regs[regNums[i]] = arg`, `MUtf8`
         `out[k]` and java-input `DataReader.byte_at`.
       - **Result.** Unit tests pass, 7 of them new. All 14 APKs were re-run at `-j 1`.
         - Every golden is byte-identical (`diff -rq` empty).
         - Every `.list`, every `.udiff`, and the scoreboard
           (`artifacts/audfix/after-1-array-sites/counts.tsv`) equal the round baseline. No diff was
           added and none was fixed, as expected: these sites only throw on malformed input, and
           no ref contains one of them.
         - There is no `panicked` in any log, and the error counts are unchanged.
         - Wall time and max RSS are within noise.
         - No DIVERGENCES.md row is needed, because the change only removes divergences.
    g. **Exception stand-in audit, group 2: messages.** 19 findings, each checked again against
       the Java source. The JDK 25 texts were checked with small programs on the local JDK, run
       from `-cp` because the jadx CLI launcher uses `-classpath`, so jadx classes are in `unnamed
       module of loader 'app'`. Per-finding outcome: `artifacts/audfix/outcome-2-messages.md`.
       - New shared helpers. Rule: use them where the Java site does the matching operation.
         - `java::lang::array_len(n)` for `new T[n]`: `NegativeArraySizeException: <n>`.
         - `java::lang::class_cast_message` / `throw_class_cast` for a failing checkcast: HotSpot's
           `class X cannot be cast to class Y (...)`, with `java.*` in `module java.base of loader
           'bootstrap'` and everything else in `unnamed module of loader 'app'`.
         - `EncodedVal::java_value_class_name` / `throw_class_cast` for `(T) encodedValue.getValue()`.
           `IFieldRef` now has `JavaObject` as a supertrait.
         - `JList::java_get(i32)` for `List.get` where the list class matters. The messages are
           ArrayList `Index I out of bounds for length L`, emptyList `Index: I`, singletonList
           `Index: I, Size: 1`.
       - Panic mapping (`exceptions.rs`):
         - A Rust index above `i64::MAX` in an index panic is a negative Java `int` cast with
           `as usize`, so it is printed signed.
         - `Vec::insert` maps to `List.add(int, E)`'s `Index: I, Size: L`.
         - `JList::insert` / `remove_at` (and `ListMut`) check the index before `modCount++`, as
           ArrayList does.
       - Fixed sites:
         - `AnnotationGen`: a null STRING payload gives the helpful NPE of `unescapeString`, and a
           null TYPE payload gives `ArgType.parse`'s `Failed to parse type string: null`.
         - `InsnDecoder` (both arrays), `BinaryXMLParser.parseResourceMap`, `MUtf8.decode` and
           `DebugInfoParser`'s `new DexLocalVar[regsCount]` now give the NASE message.
         - The invoke-custom casts (`CustomLambdaCall`, `CustomRawCall`, `CustomStringConcat`),
           `ProcessKotlinInternals` `(String)` and the Kotlin metadata `as Int` now give the JDK CCE
           text.
         - `InsnNode.getArg` / `removeArg(int)` and `CodeRenameVisitor`'s `argRegs.get` now give
           the List message of the list class.
         - `DepthRegionTraversal`'s limit error names the visitor by its Java binary name.
           `IRegionIterativeVisitor` now has `JavaObject` as a supertrait (`TernaryMod`,
           `IfRegionVisitor$RemoveRedundantElseVisitor`, `ProcessTryCatchRegions$$Lambda`, ...).
         - `ReplaceNewArray` `lastKey()` gives a bare NoSuchElementException.
         - The dex `readAnnotation` throws `Illegal initial capacity: N` for a negative count, and
           its map is no longer pre-sized from the untrusted count.
         - `String.substring` gives `Range [B, E) out of bounds for length L`.
       - Skipped, already fixed by 28 a / c: `ProcessInstructionsVisitor`, `DebugInfoParser`
         `locals[..]`, java-input `DataReader`.
       - Found while checking, left for group 4: Java's `IMethodRef extends IMethodProto`, so
         `(IMethodProto) v` succeeds for an ENCODED_METHOD value in the invoke-custom builders.
         The port threw a CCE there (fixed in 28 i).
       - **Result.** Unit tests pass (`cargo test --workspace`), 8 of them new. All 14 APKs were
         re-run at `-j 1`.
         - Every golden is byte-identical (`diff -rq` empty).
         - Every `.list`, every `.udiff`, and the scoreboard
           (`artifacts/audfix/after-2-messages/counts.tsv`) equal the round baseline. No diff was
           added and none was fixed, as expected: these sites only throw on malformed input.
         - There is no `panicked` in any log, and the error counts are unchanged.
         - Wall time and max RSS are within noise.
         - No DIVERGENCES.md row is needed: the change only removes divergences, and the lambda row
           now describes what the code prints.
    h. **Exception stand-in audit, group 3: null tolerance.** There are 11 findings where Java
       stores a null that the port threw on. Each was checked again against the Java source. Rule
       (resolved question 14 b/c): keep the null as an `Option`, and throw only where Java
       dereferences it. Use HotSpot's helpful NPE text where the Java expression is known; a
       Java concatenation prints "null". The nullable fields have `tools/ownership/overrides.tsv`
       rows, and the matching `OWNERSHIP.tsv` rows were edited to those values. Running
       `run.sh` again would also drop older hand edits (CodeDecodeState, CatchData), so the
       tables were not regenerated. Per-finding outcome:
       `artifacts/audfix/outcome-3-null-tolerance.md`.
       - Now nullable:
         - `VarNode.type` (`codeVar.getType()` before type inference).
         - `MethodInfo.name` / `alias` (a null invoke-custom name: a NO_INDEX string value; dex ENCODED_NULL is
           `EncodedValue.NULL`, the String "null"). Readers:
           - `makeShortId`, `toString` and the full names print "null".
           - `isConstructor`, `isClassInit`, `hasAlias` and `isOverloadedBy` throw
             `name.equals`'s NPE.
           - `getName` / `getAlias` keep non-null signatures and throw an NPE on null.
         - `SwitchInsn.modifiedKeys` elements (FixSwitchOverEnum's `modifyKey(i, null)` with
           duplicate ordinal keys, now no throw).
         - `FilledNewArrayNode.elemType` (ReplaceNewArray with a non-array `new-array` type;
           `getArrayType` throws).
         - `ExceptionsAttr.list` elements (a NO_INDEX string / type in a dex Throws array; an ENCODED_NULL is the
           String "null"; the attribute
           is kept, and `ArgType.object(null)` throws in MethodThrowsVisitor / `getThrows`, as
           in Java).
         - `SignatureAttr.signature` (class-file utf8 index 0; dex `extractSignature` null now
           adds the attribute as in Java).
         - `IMethodProto::get_return_type` -> `Option<JStr>` (a NO_INDEX dex return type, and
           unloaded refs). The new `arg_type::parse_string_nullable` gives `ArgType.parse(null)`'s
           `Failed to parse type string: null`.
       - `SaveDeobfMapping`'s catch handler uses `JPath::to_absolute_path`, so an empty path is
         `user.dir` and the handler does not throw.
       - Left at first as DIVERGENCES.md rows, revisited in 28 j:
         - `UserRenames` FIELD / METHOD with a null new name (fixed in 28 j).
         - java-input `JavaAnnotationsAttr` with constant-pool index 0 for the annotation type
           or an element name (still an **open finding**, see 28 j).
       - **Result.** `cargo check --workspace --tests` and the unit tests pass, 4 of them new.
         All 14 APKs were re-run at `-j 1`.
         - Every golden is byte-identical (`diff -rq` empty).
         - Every `.list`, every `.udiff`, and the scoreboard
           (`artifacts/audfix/after-3-null-tolerance/counts.tsv`) equal the round baseline. No
           diff was added and none was fixed, as expected: these sites need malformed input or
           API-only data.
         - There is no `panicked` in any log, and the error counts are unchanged.
         - Wall time and max RSS are within noise.
    i. **Exception stand-in audit, group 4: missing throws and other.** 7 findings, each checked
       again against the Java source; the JDK ones against the JDK 25 class files (`javap -c -p`)
       and then against OpenJDK 25.0.4 itself on 20 crafted archives. All 7 are fixed. Per-finding
       outcome: `artifacts/audfix/outcome-4-missing-throws-and-other.md`.
       - Rule: a Java `(T) x` cast of a null succeeds. Keep the null and throw where Java
         dereferences it, after any side effects that come before that point (warn comments,
         storage puts).
       - `CustomRawCall`: a null handle or proto now throws after `buildArgs`, with the helpful
         NPE text of `resolveHandle.getType()` / `fromMethodProto`'s `proto.getArgTypes()`.
         New shared `invoke_custom_utils::MethodProtoValue` for `(IMethodProto) value.getValue()`.
         Java's `IMethodRef extends IMethodProto`, so an `ENCODED_METHOD` value casts too (the
         group 2 follow-up). `CustomLambdaCall` uses it for its three proto casts.
       - `SwitchInsn.targetBlocks` elements are nullable (`Option<Box<[Option<BlockId>]>>`).
         `initBlocks` stores the array before resolving, as Java does, so a mid-loop
         `getBlockByOffset` throw leaves null slots. The SIMPLE-mode `InsnGen` SWITCH dump then
         throws `getLabelName(null)`'s NPE, and `toString` prints "null". OWNERSHIP.tsv /
         overrides.tsv rows updated.
       - `SwitchOverStringVisitor`: `part2Region.getParent().getSubBlocks().remove(..)` goes through
         `i_region::get_sub_blocks_mut`, so an IfRegion parent throws UOE (unmodifiable list), as
         in Java. Before, it was treated as a no-op.
       - `java_try` re-raises `stale body reference: ` and `GenArena: stale ID ` panics (port
         invariant breaks, like `swept object` / `dropped body`), instead of catching them as
         RuntimeException.
       - `DexMethodRef.load()` puts the section reader back when loading throws, so a retry
         throws the same exception again, as in Java.
       - `java.util.zip.ZipFile` follows JDK 25 `Source.findEND` / `initCEN` / `checkAndAddEntry`
         / `checkExtraFields` / `checkZip64ExtraFieldValues`:
         - the 128-byte block END scan;
         - a bare `EOFException` for a comment past EOF;
         - an END at offset 0 is an empty zip;
         - the END size and count checks;
         - `headerSize` covers the comment;
         - extra-field and zip64 validation;
         - "bad entry name or comment" with UTF-8 comment validation;
         - the `countCENHeaders` rescan for an understated `centot`.
       - **Result.** `cargo check --workspace --tests` is clean. The unit tests pass, 4 of them new.
         All 14 APKs were re-run at `-j 1`.
         - Every golden is byte-identical (`diff -rq` empty).
         - Every `.list`, every `.udiff`, and the scoreboard
           (`artifacts/audfix/after-4-missing-throws-and-other/counts.tsv`) equal the round
           baseline. No diff was added and none was fixed, as expected: these sites need a crafted
           dex or zip, or a port bug.
         - There is no `panicked` in any log, and the error counts are unchanged.
         - Wall time and max RSS are within noise.
         - No DIVERGENCES.md row is needed: every change removes a divergence.
    j. **Review follow-up to 28 g-i.** Two review findings, each checked again against the Java
       source.
       - Dex `AnnotationsParser` offset maps (fields, methods, params): Java's `new HashMap<>(n)`
         only sets a threshold and allocates on the first put, but the port still pre-sized the
         three maps from the untrusted directory count (`HashMap::with_capacity`). A count near
         `0x7fffffff` made hashbrown allocate and clear a table of several GB (OOM kill under the
         cap) where Java reads on and fails with an ordinary exception. The maps now start empty,
         as `readAnnotation`'s already did (28 g). Java's `new ArrayList<>(n)` *does* allocate
         `Object[n]` eagerly, so the two annotation lists and `EncodedValueParser.parseEncodedArray`
         keep the eager reservation, through the new `annotations_parser::array_list_with_capacity`:
         a reservation the allocator refuses is `OutOfMemoryError: Java heap space` (as
         `javax::imageio`'s `try_with_capacity`), not a process abort. Unit test
         `huge_counts_do_not_preallocate`.
       - `UserRenames` FIELD / METHOD with a null new name (group 3 #6) is now fixed instead of
         documented. `FieldInfo.alias` is `Option<JStr>` (as `MethodInfo.alias` since 28 h);
         `FieldInfo::set_alias`, `MethodInfo::set_alias`, `FieldNode::rename` and
         `MethodNode::rename` take `impl Into<Option<JStr>>`, so `fieldNode.rename(null)` /
         `mth.rename(null)` store the null and the loop goes on. New `get_alias_nullable` on
         FieldInfo / MethodInfo / FieldNode / MethodNode for the readers that tolerate null;
         `get_alias` keeps throwing the NPE for readers that dereference. `RenameVisitor`
         reads it as Java does: `names.add(null)`, `isValidIdentifier(null)` is false (so with
         `--rename-flags valid` the null alias is replaced by the alias provider), and
         `isAllCharsPrintable(null)` throws the NPE when printable renaming is on;
         `rootPkgs.contains(null)` is false. Residual (DIVERGENCES.md row narrowed): a null alias
         that survives `RenameVisitor` (rename flags without `valid`) prints "null" in Java's
         codegen, while the port's codegen readers throw.
       - Still open (not fixed, not a justified skip): java-input `JavaAnnotationsAttr` with
         constant-pool index 0 for the annotation type or an element name (group 3 #10). Java
         builds a `JadxAnnotation` with a null type / puts a null key; the port throws an NPE
         while reading the attribute. A faithful fix needs `IAnnotation::get_annotation_class`
         -> `Option<JStr>` and `Option<JStr>` value-map keys through the shared input API
         (dex input, `AnnotationsAttr`, `AnnotationGen`, the annotation utilities). Only a
         malformed `.class` input reaches it (no APK). Left for a later round; the DIVERGENCES.md
         row stays and is marked open.
       - **Result.** `cargo check --workspace --tests` is clean (only the warnings that were
         there before). The unit tests pass (`-p jadx-core -p jadx-java -p jadx-dex-input
         -p jadx-java-input -p jadx-input-api -p jadx-cli`), 1 of them new. All 14 APKs were
         re-run at `-j 1` (`artifacts/audfix/scripts/one_after_5_review.sh`).
         - Every golden is byte-identical (`diff -rq` empty).
         - Every `.list`, every `.udiff`, and the scoreboard
           (`artifacts/audfix/after-5-review/counts.tsv`) equal the round baseline: no diff
           added, none fixed (malformed dex or API-only code data).
         - There is no `panicked` in any log.
    k. **Kotlin metadata strings that ModVisitor replaced with a FieldInfo (Play apps).**
       `ModVisitor.replaceConstValue` goes over every annotation that is not SYSTEM, `kotlin.Metadata`
       and `SourceDebugExtension` included. It replaces a value equal to a constant field's
       value with `new EncodedValue(ENCODED_FIELD, constField.getFieldInfo())`, which the port
       carries as `EncodedVal::CoreFieldInfo(id)`. The Kotlin plugin's
       `KotlinMetadataExt.getParamAsStringArray` then does `"$it"` on each d1/d2 element, which
       is `FieldInfo.toString()` = `declClass + "." + name + ' ' + type`. Java prints
       `event.com.appsflyer.sdk_base.referrer.Payload.TYPE java.lang.String` as a field name in
       the Moshi adapters. The port called the cx-free `EncodedVal::to_jstring`, whose
       `CoreFieldInfo` arm only prints a `FieldInfo#<id>` placeholder. Fix:
       `kotlin_metadata_ext::get_param_as_string_array` takes the root and renders
       `CoreFieldInfo` through `FieldInfo::to_jstring(root, id)`. That is Java's
       `FieldInfo.toString`: `ClassInfo.toString` = `getFullName`, the raw `name` rather than the
       alias, and the per-kind `ArgType.toString`. The cx-free placeholder stays.
       Every other reader that can get a value after ModVisitor was checked:
       - `smap/utils/extensions.rs` `get_source_debug_extension`, Java `Extensions.kt`
         `getParamsAsList("value")?.get(0)?.value.toString()`: the same fix. No APK reaches it
         yet (the text has to equal a constant).
       - Already handled through the root: `AnnotationGen.encodeValue` (`instanceof FieldInfo`),
         `PrepareForCodeGen`, `NonFinalResIdsVisitor`, `UsageInfoVisitor`.
       - Java cannot reach these with a FieldInfo, so the placeholder is left alone.
         `AnnotationGen.encodeValue` default branch (ENCODED_FIELD is handled before it).
         `CustomStringConcat` and the invoke-custom utilities (call-site values that ModVisitor
         does not touch). `RegionGen` `/* const */` comment (the field's CONSTANT_VALUE attribute,
         not an annotation). `AnnotationDefaultAttr` (ModVisitor does not replace its values).
         The `AnnotationsAttr` / `JadxAnnotation` / `EncodedValue` `toString`s (debug only:
         `getAttributesString` is printed only for insns and register args, which never carry
         annotation lists).
       - **Result** (reddit `-j 1`, Java at `play-out/java/reddit`). No `FieldInfo#` is left in
         the output. In the normalized list (`artifacts/javaplay/fix/reddit.list`) Differ
         goes from 53 to 6: all 47 `reddit.fi2` files now match Java, and the rest of the list
         is unchanged. `diff -rq` against the old jadx-rs output finds 85 changed files. That
         is exactly the 85 files that held a `FieldInfo#`: the 47 above, plus 38 that Java's
         truncated run never wrote. Each changed line is one old placeholder line (129 of them).
         Every other file is byte-identical. Duolingo, Spotify and WhatsApp had no such files.
    l. **Options round follow-up: `--cfg` attribute text, json frames, audit leftovers.** The
       options round (`jadx-rs-wt/artifacts/opts/`: Java vs jadx-rs over about 40 non-default
       CLI option sets, `cmp/summary.tsv`, `triage-{A,B,C}.md`, `confirm.md`, `bugs.md`) found the
       Java source output equal except known nondeterminism, `--call-graph` (an unported CLI
       `todo!`, left by the owner's decision, now a DIVERGENCES.md row), and two `--cfg` `.dot`
       text gaps. On connectbot-1.8.7-2015 `--cfg --raw-cfg`, 9629 files differed: 9164 only by
       `makeName` identity hashes and label attribute order, 419 also by the INLINE attribute
       text, and 46 left over.
       - **METHOD_OVERRIDE order (DIVERGENCES.md "IMethodDetails hash").** Java prints
         `baseMethods`, a `HashSet<IMethodDetails>`, whose `MethodNode` / `ClspMethod` elements
         hash as `MethodInfo.hashCode()`, the `hash` field the constructor sets (deterministic).
         The port hashed them by arena index. `MethodInfo.hash` was already a field (as in Java);
         the context-free `JavaHash for MethodDetails` could not reach it. Now the set holds
         `MethodDetailsKey` (`i_method_details.rs`): the details plus `hash_code(root, &details)`,
         taken with the root when the element is created (`addBaseMethod`). This is the `XKey`
         pattern ("Identity and equality"): Java's `hashCode()` reads a final field, and Java's
         `HashMap.Node.hash` keeps the same value per entry. It is not a cache. `Simple` /
         `Mutable` keep their constants; neither kind ever enters `baseMethods`. Every reader
         was checked: `getOne` (size 1 only), `MethodGen` `contains`, `merge_sets` and the
         `OverrideMethodVisitor` reads do not depend on the order, so only `toString` changes.
         OWNERSHIP.tsv row through `tools/ownership/overrides.tsv`. Note: re-running
         `tools/ownership/run.sh` also rewrites 5 java-input / input-api rows (`CatchData.types`,
         `CodeDecodeState`, `JavaInsnData.state`) that were edited by hand before and have no
         override; only the `baseMethods` row was taken.
       - **INLINE text (DIVERGENCES.md `MethodInlineAttr.toString`).** It was simplified to
         `[<offset>: ]<TYPE> (RegisterArg, ...)` because every `InsnNode` / `InsnArg` `toString`
         reads `cx.body()` and the stored insn is a detached `InsnTree` (17f), not in any body.
         `InsnTree::to_jstring(cx)` now lays the tree out in a scratch `MethodBody` the way
         `copy_into` lays it out in another method's body (`attach_into`, shared by both), and
         renders it with the ordinary `InsnNode::to_jstring` through a new read-only view,
         `Ctx::with_detached_body_view`. The view is a `BodyView::Detached` arm of `view_mth`;
         `body()`'s hot path is unchanged. That gives Java's full text, e.g.
         `INLINE: 0x0000: INVOKE \n  (r1 I:...BackStackRecord A[D('x0' ...)])\n ... DIRECT call:
         ... A[MD:... (m)] (LINE:191)`. `FieldInitInsnAttr` (`INIT{..}`) uses the same printer.
         INLINE templates are unbound (`unbindSsaVars`, no `sVar`); `INIT{}` trees may carry
         `sVar`s, which print from the `ForeignSsaVar` snapshot (DIVERGENCES.md row on
         `RegisterArg.toString()` of a stored insn; the `MethodInlineAttr.toString` row names the
         third-body view case and its `foreign_name` panic path). Unit test
         `to_jstring_renders_the_stored_insn_like_insn_node_to_string`.
       - **Docs.** New DIVERGENCES.md rows: `DotGraphUtils.makeName` (the identity hash in
         `cluster_<Region>_<hash>` / `Node_InsnContainer_<hash>`; the port prints the arena index)
         and `--call-graph`. The hash-collections row now names the `.dot` label attribute order.
         The `InlineMethods` ternary row now covers the json case (triage-C cluster 5, checked in
         the Java source). `MarkMethodsForInline.inlineMth` stores `unWrapWithCopy()` /
         `copyWithoutResult()`, which shares the body ternary's `IfCondition`
         (`TernaryInsn.copy`). `JsonCodeGen.addMethods` skips only methods that are already
         `DONT_GENERATE`, while `ClassGen.skipMethod` sets that flag on inlined methods only for
         `.java` output. So json prints the inlined method's body with the callers' edits in
         Java, and unmutated in jadx-rs.
       - **`normalize.py` and json.** A `.json` file is now normalized inside the decoded JSON.
         Each string value (class `declaration` WARN comments with `\n\tat` frames) is
         normalized as a text. Each array of `{"code": ...}` line objects is normalized as the
         lines of a text, so the line object of a frame line or of a collapsed WARN repeat is
         dropped, as for `.java`. The result is compared re-serialized. `.java` handling is
         unchanged: k9mail-5.208-2017 ref vs the default rs tree gives a byte-identical list
         and `-u` output before and after. On the options-round json runs, the 11 files that
         differed only by escaped frames now compare equal. Left: the 4 json-synthetic-inline-
         ternary files (antennapod `MaterialDynamicColors`, `DBReader`,
         `CollectionsKt___CollectionsKt`; oreo `CollectionsKt___CollectionsKt`) and the 5 TryEdge
         JAVA-NONDET files that the `.java` runs show as well (antennapod
         `AppLocalesStorageHelper`, `ProgressiveMediaPeriod`; oreo `AppLocalesStorageHelper`;
         k9 `DiskLruCache`, `LocalKeyStore`).
       - **Audit leftovers (round 28 f-j), each checked against Java.**
         - `SwitchInsn.initBlocks`: fixed. The unused first `successors` read is gone; one
           snapshot is taken in Java's evaluation order (nothing in the loop changes the list).
           The array sites are all in range by construction (`toString` loops to
           `switchData.getSize()` = `keys.length` = `targets.length` = `targetBlocks.length`,
           and `getKey` / `modifyKey` callers loop over the keys). They keep plain indexing
           (rule 28 a); no `aget` is needed.
         - `DexAnnotationsConvert` casts: fixed. A wrong value type throws HotSpot's CCE text
           (`EncodedVal::throw_class_cast`, to `java.util.List`, `java.lang.String`,
           `java.lang.Integer`, `...annotations.IAnnotation`). For dex input a null value comes
           only from an ENCODED_STRING / ENCODED_TYPE with NO_INDEX: ENCODED_NULL is
           `EncodedValue.NULL`, whose value is the String "null" (in Java and in the port), so
           Throws, MethodParameters and Signature get "null" for it, not null. The
           `EncodedVal::Null` arms of the array / annotation / int casts (helpful NPE text) are
           not produced by `EncodedValueParser`; they are marked so. These texts reach only
           `LOG.warn`, or a load error for `Signature` / `AnnotationDefault`, and only with
           malformed dex.
         - Stale `body_at` docs: fixed. `FieldReplaceAttr.toString` named `with_body_view` but
           uses `with_body_at_view`, and `get_var_ref` / `BodyPins` now name the readers they
           actually have.
         - `MethodInfo.getName()` nullability: fixed where Java tolerates null. New
           `get_name_nullable` is used where Java passes the name on or prints it:
           `InsnDecoder` invoke-polymorphic and `ConstructorVisitor` (`fromDetails`, now
           `from_details_nullable`, which is public), `MethodNode.toString` (concatenation),
           `InsnGen` `FORCE_RAW_NAME` (`code.add`: `SimpleCodeWriter` appends "null";
           `AnnotatedCodeWriter`, used for json output, appends "null" and then throws
           `str.length()`'s NPE) and `JsonMappingGen` (`setName`, and `setAlias` through
           `get_alias_nullable`: the alias starts as the name, so it is null too). The other readers dereference as Java does (`.equals`, `writeString`).
           `DotGraphUtils.unresolvedMethodFormatName`'s short form returning null is left as is
           (debug-only text).
         - `java/list.rs` `Unmodifiable` docs: corrected. `Kind::Unmodifiable` also stands for
           `List.of` / `stream().toList()`, whose `get` messages differ (checked on JDK 25:
           `List.of` with 1-2 elements gives `Index: I Size: N`, the other sizes and `toList()`
           give `ArrayIndexOutOfBoundsException`). The doc now says this. Behaviour is unchanged.
       - **Result.** `cargo check --workspace --tests` is clean (only the warnings that were
         already there). `cargo test --workspace` passes, with 2 new unit tests (the one above
         and `method_details_key_hash_is_method_info_hash`). Release `jadx-cli` is at
         `artifacts/opts/jadx-rs-fix`. connectbot `--cfg --raw-cfg -j 1`: 9627 files differ
         (`artifacts/opts/fix/cfg-connectbot.list`). `cfgcheck.py` gives 9623 id+order, no
         INLINE bucket, and RESIDUAL 4. The 4 are label attribute order that the script misses:
         it sorts `\l` tokens but not `|` record fields. Splitting on both makes all 9627
         id+order. The 2 NestedScrollView METHOD_OVERRIDE files are now equal to Java. Only
         `.dot` files changed, 461 of them. Re-runs of default and `--add-debug-lines
         --comments-level debug` on all 5 round APKs, json on antennapod and oreo, and cfg on
         mini give output byte-identical to the round's rs output. So do `-m simple` /
         `-m fallback` on oreo and antennapod, old binary vs new (`fix/fixcheck*.txt`).
         The `--add-debug-lines` re-run of mini and connectbot-1.8.7-2015 had no baseline
         (`fixcheck.sh` counted diff's "No such file" error as 0; it now fails on a missing
         baseline or diff exit status 2). In the final stage both baselines were rebuilt with
         the round binary and compared with the final binary: byte-identical
         (`final/opts/finalcheck.txt`).
       - **Final stage (review fixes and re-check).** Review fixes: the `FORCE_RAW_NAME` null
         name throws `AnnotatedCodeWriter.add`'s NPE for json output; `JsonMappingGen` reads
         the alias nullable; the dex ENCODED_NULL docs (above); `normalize.py` decodes a json
         file only when the raw text is exactly Gson's text of the value
         (`gson_dumps`, no duplicate keys), else it compares the text, so a byte difference in
         how the JSON is written still shows (every valid json file of the antennapod, oreo
         and k9 Java and rs trees passes the check); `cfgcheck.py` splits label tokens on
         `\l` and `|` (`cfgcheck-v1.py` is the old one). New unit tests:
         `to_jstring_renders_ssa_bound_and_wrapped_args` (SSA-bound result and use, a
         wrapped insn) and `method_details_key_set_iterates_in_java_order` (`HashSet` and
         `merge_sets` order against Java's bucket order). Re-check with the final binary:
         connectbot cfg 9627 differ, all id+order (v1 script: 9623 + 4 residual), mini 2
         id+order; json 5 / 2 / 2 differ on antennapod / oreo / k9 (the 9 files above),
         byte-identical to the round's rs json; every corpus APK's normalized list and `-u`
         output equal `artifacts/hot/final`; Play duolingo, spotify, whatsapp byte-identical
         to `play-out/rs`, reddit differs by the 85 `FieldInfo#` files of 28 k only
         (`play-out/rs/reddit` predates 28 k; 47 now equal Java, 38 in Java's truncated region). Scoreboard:
         `artifacts/opts/final/scoreboard.md`.
    m. **`--call-graph` ported (jadx-commons jadx-analysis).** On the owner's request, the
       `--call-graph json|dot` `todo!`s in `jadx_cli.rs` (JadxCLI.java:150/157/161) are replaced.
       Only this CLI `todo!`; `command_plugins.rs` and the others stay. `jadx.analysis.callgraph`
       (12 files) is the new crate `crates/jadx-analysis` (`jadx_analysis::analysis::callgraph::…`,
       rule 19 layout), one Rust file per Java file. `port-map.tsv` rows 816-827 come from
       `scripts/port_map.py` logic run on the module alone. `TYPES.tsv` / `OWNERSHIP.tsv` /
       `OVERLOADS.tsv` take only the delta of an `OwnershipGen` run with the module added to
       `MODULES` (which is now in the repo): new rows, plus `CallGraphAttrNode` in the `AttrNode` /
       `IAttributeNode` implementors. The hand-tuned rows are not regenerated (see 28 l).
       - **Shapes.** The `api` interfaces are traits. Nodes are `Shared<dyn ICallGraphNode>`,
         shared by edges and the builder map as Java references are. `edges()` is
         `&JList<Box<dyn ICallGraphEdge>>`. `attributes()` has an `_mut` twin. Writers and
         `writeToString` take `root` (`getRawFullId`); `toString` is `JavaToStringRoot`.
         `JadxCallGraph.builder` is a module function. The builder's `HashMap<MethodInfo, ..>` is
         lookup only. `MethodInfo` is interned (`InfoStorage.putMethod`), so `equals` is
         identity there, and the map is an `IdVec<MethodInfoId, Option<..>>`: the same map, not a
         cache. The exporters keep Java's `HashMap<Integer, Node>` and sort by id, and Gson is
         built without `disableHtmlEscaping` (`\u003cinit\u003e`). Both writers throw
         `RuntimeException("Failed to save JSON file: " + path)` on `IOException`; the DOT writer
         says "JSON" too, as in Java.
       - **Core change.** `forward_attribute_node!` is `#[macro_export]` so the
         `CallGraphAttrNode extends AttrNode` port can forward `IAttributeNode`. Its input-api
         paths go through `$crate::jadx_input_api` (a `#[doc(hidden)] pub use jadx_input_api` in
         jadx-core's lib.rs), so jadx-analysis has no direct jadx-input-api dependency.
       - **Tables.** The hand-chosen field shapes above (`CallGraph.args`/`edges`,
         `CallGraphBuilder.decompiler`, `CallGraphEdge.from`/`to`, `CallGraphExportDot.args`/
         `callGraph`, `CallGraphExportJson.callGraph`) are rows in `tools/ownership/overrides.tsv`,
         and the matching `OWNERSHIP.tsv` rows carry the same rust/scope/override (as in 28 h).
       - **Test.** `JadxCallGraphTest.simpleTest` → `crates/jadx-analysis/tests/java_unit`. Its
         input is `simple.smali` assembled by smali 3.0.9 `Smali.assemble` with `apiLevel = 27`
         (the smali-input default; same procedure as `test.smali.dex`, re-checked byte-identical
         at api 15). It is not in `tests/java-unit-map.tsv`, which covers only jadx-core bridge
         tests (the jadx-dex-input port has no row either). The DIVERGENCES.md `--call-graph` row
         is removed.
         Rust-only extra `unresolved_edges_extra`: `resolvedOnly(false)` with no package filter,
         so the `hello -> PrintStream.println` edge (`"resolved":false`, a MethodInfo-only node)
         is checked. The CLI and `simpleTest` never reach that path. The expected DOT/JSON strings
         are Java's output for the same builder calls (pinned jars).
       - **Result** (`jadx-rs-wt/artifacts/cg/port-check.txt`). With `-j 1 --call-graph json|dot`
         on mini, connectbot-1.8.7-2015, and connectbot `--single-class
         android.support.v4.app.ActivityCompat`, all 6 `callgraph.*` files are byte-identical to
         Java's (`opts/confirm`). `normalize.py` on the whole tree: 0 lines for all 6. The log
         line and the rc match Java's. The `simple.smali` graph equals Java's too.
         Final (`artifacts/cg/final.txt`, `scoreboard.md`): fresh Java vs rs `callgraph.*` are
         byte-identical for json and dot on k9mail-5.208-2017, oreo-a11y and antennapod-3.12.3,
         and for json on Play duolingo (74 MB, no Java OOM). Two Java runs give the same output.
         Default output is `diff -r` equal to main's binary on mini, connectbot and k9.
         Duolingo `--call-graph json` vs default: +2.8 s wall, +6.5 MB max RSS (3.13 GB). The
         graph is built after decompilation, so a streaming Gson writer was not needed.
29. **Single-thread hot spots (profile and plan).** The owner's goal: cut `-j 1` CPU and wall
    time where it grows faster than the app. In `artifacts/drop/play.md`, WhatsApp takes 15:01
    (887 s user) for 105k files, Airbnb and DoorDash 6:00 each, and Duolingo only 2:02 for 79k
    files. The rules of 21, 22 and 24 apply unchanged:
    - output byte-identical to the goldens;
    - no caches or memo tables;
    - no parallel class processing;
    - only the algorithm and the data layout may change, never the results, side effects or
      exceptions of the ported Java.
    This section is the measurement (worktree `wf/hot` at b0a136c), the plan, and the outcome
    of each implemented item (e).
    a. *Baseline.* Unmodified release build, `artifacts/hot/jadx-rs-baseline`. Goldens at `-j 1`
       are in `target/tmp/golden/<N>` for the 14 corpus APKs and for WhatsApp, Airbnb and
       Duolingo. Timings are in `artifacts/hot/baseline/timings.txt`. Every corpus `.list`
       (`artifacts/hot/baseline`) equals `artifacts/javaplay/final/<n>.list`, with no
       differences. Wall / user / max RSS for single runs:

       | APK | wall | user s | max RSS KB |
       |---|---|---|---|
       | vlc-3.7.2 | 0:36.9 | 35.0 | 1,186,156 |
       | candycrush | 0:43.9 | 40.6 | 1,457,556 |
       | connectbot-1.11.1 | **2:43.3** | **159.3** | 2,952,360 |
       | duolingo | 2:03.9 | 115.5 | 3,119,236 |
       | airbnb | 6:06.6 | 354.4 | 5,087,408 |
       | whatsapp | 15:07.8 | 892.1 | 4,814,328 |

       connectbot-1.11.1 has 5.2k files but runs longer than Duolingo. It is the same pathology
       as WhatsApp in a small app (b).
    b. *How it was measured.* `perf record` cannot open a sampling event in this environment
       (`perf stat` works, `perf record` fails with EACCES even for `cycles:u`). Two kinds of
       temporary instrumentation took its place. Both were removed afterwards, and `git status`
       is clean.
       - **Per pass and per method:** a timer around `visitor.visit_method_node` /
         `visit_class_node` in `depth_traversal.rs`, enabled by the `JADX_HOTTMP` variable. It
         prints every method visit of 2 ms or more and every class visit of 5 ms or more, with
         the method size: dex insns, blocks, and the insn / arg / region / SSA-var arena
         lengths. Nested visits (`processMethodUntilVisitor`) are counted inside their outer
         pass too.
       - **Sampling profiler:** an in-process sampler in `jadx-cli/src/main.rs`, enabled by
         `JADX_SAMPLE`. A `SIGPROF` interval timer runs every 5 ms of process CPU, on the
         alternate signal stack, and only on the Java main thread. It walks the frame-pointer
         chain inside the thread's stack mapping and writes the raw IPs with `write(2)`. The
         run used the `target/prof` build (line tables, frame pointers).
         `scripts/symfold.py` symbolizes the IPs through the `nm` symbol table and writes the
         self, inclusive, per-pass and folded tables. `callers.py` and `callsite.py` give the
         chain above a function and the inlined source line of a call site (`llvm-symbolizer
         --inlines`).
       The sampled outputs are byte-identical to the goldens. Temporary counters then measured
       the call counts in the slowest methods (c). Summaries are in `artifacts/hot/profile/`:
       `<app>.{self,incl,pass_outermost,pass_innermost,folded.top200,passes,top_methods}.txt`
       and `counters-*.txt`.
    c. *Where the time goes.* Each table entry gives the share of samples, with time from the
       instrumented pass totals.

       | pass (outermost visitor frame) | whatsapp (183.8k samples) | airbnb (73.1k) | duolingo (25.3k) |
       |---|---|---|---|
       | RegionMakerVisitor | **42.1%** (367 s) | 9.4% (56 s) | 6.4% |
       | ProcessVariables | **23.0%** (209 s) | 10.8% (36 s) | 1.5% |
       | MarkFinallyVisitor | 6.2% (108 s) | 1.7% | 3.8% |
       | IfRegionVisitor | 5.7% (46 s) | 5.9% (12 s) | 1.3% |
       | EnumVisitor (class visit) | 0.0% | **19.5%** (71 s) | 0.0% |
       | not under a visitor | 11.0% | 20.1% | 28.3% |

       Self time on WhatsApp:
       - `block_utils::traverse_successors_until` (Java `traverseSuccessorsUntil`, the DFS of
         `isPathExists` / `isAnyPathExists`): **42.5%**;
       - `region_utils::is_region_contains_region_in`: **19.6%**;
       - `Ctx::body`: 7.0%;
       - `BitSet::set_int`: 4.1%;
       - `process_variables::is_all_use_after`: 2.5%.

       Self time on Airbnb:
       - `traverse_successors_until`: 13.5%;
       - `FieldInfo::java_equals`: **8.5%**;
       - `is_region_contains_region_in`: 6.5%.

       On Duolingo (the control), `traverse_successors_until` has 5.0% self time and nothing
       else is above 2.1% outside the allocator and `Ctx::body`. Where the DFS is called from
       (the outermost DFS frame, with its inlined source line), as a share of all samples:

       | call site | whatsapp | airbnb | duolingo |
       |---|---|---|---|
       | `IfRegionMaker.isCandidateForOutBlock` (`isPathExists(thenBlock/elseBlock, pred)`, via `findOutBlock` ← `restructureIf`) | **40.2%** | 0.4% | 2.7% |
       | `TryCatchBlockAttr.exploreTryPath` `isPathExists(successor, searchBlock)` | 4.9% | 0.3% | 0.5% |
       | `BlockUtils.getBottomBlockList` attempt 2 `isAnyPathExists` (mostly from `exploreTryPath`) | 4.1% | 0.7% | 2.7% |
       | `RegionUtils.hasPathThroughBlock` ← `ProcessTryCatchRegions.wrapBlocks` | 0.0% | **7.0%** | 0.3% |

       Under ProcessVariables, `is_all_use_after` is 22.7% inclusive of WhatsApp. 19.5% of
       that is `isContainerContainsUsePlace` → `isRegionContainsRegion` parent walks.
       Under EnumVisitor, 8.0% of Airbnb is `java_equals` ← `ClassNode.searchField` ←
       `searchFieldPutInsn` ← `processEnumFieldByField`.

       The slowest methods (`top_methods.txt`). Columns: pass, s, dex insns, blocks, region
       arena, SSA vars. `X.HQ4.A06` is a large switch over strings, and Java reports "Code
       decompiled incorrectly" for it too. It is processed once; most other methods are
       processed twice (unload/reload).

       | pass | s | insns | blocks | regions | vars | method |
       |---|---|---|---|---|---|---|
       | RegionMakerVisitor | 358.6 | 14,712 | 4,069 | 575,899 | 4,287 | whatsapp `X.HQ4.A06(Context, Gvw, String)` |
       | ProcessVariables | 153.2 | 14,712 | 4,069 | 577,592 | 4,287 | same |
       | MarkFinallyVisitor | 53.8 | 20,406 | 1,985 | – | 5,628 | whatsapp `X.27u.BpU(Bundle)` |
       | IfRegionVisitor | 29.3 | 14,712 | 4,069 | 577,591 | 4,287 | whatsapp `X.HQ4.A06` |
       | ProcessVariables | 9.1 ×2 | 572 | 158 | 32,617 | 159 | whatsapp `X.AeD.A02` |
       | IfRegionVisitor | 4.5 ×2 | 8,098 | 1,868 | 75,328 | 2,416 | whatsapp `SendE2eStatusJob.A0M()` |
       | ProcessVariables | 4.1 ×2 | 5,266 | 943 | 48,980 | 1,451 | whatsapp `MatroskaExtractor.CSf` |
       | MarkFinallyVisitor | 4.1 ×2 | 7,094 | 1,281 | – | 1,926 | whatsapp `X.HQ6.A05` |
       | ProcessVariables | 3.9 ×2 | 8,098 | 1,868 | 75,328 | 2,416 | whatsapp `SendE2eStatusJob.A0M()` |
       | MarkFinallyVisitor | 3.4 | 4,691 | 891 | – | 1,437 | whatsapp `X.NMn.CDa` |
       | ProcessVariables | 3.0 | 16,294 | 2,489 | 26,685 | 4,626 | whatsapp `X.0uK.run()` |
       | ProcessVariables | 2.7 | 7,856 | 1,420 | 40,143 | 2,328 | whatsapp `X.Hzb.run()` |
       | IfRegionVisitor / ProcessVariables | 2.3 / 2.0 ×2 | 4,512 | 1,203 | 54,584 | 1,268 | whatsapp `SendE2EMessageJob.A06` |
       | MarkFinallyVisitor | 1.8 ×2 | 4,288 | 549 | – | 1,143 | whatsapp `X.OBZ.A0A()` |
       | ProcessVariables | 1.7 | 3,618 | 765 | 59,808 | 1,210 | whatsapp `ContactsHubViewModel$loadContacts$1.invokeSuspend` |
       | RegionMakerVisitor | 14.3 / 14.0 ×2 | 8,265 / 8,049 | 4,269 / 4,162 | 3,153 | 3,084 | airbnb `swd0.<clinit>` / `rwd0.<clinit>` |
       | EnumVisitor (class) | 2.3 each, ~31 classes ×2 | | | | | airbnb `gtd0`, `htd0`, `etd0`, `ysd0`, `itd0`, ... |
       | ProcessVariables | 70.6 ×2 | 7,750 | 1,276 | 165,453 | 3,143 | connectbot-1.11.1 `TerminalKt.TerminalWithAccessibility` |

       Counters, measured on the unmodified code (`--single-class`, temporary counters):
       - **`X.HQ4.A06`, RegionMaker:** 225,468 `restructureIf`; 117,499 `findOutBlock` reach
         attempt two; 302,822 `isCandidateForOutBlock`; 33.6M `isPathExists` from it; **36.0G
         DFS steps** (`traverseSuccessorsUntil` invocations), about 1,070 per query on 4,069
         blocks.
       - **`X.HQ4.A06`, ProcessVariables:** 320,355 `isAllUseAfter`; on average 2.1 sub-blocks
         and **5,714 use places** in `toCheck` per call (1.83G `HashSet` inserts); 2.21G
         `isContainerContainsUsePlace`; **54.5G parent steps** (24.6 per check).
       - **connectbot `TerminalWithAccessibility`, ProcessVariables:** 323,935 calls; 35
         sub-blocks and 1,675 use places per call; 4.70G checks; 47.3G parent steps.
       - **`X.27u.BpU`, MarkFinally:** 8.56M `isPathExists(successor, searchBlock)` from
         `exploreTryPath`; 5.15G DFS steps.
       - **airbnb `swd0.<clinit>`, RegionMaker:** 2.23M `isPathExists` from
         `hasPathThroughBlock`; 1.03G DFS steps.
       - **airbnb enum `gtd0`, EnumVisitor:** 1.00M `searchField` calls from
         `searchFieldPutInsn`; each one scans the field list (2.33 s per class).

       Verdict on the earlier suspicion. `ProcessVariables.isAllUseAfter` is confirmed, but it
       is second. The biggest cost is `isPathExists` called once per query in
       `findOutBlock`. All these sites share one cause. Java answers many path or containment
       queries against the same source, or the same use-place list. Each query is a fresh walk
       of the graph (DFS over blocks, parent chain over regions). The number of queries
       grows with the method's size (preds × dom-frontier candidates, use places × candidates,
       fields × SPUTs), and so does each walk. One huge method is enough to dominate an app.
       Not planned:
       - `IfRegionVisitor` / `TernaryMod` cost comes from `DepthRegionTraversal.traverseIterative`
         restarting the whole traversal after each change. A resumed traversal can see a
         different region tree, so equivalence cannot be proved locally.
       - `RegionMaker`'s 575k regions for `X.HQ4.A06` are Java's own duplication, bounded by
         `regionsLimit`. The count is behavior and stays.
    d. *Plan* (biggest saving first; one W item each, protocol of 21e). Every item keeps the
       Java call structure and the query semantics. It changes only how one call computes its
       answer. The extra structures are scratch, local to one algorithm run (21c "not
       caches"): they are built eagerly at the start of the run and dropped at its end, never
       filled on a query, never kept across calls or passes.
       - **H1. `IfRegionMaker.findOutBlock`: answer all `isPathExists(thenBlock, pred)` /
         `isPathExists(elseBlock, pred)` of attempt two from one reachability set per
         branch.**
         - *Semantics.* `isPathExists(start, end)` is `start == end`, or else
           `traverseSuccessorsUntil(start, end, new BitSet(), clean=true)` (the
           `getCleanSuccessors().contains(end)` pre-check is a special case). The DFS has no
           side effects except its local `visited` set. It returns true iff some block `s`
           reachable from `start` in one or more clean edges satisfies `s == end` or
           `end.isDominator(s)` (`doms(end)[pos(s)]`).
           - Self-loop edges are skipped (`s == from`), and a self-loop adds no reachability.
           - `start` itself counts only when it is reached again through a longer cycle.
           - `pred` is always true here.
           - The `visited` pruning only cuts repeats, so the DFS covers all of `Reach+(start)`
             unless it returns early.
         - *Design.* `block_utils` gets `CleanReach { start, reach: BitSet }`, built by one
           iterative traversal over clean successors from `start` that skips self-loop edges.
           Its query is `reaches(cx, end) = start == end || reach[pos(end)] ||
           reach.intersects(doms(end))`.
           - In `find_out_block` the two sets (then, else) are built right before the
             attempt-two candidate loop. They are built only when some union candidate has two
             or more predecessors, so methods that never query pay nothing. They are passed to
             `is_candidate_for_out_block`, which calls `reaches` in place of
             `is_path_exists_block_node_block_node`.
           - The CFG cannot change during the loop: `is_candidate_for_out_block` takes `&Ctx`,
             and the loop only sets bits in a local `candidates`.
           - When `doms(end)` is `None`, the original DFS is called for that query. That keeps
             Java's NPE ordering: Java throws at the first newly visited block, after earlier
             `s == end` hits.
         - *Equivalence.* Same booleans for every query, from the reachability argument above.
           Same coverage bits and candidate set, so the same `getBottomBlock` /
           `getPathCross` input. No observable state changes.
         - *Expected saving.* On `X.HQ4.A06`, the 36.0G DFS steps become about 117k × 2 ×
           4,069 ≈ 1.0G traversal steps, plus 33.6M bitset intersections of 64 words. That is
           ~340 s of WhatsApp's 887 s user (40.2% of samples). Airbnb gains ~1–2 s and Duolingo
           ~3 s.
         - *Files:* `core/utils/block_utils.rs`, `core/dex/visitors/regions/maker/if_region_maker.rs`.
       - **H2. `ProcessVariables`: hoist the use-place set, test region containment in O(1),
         stop at the first use place that is not covered.**
         - *Semantics.* `isAllUseAfter(checkPlace, usePlaces)` returns `blockFound && ∀ p ∈
           toCheck ∃ i ≥ k: contains(sub_i, p)`. Here `toCheck` is `new HashSet<>(usePlaces)`
           (first of each `UsePlace.equals` class), and `k` is the index of the first sub-block
           `== checkPlace.block`. The `removeIf` loop with its early `return true` computes
           exactly that: removal order is not observable, and an empty set at index `i ≥ k`
           means every element was covered.
           - `contains(sub, p)` is `sub == p.block`, or (`sub` is a region and
             `isRegionContainsRegion(sub, p.region)`).
           - `isRegionContainsRegion(sub, r)` is true iff `sub` is on the parent chain of `r`
             (`r` included). Otherwise, when the chain ends (null parent) at a root that has
             `EXC_HANDLER`, the answer is `isRegionContainsExcHandlerRegion(sub, root)`.
           - None of these calls has side effects.
         - *Design.*
           - (1) `declareVar` builds the deduplicated lists of `mergedUsage.getAssigns()` and
             `getUses()` once, with the same key and first-wins rule as today. It hands them to
             `checkDeclareAtAssign` → `canDeclareAt` → `isAllUseAfter` for every candidate.
             This is loop-invariant code motion: nothing in the candidate loop modifies
             `mergedUsage`, and the loop ends at the first successful candidate.
           - (2) After `CollectUsageRegionVisitor` and before the `declareVar` loop, the visit
             builds a `RegionForest` over `body.regions` parent links. It holds children in CSR
             form, and `tin` / `tout` / `root` per `RegionId` from one iterative DFS. Then
             "`a` is on the parent chain of `b`" is `tin[a] <= tin[b] && tout[b] <= tout[a]`.
             The visit only adds attributes and flags; no region's `parent` changes during
             it. If a parent cycle is found while building (Java would loop forever in its
             walk), the forest is not used and the original walk runs.
             (Superseded after review: a whole-body forest kept across the `declareVar` loop is
             a snapshot of a live field. The landed design builds the forest per candidate
             search, over the use-place chains only, under a shared borrow; see e.)
           - (3) `isAllUseAfter` finds `k` as today. For each `p`, in list order, it checks
             `∃ i ≥ k`: block identity, or an O(1) ancestor test for region sub-blocks. If that
             fails and `root[p.region]` has `EXC_HANDLER`, it calls the unchanged
             `isRegionContainsExcHandlerRegion(sub_i, root)` for the region sub-blocks. It
             returns false at the first uncovered `p`. The `LoopRegion` check in `canDeclareAt`
             uses the same ancestor test.
         - *Equivalence.* Same boolean per call (the ∀∃ form above), the same exception-free
           reads, and the same `DECLARE_VAR` / `setDeclared` / `DeclareVariablesAttr` effects
           in the same order. Those effects come only from `checkDeclareAtAssign(var)` /
           `declareVarInRegion`, which are unchanged.
         - *Expected saving.*
           - `X.HQ4.A06`: the 54.5G parent steps and 1.83G inserts become about 2.2G O(1)
             tests at most, plus one insert per merged use place per code var. That is ~150 s.
           - WhatsApp in total: ~180 s (22.7% of samples).
           - Airbnb: ~30 s. connectbot-1.11.1: ~130 of 159 s.
         - *Files:* `core/dex/visitors/regions/variables/process_variables.rs`,
           `core/utils/region_utils.rs` (forest type and an `_in`-style ancestor query).
       - **H3. Multi-target path queries: `exploreTryPath`, `wrapBlocks` /
         `hasPathThroughBlock`, `getBottomBlockList` attempt 2.**
         - *Semantics.* By the H1 argument, `∃ t ∈ T: isPathExists(start, t)` equals one DFS
           from `start` that stops at the first `s ∈ Reach+(start)` with `s ∈ T` or `s ∈
           ∪_{t∈T} doms(t)`, or `start ∈ T`. One early-exit DFS replaces `|T|` of them and
           visits no more blocks than the first of those DFSs does.
         - *Sites.*
           - (1) `TryCatchBlockAttr.exploreTryPath`: the `searchBlocks` loop (`HashSet`, only
             "any" is observed) becomes one multi-target DFS. Its `∪ doms` is built once per
             `exploreTryPath` run; `searchBlocks` is a parameter that never changes during the
             run.
           - (2) `ProcessTryCatchRegions.wrapBlocks`: every `hasPathThroughBlock(dominator,
             cont)` has the same source. One `CleanReach` for `dominator` (H1) is built before
             the sub-block loop. Regions are mutated inside the loop (`Region::add`), but
             blocks and edges are not. `hasPathThroughBlock` keeps its recursion order, its
             `cont == block` and `InsnContainer` cases and its unknown-container throw, and
             swaps only the leaf `isPathExists`.
           - (3) `getBottomBlockList` attempt 2: when `blocks.len()` is at least a measured
             threshold, one `CleanReach` (or the non-clean `AnyReach` for `isAnyPathExists`,
             with its `end.isDominator(start)` pre-check kept) per `from` is built up front.
             The candidate × from loop then runs unchanged on O(N/64) answers. Below the
             threshold the code stays as it is. Both paths give the same answers.
             (Landed differently: one `AnyReach` per try block for the whole `exploreTryPath`
             run, no threshold; and `wrapBlocks` runs its tests in a read-only phase. See e.)
         - *Equivalence.* Same booleans, and therefore the same edges, bottom blocks and
           wrapped regions, in the same order.
         - *Expected saving.* `X.27u.BpU` (8.56M queries, 5.15G steps) drops most of its
           54 s. That is ~70 s of WhatsApp (explore_try_path is 8.9% inclusive), ~25 s of
           Airbnb (`swd0` / `rwd0.<clinit>` 14 s each, two loads) and ~3 s of Duolingo.
         - *Files:* `core/dex/trycatch/try_catch_block_attr.rs`,
           `core/dex/visitors/regions/process_try_catch_regions.rs`,
           `core/utils/region_utils.rs`, `core/utils/block_utils.rs`.
       - **H4. `EnumVisitor.searchFieldPutInsn`: one `FieldInfo.equals` per SPUT instead of
         `searchField`.**
         - *Semantics.* Java tests `Objects.equals(cls.searchField(f), enumFieldNode)`.
           `searchField` returns the first field in `cls.fields` with `F.info.equals(f)`, and
           `FieldNode.equals` compares `fieldInfo`. `enumFieldNode` is itself in `fields`: it
           came from `searchField` on the same list, and the list only grows (`addField` of
           fake fields). So, because `FieldInfo.equals` is an equivalence relation (name
           `String.equals`, `ArgType.equals`, `ClassInfo.equals`), the test is
           `enumFieldNode.info.equals(f)`. A null `f` gives false in both forms. The
           `index_as_field_info` cast is kept, so a non-field index fails the same way.
         - *Design.* `search_field_put_insn` compares `FieldInfo::java_equals(cx.root,
           enum_field_info, f)`. W4 first checks that `ArgType.equals` is symmetric and
           transitive for the field types involved (for example `ObjectType` against
           `GenericObject` in both directions), and adds a debug assertion run over the corpus
           that compares the two forms.
         - *Equivalence.* Same SPUT returned, and no other effect (`searchField` is pure).
         - *Expected saving.* gtd0-class enums go from 1.00M field-list scans to 1.00M
           compares: ~65 s of Airbnb (19.5%), nothing on WhatsApp.
         - *Files:* `core/dex/visitors/enum_visitor.rs`.
       - **Total expected.**
         - WhatsApp: ~590 s of 887 s user, to about 5 minutes wall.
         - Airbnb: ~120 s of 354 s.
         - Duolingo: ~7 s.
         - connectbot-1.11.1: ~130 s.
         - DoorDash was not profiled. Check it after H1–H4.
       - **Per item.** Module tests; a unit test that compares the new query with the original
         DFS / walk on random CFGs and region trees (including self-loops, unreachable blocks,
         exception-handler roots and duplicate use places); every golden (14 corpus APKs plus
         WhatsApp, Airbnb and Duolingo) `diff -r` identical; WhatsApp, Airbnb and Duolingo
         timed at `-j 1`; RSS within noise. The per-call scratch sets are about 4k bits per
         query source, and the region forest is 3 × `u32` per region.
    e. *Outcome* (one entry per item; timings in `artifacts/hot/<item>/timings.txt`).
       - **H1 landed.** `block_utils::CleanReach` (`new(cx, start)`, `is_path_exists(cx, end)`);
         `find_out_block` builds one for `thenBlock` and one for `elseBlock` right before the
         attempt-two loop, only when some union candidate has two or more predecessors, and
         passes them to `is_candidate_for_out_block` (new last parameter; `None` keeps the plain
         `isPathExists` calls). `BlockNode::try_clean_successors_of` is the non-throwing read of
         `cleanSuccessors` the build needs.
         - *Exact equivalence, including the throwing cases.* `CleanReach::is_path_exists`
           keeps the Java pre-check unchanged (`start == end ||
           getCleanSuccessors(start).contains(end)`, with its `equals` and its NPE on a null
           list) and replaces only `traverseSuccessorsUntil(start, end, new BitSet(), true)`.
           The build keeps `R` by identity (`reach_id`, arena index) and by pos (`reach_pos`).
           The answer is `reach_id[end] || reach_pos.intersects(doms(end))`, which is the DFS's
           `s == until` hit (identity) or `until.isDominator(s)` hit (pos) over `R`. The DFS
           itself is called instead, so its exact answer and exception come back, when the
           build met one of these: a null `cleanSuccessors`, a negative pos, or two blocks
           of `R` sharing a pos (the DFS's pos-keyed `visited` would alias them and its result
           would depend on visit order). It is also called when `end` has null or `EmptyBitSet`
           doms. So the build never throws, and no query throws or answers differently from Java.
         - *Tests.* `block_utils::clean_reach_tests`: 1,500 random CFGs (1–40 blocks, self
           loops, duplicate edges, cycles through `start`, unreachable blocks, random doms with
           out-of-range bits), with every (start, end) pair compared to
           `is_path_exists_block_node_block_node`. Then 2,000 more with defects (null doms,
           `EmptyBitSet` doms, null `cleanSuccessors`, duplicate pos, negative pos), comparing
           answers or panic messages. It asserts that the throwing defects do throw. A
           mutation (dropping the `intersects` term) makes the first test fail.
         - *Output.* `diff -r` against `target/tmp/golden/<N>` is empty for every golden, with the
           same exit code as the baseline run (0 for mini, 3 for the rest):
           - `-j 1`: all 14 corpus APKs (mini, connectbot-1.8.7-2015, k9mail-5.208-2017,
             shatteredpd-4.0.2, opencamera-1.56.2, oreo-a11y, antennapod-3.12.3, libretube-32.1,
             seal-1.13.1, newpipe-0.29.1, AuroraStore-4.8.1, vlc-3.7.2, candycrush,
             connectbot-1.11.1), WhatsApp, Airbnb (3 runs) and Duolingo. oreo-a11y,
             AuroraStore-4.8.1 and antennapod-3.12.3 ran 3 times each.
           - default `-j`: all 14 corpus APKs and Duolingo. WhatsApp and Airbnb were not run at
             the default `-j`: class processing is single-threaded in both modes (22), and only
             the writer thread differs.
           The run log is `artifacts/hot/h1/verify.txt`, written by `scripts/verify_one.sh`.
         - *Time* (`-j 1`, wall / user s, release; H1 binary `artifacts/hot/jadx-rs-h1`):

           | APK | baseline | H1 | change |
           |---|---|---|---|
           | whatsapp (1 run) | 15:07.8 / 892.1 | **9:20.5 / 548.4** | **−344 s user (−38.5%)** |
           | airbnb (min of 3) | 5:57.8 / 346.0 | 5:58.8 / 346.2 | noise (expected 1–2 s) |
           | AuroraStore-4.8.1 (min of 3) | 13.94 / 13.05 | 13.94 / 13.01 | noise |
           | antennapod-3.12.3 (min of 3) | 9.38 / 8.85 | 9.44 / 8.87 | noise |
           | oreo-a11y (min of 3) | 3.32 / 3.19 | 3.31 / 3.18 | noise |

           | connectbot-1.11.1 (1 run each mode) | 2:43.3 / 159.3 | 2:42.5 / 157.9 (default `-j` 2:40.6 / 157.1) | noise |
           | duolingo (1 run each mode) | 2:03.9 / 115.5 | 2:01.5 / 113.1 (default `-j` 1:57.2 / 112.9) | −2.4 s user (expected ~3 s) |
           | vlc-3.7.2 / candycrush (1 run) | 36.9 / 35.0, 43.9 / 40.6 | 37.3 / 34.7, 43.4 / 39.5 | noise |

           Max RSS for WhatsApp is 4,820,200 KB, against 4,814,328 KB before. The saving matches
           the plan (~340 s, the 40.2% `isCandidateForOutBlock` share).
           connectbot-1.11.1 is not expected to drop under H1. Its "same pathology" (a) is one huge
           method, and the cost in that method is `ProcessVariables` (`TerminalWithAccessibility`,
           70.6 s ×2 in c), not `findOutBlock`. H2 addresses it.
       - **H2 landed** (second design, after review; the first design and why it was replaced are
         under *Review* below). In `ProcessVariables`: `DeclareSearch` (`new(cx, mergedUsage)`,
         `can_declare_at`, `is_all_use_after`), `ChainForest` (`new(&regions, starts)`,
         `contains`), `dedupe_use_places`. Java's `can_declare_at` / `is_all_use_after` /
         `isRegionContainsRegion` are kept line for line; they are the fallback and the reference of
         the tests. `region_utils::is_region_contains_exc_handler_region` is now `pub(crate)`.
         - *Where.* `checkDeclareAtAssign(list, mergedUsage)` keeps its `assigns.isEmpty()` early
           return. It then builds one `DeclareSearch` and runs its unchanged candidate loop on
           `DeclareSearch::can_declare_at`. The loop only reads (`canDeclareAt` takes `&Ctx`) until
           the first success. The search is then dropped, and only after that does
           `checkDeclareAtAssign(var)` take `&mut Ctx`. When `DeclareSearch::new` returns `None`,
           the loop runs Java's `can_declare_at`, call for call.
         - *What the search holds.* (1) `isAllUseAfter`'s `new HashSet<>(usePlaces)` of
           `mergedUsage.getAssigns()` and of `getUses()` (`dedupe_use_places`: first of each
           `UsePlace.equals` class, in list order), each use place paired with its forest node.
           (2) `ChainForest`: the parent chains `r, r.getParent(), ..., root` of the regions of
           every use place in both lists. They are walked once each, and a walk stops when it
           reaches a region an earlier walk added. The resulting forest gets children in CSR form
           and one iterative DFS per root, which assigns `tin` (preorder), `last` (greatest
           preorder in the subtree) and `root` (the region whose `getParent()` is null). The size
           is the union of those chains, not the body's region count.
         - *Why it is exact.* Every chain in the forest is complete up to its root, and chains
           are disjoint below their join points. So for a use-place region `r` (node `b`), "`a`
           is on `r`'s chain, `r` included" is "`a` is in the forest and `tin[a] <= tin[b] <=
           last[a]`". A region not in the forest is on no use-place chain. That is exactly the set
           of `container` for which Java's walk `while (container != parent)` (after its
           `container == region` check) ends true. When the walk does not end true, it reaches
           the null parent at `root[b]`, and Java then returns
           `isRegionContainsExcHandlerRegion(container, root)` if the root has `EXC_HANDLER`, else
           false. `ChainForest::contains` returns the same: the interval test, else the unchanged
           exc-handler search on the same root, else false. The walk's other reads are
           `getParent()` and the root's attribute test, and none of them has a side effect.
           `new` returns `None` when a walk reads a freed region (`try_get`) or comes back to a
           region of its own walk (a parent cycle). In those cases Java's walks would panic or
           might not end, so Java's code runs instead. A chain start that is not in the forest
           cannot occur: every `p.region` of both lists is a start.
         - *Equivalence of `isAllUseAfter`.* Java's `removeIf` loop with its early `return true`
           returns `blockFound && ∀ p ∈ toCheck ∃ i ≥ k: isContainerContainsUsePlace(sub_i, p)`.
           Removal order is not observable. The set is empty at some `i` iff every element was
           removed at some index `≥ k`, and an empty `toCheck` with the block found is true at
           index `k`, as in Java. `DeclareSearch::is_all_use_after` evaluates that formula `p` by
           `p` in list order. For each `p` it tries `sub_k, sub_{k+1}, ...` with
           `isContainerContainsUsePlace` (block identity, then `contains` for a region sub-block)
           until one contains `p`. It returns false at the first `p` that none contains. Every
           pair it evaluates is one Java evaluates too: Java tests each `p` against `sub_k`
           onward until it is removed, and against all of them when it is never removed. The
           calls are pure reads, so the answer is the same and there are no side effects to
           compare. Java's own pair order follows `HashSet` order, which is identity-hash order
           and not deterministic, so no output can depend on it. `canDeclareAt`'s `LoopRegion`
           check walks the raw `getAssigns()` list in order with the same early `return false`,
           and only the containment test inside it changed.
         - *Equivalence of the hoisted sets.* Both lists and the `UsePlace.equals` key (region
           identity plus `BlockNode.cid` / `InsnContainer` identity) are fixed while the candidate
           loop runs, so building the two sets once is loop-invariant code motion. `DECLARE_VAR`,
           `setDeclared` and `DeclareVariablesAttr` still come only from the unchanged
           `checkDeclareAtAssign(var)` and `declareVarInRegion`, in the same order.
         - *Not a cache (21c).* `DeclareSearch` is scratch data of one algorithm run, the candidate
           search of one `checkDeclareAtAssign(list, mergedUsage)` call. It is built eagerly
           before the first query, no query ever fills it, and it is dropped before the call's
           first write. Its data is derived from the region arena, but it cannot be stale:
           `ChainForest<'a>` holds `&'a Arena<RegionId, AbstractRegion>`, so the borrow checker
           rejects any `&mut Ctx` use, and hence any region or parent change, while it is alive.
           The same argument is accepted for `NameGen`'s borrowed outer (21c W8). It is the same
           kind of structure as `TypeSearch`'s compiled constraints (21c), and as Java's own
           per-call `HashSet`.
         - *Review (first design replaced).* The first version (`region_utils::RegionForest`)
           numbered the parent links of the whole body once in `ProcessVariables::visit`. It kept
           that numbering across the whole `declareVar` loop, including the `&mut Ctx` writes of
           `checkDeclareAtAssign(var)` and `declareVarInRegion`. The review pointed out that this
           is a snapshot of a live field (`AbstractRegion.parent`). Only a comment kept it valid,
           and `set_parent` did not maintain it, which is a cache under 21c ("snapshots of state
           that is still reachable"; "if unsure, it is one"). It was deleted. A design without
           any derived structure was tried first: one parent walk per use place per call, with a
           per-call map of `after`'s first indices. It was byte-identical, but connectbot-1.11.1
           took 46.7 s / 42.8 s user (65% of samples in that walk; the else-if chains are deep),
           against 19.2 s with the forest. Keeping the numbering inside the region arena,
           updated in `set_parent` and at creation, was rejected. Parents change in many places
           (`updateParent`, try/catch and synchronized wrapping, `SwitchOverStringVisitor`), and
           moving a subtree would renumber all of it. The per-search forest above has the
           first design's query cost, and its lifetime is bounded by a borrow.
         - *Tests.* `process_variables::h2_tests`: 1,500 random bodies, each with 1–50 regions.
           The bodies mix `Region` and `LoopRegion`, roots with and without `EXC_HANDLER`, and
           `ELSE_IF_CHAIN` flags. Sub-block lists hold repeated blocks and later regions that need
           not be children, and some blocks share a `cid`. Per body, 60 random use-place lists
           with duplicates each get one `DeclareSearch`, and 480 `isAllUseAfter` (assigns and
           uses) and `canDeclareAt` calls are compared with Java's functions (> 500k
           comparisons, > 20k true answers). `parent_cycle_takes_java_loop` checks that a parent
           cycle on a use-place chain makes `DeclareSearch::new` return `None`, and that a list
           off the cycle answers as Java. Two mutations make the first test fail: the
           `EXC_HANDLER` branch answering false, and a strict `tin` comparison (which drops "`b`
           included").
         - *Output.* `diff -r` against `target/tmp/golden/<N>` is empty at `-j 1`, with the
           baseline exit code (0 for mini, 3 for the rest), on all 14 corpus APKs and WhatsApp.
           Log: `artifacts/hot/h2b/verify.txt`. The first design's runs (also identical: all 14
           corpus APKs, WhatsApp, Airbnb ×3) are in `artifacts/hot/h2/verify.txt`, and the
           walk-only attempt's are in `artifacts/hot/h2b/verify-chainwalk-attempt.txt`.
         - *Time* (`-j 1`, wall / user s, release; binary `artifacts/hot/jadx-rs-h2` = H1 + H2;
           `artifacts/hot/h2/timings.txt`):

           | APK | baseline | H1 | H1 + H2 | H2 change vs H1 |
           |---|---|---|---|---|
           | whatsapp (1 run) | 15:07.8 / 892.1 | 9:20.5 / 548.4 | **5:34.6 / 323.2** | **−225 s user (−41%)** |
           | airbnb (min of 3) | 5:57.8 / 346.0 | 5:58.8 / 346.2 | **5:22.1 / 311.1** | **−35 s user (−10%)** |
           | connectbot-1.11.1 (1 run) | 2:43.3 / 159.3 | 2:42.5 / 157.9 | **0:19.2 / 15.5** | **−142 s user (−90%)** |
           | AuroraStore-4.8.1 (min of 3) | 13.65 / 13.05 | 13.94 / 13.01 | 13.42 / 12.81 | −0.2 s (noise level) |
           | antennapod-3.12.3 (min of 3) | 9.22 / 8.86 | 9.44 / 8.87 | 9.17 / 8.84 | noise |
           | oreo-a11y (min of 3) | 3.27 / 3.16 | 3.31 / 3.18 | 3.26 / 3.15 | noise |

           For the three small APKs, the baseline column is the same binary rerun in this round,
           interleaved with the H2 runs. Max RSS is unchanged: WhatsApp 4,822,836 KB, Airbnb
           5,085,188 KB, connectbot-1.11.1 2,948,332 KB. The forest is 3 × `u32` per region,
           plus the CSR arrays while it is built. All three APKs gained more than planned
           (WhatsApp ~180 s, Airbnb ~30 s, connectbot-1.11.1 ~130 s): the first-failure exit
           also cuts the `HashSet` work and the walks on false answers. WhatsApp is now 36% of
           its baseline user time.
         - *Time, landed (second) design* (`-j 1`; binary `artifacts/hot/jadx-rs-h2b` = H1 + H2
           per-search forest; `artifacts/hot/h2b/timings.txt`). The table above measured the
           first design. The landed one matches it within noise: WhatsApp 5:40.1 / 326.1 (1 run,
           +3 s user against the first design), Airbnb 5:23.1 / 310.9 (1 run), connectbot-1.11.1
           0:19.3 / 15.6, and min of 3 for AuroraStore-4.8.1 13.35 / 12.72, antennapod-3.12.3
           9.14 / 8.80 and oreo-a11y 3.28 / 3.18. Max RSS: WhatsApp 4,841,504 KB, Airbnb
           5,057,680 KB, connectbot-1.11.1 2,962,816 KB.
       - **H3 landed.** All three sites. Site (3) uses a different design from d: one reach set
         per try block for the whole `exploreTryPath` run, not per `getBottomBlock` call, and no
         size threshold. New in `block_utils`:
         - `AnyReach` (non-clean `CleanReach`);
         - `CleanPathToAny` (multi-target);
         - `get_bottom_block_list_with_reaches`;
         - a shared `build_reach` / `reach_answer`, which `CleanReach` now uses too.

         New elsewhere:
         - `region_utils::has_path_through_block_reach`;
         - `try_catch_block_attr::ExploreScratch`.

         `CleanReach` and the two new reach types now carry a lifetime `'a` taken from
         `new(cx: &'a Ctx)`. While one is alive, the borrow checker rejects any `&mut Ctx` use,
         and so any CFG change. This is the same argument as H2's `ChainForest`. H1's call site
         compiles unchanged.
         - *(1) `exploreTryPath`, `isPathToAnySearchBlock`.*
           - `getFallthroughTryEdges(edges, ..)` builds one `ExploreScratch` right before its
             `exploreTryPath(.., sourceBlock, searchBlocks, ..)`. The whole recursion of that run
             gets the same scratch.
           - Every nested `getFallthroughTryEdges(nestedTry, ..)` builds its own scratch, for its
             own `searchBlocks`.
           - The run takes `&Ctx` only, and `searchBlocks` / `getBlocks()` are fixed for the run.
           - `CleanPathToAny::any_path_exists(successor)` returns `Some(any)` or `None`. On
             `None`, Java's `for (searchBlock : searchBlocks)` loop runs unchanged.
         - *When it answers.* `CleanPathToAny::new` checks, once per run, that no call of Java's
           loop can throw:
           - `basic_blocks` is set.
           - Every listed block has `cid` equal to its arena index, so `BlockNode.equals` is
             identity.
           - Every listed block has a non-null `cleanSuccessors` list, and every entry of it is
             listed.
           - Every listed block has a non-negative pos that no other listed block has.
           - Every target has non-null doms and `cid` equal to its arena index.
           - Each query also checks that `successor` is listed.
           The checks cost O(blocks + clean edges) per run, plus one `or` per target.
         - *Why the answer is the same.* The listed set is closed under clean successors, so
           `R(successor)` (H1) contains only listed blocks. By H1's argument, each Java call
           `isPathExists(successor, t)` then returns `successor == t || exists s in R: s == t ||
           doms(t)[pos(s)]`, and none of them throws. The pre-check
           `cleanSuccessors.contains(t)` adds only `t == successor` or `t in R`. The loop's value
           is the OR of these over T:
           `successor in T || exists s in R: s in T || pos(s) in U`, with `U` the union of the
           targets' doms. `EmptyBitSet` doms answer `get` with false, so they add nothing.
           - Java's `break` at the first true and the `HashSet` order do not matter. No call
             throws or has an effect, so only the value is observable.
           - The new traversal walks `R` iteratively and stops at the first block in `T` or `U`.
             Its `visited` set is keyed by identity, which is the same as by pos here, because
             pos values are unique among listed blocks.
         - *(3) `getBottomBlock(allBlocksWithCurrent)` in the same run.* The list is
           `getBlocks()` plus `successor`.
           - `ExploreScratch` holds one `AnyReach` per `getBlocks()` entry, in list order. It is
             built with the scratch, so each try block is traversed once per run, not once per
             exit `successor`.
           - `get_bottom_block_list_with_reaches` runs Java's attempt 1 and attempt 2 loops with
             no change. It differs only in attempt 2: for `from = blocks[i]` it calls
             `reaches[i].is_any_path_exists(candidate)`, and for the last `from` (`successor`) it
             calls `isAnyPathExists(from, candidate)` as Java does.
           - Equivalence is per query, with no argument about the loop.
             `AnyReach::is_any_path_exists` runs Java's three pre-checks first:
             `start == end`, `end.isDominator(start)` (with its NPE / IOOBE), and
             `getSuccessors().contains(end)`. Only after them does it give the reach answer.
           - The reach answer falls back to the DFS exactly where `CleanReach` does: a negative
             or duplicate pos in `R`, or null / `EmptyBitSet` doms of `end`. A non-clean
             successor list is never null.
           - So every call has the value, exception and (lack of) effect of the call it
             replaces, and the loops make the same calls in the same order.
           - The threshold of d is not needed. Building the reaches eagerly costs `|getBlocks()|`
             traversals per run. A run has at least one exit in practice, and Java's attempt 2
             already pays about one traversal per candidate on every exit. The small APKs show no
             cost (below).
         - *(2) `wrapBlocks`.*
           - `region_utils::has_path_through_block_reach(reach, cont)` is
             `hasPathThroughBlock(reach.start(), cont)` with no change except the leaf
             `isPathExists(block, (BlockNode) cont)`, which goes to `CleanReach::is_path_exists`.
             That call is exact per query, by H1.
           - So that the reach lives only under a shared borrow, the loop is split into two
             phases:
             1. Under `&Ctx`, Java's tests (`hasPathThroughBlock`, then `isHandlerPath`) run in
                Java's order and collect the containers Java adds.
             2. `Region::add` runs on them, in the same order.
           - The order change is safe because no test reads anything an add writes. The tests
             read sub-block lists, blocks, the CFG and `tb`'s handlers. The adds write
             `cont.parent` (`updateParent`) and append to the fresh `tryRegion`, which is not a
             descendant of any container.
           - If a test throws at `cont_j`, phase 1 runs inside `catch_unwind`. The adds Java made
             for `cont_<j` are made, and then the original payload continues with
             `resume_unwind`. So the region state and the exception are Java's.
           - The panic hook ran once, at the throw, as before. It only decides whether to print
             to stderr. `JavaTryDepth` is untouched, because this is a plain `catch_unwind`, not
             a `java_try`.
         - *Not a cache (21c).* Every structure here is scratch of one algorithm run. Each is
           built eagerly before the run's first query, never filled by a query, and dropped at
           the end of the run. Each borrows `cx` immutably for its whole life.
         - *Tests* (`block_utils::clean_reach_tests`, on the H1 random-CFG generator). The
           generator now also sets `basic_blocks` (sometimes missing a block, listing one twice,
           or null) and builds up to 8 regions over blocks and earlier regions.
           - `any_reach_matches_dfs_*`: every pair against `is_any_path_exists`, with no defects
             and with every defect. Answers or panic messages are compared. Null doms and
             negative pos must throw.
           - `path_to_any_matches_java_loop`: random target subsets in random order. Every
             `Some` must equal the Java loop, and that loop must not have thrown. Over 50k
             queries are answered and over 1k declined.
           - `bottom_block_with_reaches_matches_java`: random lists with duplicates, with reaches
             for a random prefix, against `get_bottom_block_list`, including the panics.
           - `path_through_block_reach_matches_java`: every (start, block or region container),
             including the panics.
           - A mutation that drops the `U` test in `CleanPathToAny` makes
             `path_to_any_matches_java_loop` fail.
         - *Output.* At `-j 1`, `diff -r` against `target/tmp/golden/<N>` is empty for all 14
           corpus APKs, WhatsApp, Airbnb (3 runs) and Duolingo. Exit codes match the goldens (0
           for mini, 3 for the rest). oreo-a11y, AuroraStore-4.8.1 and antennapod-3.12.3 ran 3
           times each. The log is `artifacts/hot/h3/verify.txt`.
         - *Time* (`-j 1`, wall / user s, release; binary `artifacts/hot/jadx-rs-h3` = H1 + H2b +
           H3; `artifacts/hot/h3/timings.txt`):

           | APK | baseline | H1 + H2b | H1 + H2b + H3 | H3 change |
           |---|---|---|---|---|
           | whatsapp (1 run) | 15:07.8 / 892.1 | 5:40.1 / 326.1 | **3:58.3 / 226.8** | **−99 s user (−30%)** |
           | airbnb (min of 3) | 5:57.8 / 346.0 | 5:23.1 / 310.9 | **4:25.5 / 253.0** | **−58 s user (−19%)** |
           | duolingo (1 run) | 2:03.9 / 115.5 | (H1) 2:01.5 / 113.1 | 1:55.2 / 106.7 | −6 s user |
           | connectbot-1.11.1 (1 run) | 2:43.3 / 159.3 | 0:19.3 / 15.6 | 0:17.7 / 15.1 | −0.5 s |
           | AuroraStore-4.8.1 (min of 3) | 13.42 / 12.92 | 13.17 / 12.64 | 13.08 / 12.54 | −0.1 s (noise level) |
           | antennapod-3.12.3 (min of 3) | 9.14 / 8.76 | 9.13 / 8.75 | 9.08 / 8.73 | noise |
           | oreo-a11y (min of 3) | 3.28 / 3.16 | 3.27 / 3.16 | 3.28 / 3.16 | noise |

           - The three small APKs ran interleaved: baseline, H2b and H3 binaries in turn, 3
             rounds.
           - Max RSS is unchanged: WhatsApp 4,823,376 KB, Airbnb 5,055,988 KB.
           - WhatsApp gained more than planned (~70 s). The plan counted only the
             `searchBlocks` loop, but the per-run try-block reaches also remove the
             `getBottomBlock` DFSs, which were 4.4% of baseline samples.
           - Airbnb gained more than planned (~25 s) for the same reason (`swd0` /
             `rwd0.<clinit>` and the try-edge queries).
           - WhatsApp is now 25% of its baseline user time, and Airbnb 73%. Airbnb's next item
             is H4 (EnumVisitor).
       - **H4 landed** as planned in d. `search_field_put_insn` reads `enumFieldNode`'s
         `fieldInfo` once, then calls `sput_targets_field(root, enum_field_info, f)` for each
         SPUT. That function is `FieldInfo::java_equals(root, enum_field_info, f)`. The
         `index_as_field_info` cast and the loop order are unchanged.
         - *Why the answer is the same.* Write `~` for `FieldInfo.equals`. Java's test is
           `Objects.equals(cls.searchField(f), E)`. `FieldNode.equals` compares `fieldInfo`, so
           the test is "the first `F` in `cls.fields` with `F.info ~ f` exists and
           `F.info ~ E.info`".
           - `~` is an equivalence relation. It is identity, or else equal `name` (`String`),
             equal `type` and `ClassInfo.equals` of `declClass`. `ClassInfo.equals` is identity
             or `type` equality. `ArgType.equals` is identity, or else equal hash, the same
             concrete class and `internalEquals`. Every `internalEquals` compares only fields
             with equality (strings, `PrimitiveType`, `WildcardBound`, nested `ArgType`s and
             lists of them), so each is an equivalence relation. Equal hash and the same class
             are equivalences too, and their conjunction is one. The identity shortcuts change
             nothing, because the structural test is reflexive. The class check comes before
             `internalEquals`, so mixed pairs such as `ObjectType` against `GenericObject` are
             false in both directions and never reach the `ClassCastException` branch.
           - Old true means `F ~ f` and `F ~ E`, which gives `E ~ f`.
           - New true means `E ~ f`. `E` is in `cls.fields`: the only caller,
             `processEnumFieldByField`, got it from `cls.searchField` on the same list just
             before, and nothing in between removes fields. So the scan stops at some `F ~ f`
             (at `E` at the latest), and `F ~ f ~ E` gives `F ~ E`.
           - `searchField` and `equals` are pure and cannot throw on these inputs (a typed
             non-null `FieldInfoId`). The same SPUT is returned and nothing else changes.
           - In this port every `FieldInfo` is interned on (name, type, declClass type), which
             are exactly the fields `~` reads. So `~` is in fact `FieldInfoId` equality. The
             argument above does not depend on that.
         - *Not a cache (21c).* No new structure. One field read per call, then one compare per
           SPUT.
         - *Tests.* `enum_visitor::tests::sput_targets_field_matches_search_field_form` builds a
           class with duplicate field infos. The infos cover the same names with `ObjectType`,
           two `GenericObject`s, `GenericType`, an array, `int` and the class type, and two
           declaring classes. It then compares a direct port of Java's form with the new one for
           every field `E` of the class against every queried info, including infos no field
           has.
         - *Corpus check.* A temporary build (`artifacts/hot/jadx-rs-h4verify`) computed both
           forms for every SPUT and aborted on a mismatch. On all 14 corpus APKs, Airbnb and
           Duolingo at `-j 1` there was no mismatch, and `diff -r` against the goldens was empty
           (`artifacts/hot/h4/verifybuild.txt`). The check was removed before the timed build.
         - *Output.* At `-j 1`, `diff -r` against `target/tmp/golden/<N>` is empty for WhatsApp,
           Airbnb (3 runs), oreo-a11y, AuroraStore-4.8.1 and antennapod-3.12.3 (each 3 runs).
           Exit codes match the goldens. The log is `artifacts/hot/h4/verify.txt`.
         - *Time* (`-j 1`, wall / user s, release; binary `artifacts/hot/jadx-rs-h4` = H1 + H2b +
           H3 + H4; `artifacts/hot/h4/timings.txt`):

           | APK | baseline | H1 + H2b + H3 | H1 + H2b + H3 + H4 | H4 change |
           |---|---|---|---|---|
           | airbnb (min of 3) | 5:57.8 / 346.0 | 4:25.5 / 253.0 | **3:17.2 / 185.2** | **−68 s user (−27%)** |
           | whatsapp (1 run) | 15:07.8 / 892.1 | 3:58.3 / 226.8 | 3:56.3 / 224.0 | −3 s (noise level) |
           | AuroraStore-4.8.1 (min of 3) | 13.36 / 12.84 | 13.03 / 12.55 | 13.07 / 12.56 | noise |
           | antennapod-3.12.3 (min of 3) | 9.11 / 8.75 | 9.07 / 8.74 | 9.09 / 8.75 | noise |
           | oreo-a11y (min of 3) | 3.28 / 3.18 | 3.25 / 3.13 | 3.27 / 3.17 | noise |

           - The three small APKs ran interleaved: baseline, H3 and H4 binaries in turn, 3 rounds.
           - Max RSS is unchanged: Airbnb 5,059,708 KB, WhatsApp 4,854,152 KB.
           - The Airbnb saving matches the plan (~65 s). Airbnb is now 54% of its baseline user
             time, and WhatsApp 25%.
           - DoorDash has still not been measured after H1–H4.
30. **Speed and memory round (wf/perf, measure + implement).** The owner's goal: lower CPU time and
    memory with the rules of 21, 22, 24 and 29 unchanged: byte-identical output, no caches or memo
    tables, no parallel or nondeterministic class processing. Inputs: `artifacts/perf/baseline.md`
    (numbers already on record, not re-measured), three design studies
    (`artifacts/perf/design-{algo,constant,memory}.md`, ids A*, K*, M-*), one measure stage, then
    this implement stage.
    a. *Toolchain.* `artifacts/perf/jadx-rs-main` and every binary of this round are built by
       Fedora's `/usr/bin/cargo` (rustc 1.99.0, LLVM 22.1.8): systemd units only have `/usr/bin`
       on PATH. The rustup toolchain is rustc 1.99.1 with LLVM 23.1.1. A/B binaries must come
       from the same rustc, and a PGO profile must be merged by an `llvm-profdata` with the same
       LLVM major version as rustc.
    b. *Measurements* (`artifacts/perf/{pgo,memory,profile}/`; temporary instrumentation reverted):
       - PGO: about -9 to -10% wall and user on three apps outside the training set (d). RSS
         unchanged, output identical. `target-cpu=native` is within noise (-0.8% to +1.1% user).
       - Uber Eats heap vs RSS (`memory/ubereats-mimalloc.md`). The allocator is mimalloc v3.3.2.
         In-use peak is 5.9 GiB against 6.27 GiB peak RSS, so slack is at most about 0.4 GiB
         (6%). `MIMALLOC_PURGE_DELAY=0` saves 46 MB (-0.7%) for +5.8% wall and +69% sys. The RSS
         is live data. Huge allocations (big Vecs) total 22.4 GiB over the run with a 2.2 GiB
         peak; their growth and spare capacity is the one allocator-side lead left.
       - IfRegion restarts (`profile/ifregion-counters.md`). WhatsApp `X.HQ4.A06`:
         RemoveRedundantElse takes 22.70 s, with 1,692 restarts and 483 M region pops. Airbnb:
         12.3-15.0 s, 372 k restarts, 537 M pops, 405 M of them in 5 methods with 2^k-1 restart
         counts. `insnsCount` takes 0.18 s (WhatsApp class) and 0.57 s (all of Airbnb, 0.3%).
         TernaryMod takes 5.8 s on Airbnb with the same restart scheme; its restarts are not
         counted yet.
       - CPU profiles of DoorDash and Uber Eats (`profile/profile-summary.md`, 29 b sampler; its
         frame-walk bound `bp + 16 <= hi` could wrap to 0 and is now `bp <= hi - 16`).
         DoorDash: FixTypes 12.9% (multi-variable search; `compare_objects_no_pre_check` 5.0%,
         `HashMap<JStr,ClspClassId>::find` 2.3% self), UsageInfo 6.9%, TypeInference 6.8%,
         MarkFinally 5.9%, IfRegion 4.2%, mimalloc 12.6% self, `Ctx::body` 6.9%. Uber Eats:
         UsageInfo 10.2%, TypeInference 8.9%, FixTypes 6.9%, BlockProcessor 5.6%, RenameVisitor
         `check_names` 2.5%, load 16.8%, mimalloc 13.6%.
    c. *Items implemented* (one change each; module tests added where the design asked):
       - **A3 = K1 = M-A, resource names shared.** Java `BinaryXMLParser` holds
         `resNames = constStorage.getResourcesNames()`, a reference, and passes the same object to
         every `new ValuesParser(strings, resNames)`. The port deep-copied the map in
         `BinaryXMLParser::new` and again for each XML file's string pool. Now
         `ConstStorage.resources_names`, `BinaryXMLParser.res_names` and `ValuesParser.res_map`
         are `Arc<HashMap<i32, JStr>>` handles to one map. `set_resources_names` wraps the new
         map (Java replaces the reference), and the callers that build a fresh map
         (`ResourceStorage.getResourcesNames()`) wrap it once. The map is never mutated after it
         is set. The string pool was already cheap: its `ByteBuffer` is an `Arc` slice.
       - **K3 + A4, one `nameMap` lookup per type.** The tail of
         `TypeCompare.compareObjectsNoPreCheck` (`isInstanceOf` both ways, then `isClsKnown` of
         both) made up to 6 name lookups of 2 names. It now looks each object type up once
         (`ClspGraph::lookup_cls`). It evaluates the same tests in Java's order on the results
         (`is_implements_looked_up` is `is_implements` with the lookups supplied), including
         both `equals` checks. The second name is looked up eagerly where Java can skip it
         (`isImplements` with no first class, `!isClsKnown(first) ||`); that is a pure read of
         `nameMap`, always set in this phase, so nothing observable changes. `clsp_graph` tests
         compare `is_implements_looked_up` / `is_known` with `is_implements` / `is_cls_known`
         on every name pair, unresolved parents and a shadowed class included. The lookup passes Java's own stored hash for an `ObjectType`
         (`ArgType::object_name_java_hash`: Java sets `ObjectType.hash = objName.hashCode()`,
         objName is final; `debug_assert` against the computed value) through
         `HashMap::get_with_java_hash` (same bucket, same equality). `JStr::java_hash` runs
         4 units per step, the same polynomial in Z/2^32. Tests:
         `jstr::tests::java_hash_unrolled_equals_sequential` (pseudo-random UTF-16, lengths
         0-200, surrogates included) and `util::tests::get_with_java_hash_equals_get`.
       - **K7, borrowed class key.** `ConstStorage.getConstField` walked the superclass chain
         building a `ClassNodeKey` (an `ArgType` clone) per class. `ClassNodeKey: Borrow<ArgType>`
         (its equality and hash are its type's), so the walk looks up `&ArgType`.
       - **K5, `JStr::from(&str)` / `From<String>` in one exact allocation.** ASCII goes through
         `bytes().map(u16::from)` (TrustedLen, one exact `Arc<[u16]>`). Other text counts the
         UTF-16 units and fills a zeroed `Arc` slice. Same units. Test
         `jstr::tests::from_str_same_units_as_encode_utf16` checks the units only; the one
         allocation rests on `Arc<[T]>: FromIterator` specializing `TrustedLen` (not tested).
       - **M-B, compact `DexCodeReader`.** It held a `Shared<SectionReader>` (a second heap
         object per method with code, kept in `MethodNode.code_reader` for the whole run). It is
         now `{ dex_reader, offset, mth_id }`, 16 B (`const` assert). A `SectionReader` is fully
         determined by its dex reader and offset (`copy()` rebuilds it from exactly these), apart
         from the buffer position. Every accessor positions the reader before its first read
         (`pos(0)`, `pos(6)`, `pos(8)`, `pos(12)`, `absPos` and `pos(triesOffset)` /
         `pos(offset)` in `getTries`), so each call builds the reader Java's `in` is at that point
         and keeps it for the call. `visitInstructions` builds one `Shared<SectionReader>` for the
         visit and hands it to `DexInsnData` as `code_in`: Java decodes through
         `insn.getCodeData().in`, the same reader the loop advances. `getCodeOffset` returns
         `offset`.
         Effects beyond memory: (1) on a dex whose `code_off` is past the buffer, the throw
         ("newPosition > limit") moves from the port-only `copy()` in `DexClassData.readMethods`
         (main) to `MethodNode`'s `getUnitsCount()`, where Java throws it. Output on such
         corrupt inputs can differ from main; that is expected (closer to Java). (2) A Java
         consumer that called `getCodeData().getRegistersCount()` etc. during the visit would
         move the shared `in` and break the loop; the port's accessors use their own reader. No
         consumer does this (comment on `DexInsnData::get_code_data`). (3) Each accessor call
         builds a `SectionReader` (two `Arc` clones and drops) instead of borrowing a stored
         one; this per-call CPU cost was not timed separately (g times all items together).
       - **PGO (K2).** The measure stage met the bar (>= 3% user, identical output), so
         `tools/pgo-build.sh` is the reproducible recipe (d). The default cargo profile is
         unchanged.
    d. *PGO recipe.* `tools/pgo-build.sh APK...`:
       - instrumented build in `target/pgo-gen`;
       - `-j 1` training runs whose profiles are named `jadx-*.profraw`, so the `default_*.profraw`
         of instrumented build scripts are left out of the merge;
       - `llvm-profdata merge`;
       - `-Cprofile-use` build in `target/pgo-use`.

       It refuses an `llvm-profdata` whose LLVM major version differs from rustc's (`CARGO=` /
       `PROFDATA=` select the toolchain). Measured (`artifacts/perf/pgo/result.md`, interleaved,
       min of 2; trained on candycrush, vlc-3.7.2, antennapod-3.12.3):

       | APK | main wall / user s | PGO wall / user s | user |
       |---|---|---|---|
       | duolingo | 1:54.64 / 106.85 | 1:44.01 / 95.89 | -10.3% |
       | doordash | 3:58.78 / 224.47 | 3:36.43 / 202.77 | -9.7% |
       | connectbot-1.11.1 | 17.20 / 15.02 | 15.69 / 13.28 | -11.6% |

       `diff -r` is empty for duolingo and candycrush. The build takes about 5 min against 80 s.
    e. *Skipped.*
       - **A1** (bounded `insnsCount`). The counters (b) put all `insnsCount` time at 0.18 s on
         the WhatsApp class and 0.57 s (0.3%) on Airbnb. RemoveRedundantElse never calls it in
         `X.HQ4.A06`. The 46-52 s once attributed to it is A2's restart cost. No measurable gain.
       - **K4** (`FieldInfo.equals` as ID equality). It is not provable for every construction
         path. `equals` compares `type` with `ArgType.equals`, and for a `GenericType` that
         includes `extendTypes`, a mutable cell (`set_extend_types`) on a shared `ArgType`. Two
         FieldInfos interned under different keys can become `equals` later, so ID equality
         would differ from Java. Field types from dex descriptors are never `GenericType`, but
         `field_info::from` takes any `ArgType` (e.g. the type-variable field in
         `type_bound_to_string_test`).
    f. *Not implemented this round (what the measurements say).*
       - **A2** (resume RemoveRedundantElse instead of restarting). It passes its gate: about 10%
         of WhatsApp user time and 7-8% of Airbnb's (b). It is the largest single algorithmic
         lever left. TernaryMod (5.8 s on Airbnb) uses the same scheme; count its restarts first.
       - **K6** (move the body into `Ctx`). `Ctx::body` is 6.6-6.9% self on DoorDash and Uber
         Eats. It needs a 21c review first.
       - **M-C** (drop K3 bodies). Not measured this round; 27 g's estimate stands.
       - **M-D** (lifetime-segregated heaps). Step 0 is negative: allocator slack is at most
         about 0.4 GiB and purging does not remove it. Dropped. Purge tuning stays rejected
         (25 d).
       - **M-E** (compact HashMap) and **M-F** (compact strings). RSS is live data (b), so these
         live-data reductions are where memory gains remain. Both are still unmeasured.
       - **A5** (dense `ConstStorage.classes`). K7 removed the per-step clone. `ClassInfoId`
         keying needs an interning proof (non-interned `from_name_without_cache` infos).
    g. *Results* (binary `artifacts/perf/jadx-rs-r1` = c without PGO; `artifacts/perf/r1/`).
       - Identity at `-j 1`: `diff -r` against `artifacts/perf/golden` is empty for duolingo
         (97,253 files) and candycrush (37,554). Exit codes are the same (3).
       - `cargo check --workspace --tests` is clean, and `cargo test --workspace` passes 599
         tests with 0 failures.
       - Interleaved, min of 2, `-j 1` (`r1/ab.tsv`):

       | APK | main wall / user s / RSS KB | r1 wall / user s / RSS KB | wall | user | RSS |
       |---|---|---|---|---|---|
       | duolingo | 1:55.55 / 107.27 / 3,125,584 | 1:48.91 / 100.95 / 3,076,436 | -5.7% | **-5.9%** | -1.6% |
       | airbnb | 3:18.67 / 187.92 / 5,050,544 | 3:12.07 / 180.59 / 5,025,008 | -3.3% | **-3.9%** | -0.5% |

       This is before PGO; d is a separate, additive build-level saving. The items were not
       timed one by one. By the profiles, A3's map copies were about 2.5% of duolingo's samples
       (1.0-1.2% on DoorDash and Uber Eats), and the name lookups K3/A4 target were 1.9-2.3%. The
       RSS drop fits M-B, one heap object less per method with code.
    h. *Final* (binary `artifacts/perf/jadx-rs-final` = c plus the review fixes below, Fedora
       toolchain as in a, no PGO; `artifacts/perf/final/scoreboard.md`).
       - Review fixes: `tools/pgo-build.sh` died silently under `set -euo pipefail` when no
         sysroot `llvm-profdata` existed (the `ls` in the substitution failed), so its error
         message never printed; now `|| true`, and it prints the chosen cargo, rustc, LLVM and
         `llvm-profdata` first. Notes added to K3, K5 and M-B above; `clsp_graph` test for the
         looked-up `isImplements`; the K5 test renamed to what it checks. Not changed: the
         `ObjectType` stored-hash invariant (`from_data` and `ObjectType` are private to
         `arg_type.rs`, line 239 is the one constructor of that kind, and the `debug_assert`
         runs in every test build).
       - `cargo test --workspace`: 599 passed, 0 failed. Bridge: 1018 tests, 1011 pass->pass,
         7 fail->fail, 0 regressions; unit-test ports 211, java-input 51.
       - Identity at `-j 1`: all 14 corpus APKs give the same normalize.py list and udiff as
         `artifacts/opts/final`. `diff -r` of jadx-rs-main against jadx-rs-final is empty for
         duolingo, reddit, spotify, airbnb, doordash, ubereats and whatsapp. Peak RSS 6.46 GB.
       - Main vs final (corpus: interleaved, min of 3; Play: one run each):

       | APK | main wall / user s / RSS KB | final wall / user s / RSS KB | wall | user | RSS |
       |---|---|---|---|---|---|
       | AuroraStore-4.8.1 | 13.16 / 12.64 / 623,560 | 12.96 / 12.44 / 613,736 | -1.5% | -1.6% | -1.6% |
       | vlc-3.7.2 | 34.21 / 33.10 / 1,209,952 | 32.77 / 31.69 / 1,180,380 | -4.2% | -4.3% | -2.4% |
       | candycrush | 37.49 / 35.49 / 1,491,784 | 36.94 / 34.94 / 1,487,180 | -1.5% | -1.5% | -0.3% |
       | connectbot-1.11.1 | 16.97 / 14.99 / 2,977,432 | 16.06 / 14.17 / 2,968,540 | -5.4% | -5.5% | -0.3% |
       | duolingo | 1:56.14 / 108.49 / 3,133,936 | 1:47.55 / 100.07 / 3,078,588 | -7.4% | -7.8% | -1.8% |
       | reddit | 2:19.09 / 130.55 / 4,109,352 | 2:14.92 / 126.22 / 4,055,156 | -3.0% | -3.3% | -1.3% |
       | spotify | 2:09.00 / 120.94 / 4,241,284 | 2:05.44 / 117.00 / 4,157,156 | -2.8% | -3.3% | -2.0% |
       | airbnb | 3:15.93 / 184.45 / 5,075,232 | 3:12.20 / 180.97 / 5,048,072 | -1.9% | -1.9% | -0.5% |
       | doordash | 4:01.42 / 226.79 / 6,154,548 | 3:50.54 / 215.31 / 5,992,352 | -4.5% | -5.1% | -2.6% |
       | ubereats | 3:22.24 / 186.58 / 6,598,528 | 3:13.43 / 176.86 / 6,460,256 | -4.4% | -5.2% | -2.1% |
       | whatsapp | 3:56.46 / 225.32 / 4,868,564 | 3:48.19 / 217.15 / 4,790,156 | -3.5% | -3.6% | -1.6% |

       PGO (d) is an extra, separate opt-in build on top of these numbers.
31. **Deep round 1: memory + CPU structural fixes (wf/deep).** The rules of 21, 22, 24, 29 and 30
    still apply: output byte-identical to main (efeb186), no caches or memo tables, nothing
    app-specific, no parallel or nondeterministic class processing. Evidence (not re-measured):
    `artifacts/deep/{ranked.md,memory/,cpu/,audit/}`. Binary of part a: `artifacts/deep/jadx-rs-m`
    (Fedora rustc 1.99.0 as in 30 a, no PGO); run logs and `time -v` files: `artifacts/deep/m-runs/`.
    a) *Memory.* Items in the order they were done. Each change is marked `PORTING.md 31 a <id>`
       in the code.
       - **M1: free the CodeVars of units whose bodies were all dropped.** The K2 drop
         (`drop_completed_bodies`, 27 d) removes bodies without `MethodNode.unload`, so
         `Unit::reset_code_vars_if_no_body` (23 M3) never ran for them. `Unit::sweep` then
         returned early ("no loaded body") and the unit's CodeVars stayed for the rest of the run
         (Uber Eats: 2.80M orphaned CodeVars at the live peak, 5.41M at the end). The early
         return now calls `reset_code_vars_if_no_body`. Its guards are unchanged: no retired
         (pinned) body and no escaped CodeVar (`InsnTree`) in the unit. IDs continue after the
         dropped generation (`GenArena::reset_keep_ids`), so identity-hash order is unchanged, and
         a stale ID panics. The sweep runs only when no frame of the unit is on the stack
         (`retained_unit`), the same guard as the drop. Java: the GC collects these objects.
         Tests: `process_class::tests::m1_code_vars_freed_when_every_body_dropped` and
         `m1_code_vars_kept_when_body_loaded_or_escaped`.
       - **M2: one copy of a class's code, not three.** For a very large class (connectbot-1.11.1
         `TerminalKt`, 392 MB of Java), codegen held the class-body writer buffer, the header
         writer after the body was appended (through a full temporary `getCodeStr()` copy), and
         the `finish()` copy at the same time. Saving then made a UTF-8 copy, reallocated it to
         add the line separator, and `Files.write` copied it once more to `u8`. Changes:
         - `add(ICodeWriter)` (simple and annotated) appends the source builder directly
           (`JStrBuilder::append_builder`). `SimpleCodeWriter` is the only `ICodeWriter`, and
           its `getCodeStr()` is `buf.toString()`. The annotated path reads `code.buf` at the
           end, where Java does, and keeps the null check up front.
         - `ClassGen.makeClass` drops the `clsBody` handle after the append.
         - `getStringWithoutFirstEmptyLine` compares the prefix on the builder's units and builds
           the result once. Before, it built the whole string and then copied its tail.
         - The save path reserves the separator up front (`io::get_bytes_reserve`).
           `Files.write` writes the `i8` bytes without a `u8` copy.

         The result string is still built once from the header buffer (`Arc<[u16]>` cannot
         adopt a `Vec`). The text is unchanged: the line separator, the first-empty-line strip
         and the trailing `println` separator are all as before. Tests:
         `simple_code_writer::tests::m2_finish_strips_first_empty_line_as_before` (old strip vs
         new for empty, newline-only, leading-newline and `\r\n` texts),
         `m2_add_code_writer_appends_same_text` (plain/annotated combinations; text and
         annotation positions), `jadx_java::java::io::m2_tests::m2_get_bytes_reserve_same_bytes`
         (all charsets, lone and paired surrogates).
       - **M4: chunked root arenas.** `ClassNode`, `MethodNode`, `FieldNode`, `MethodInfo` and
         `FieldInfo` were `Arena`s: one doubling `Vec`, never trimmed (Uber Eats: `MethodNode`
         320 MB allocated for 215 MB used, `MethodInfo` 192/135 MB, about 200 MB in total). They
         are now `ir::ChunkArena`s. Items live in chunks of 4096 that never move. The first
         chunk grows like a `Vec` (small inputs stay small); every later chunk is allocated
         whole, so the slack is under one chunk and growing never copies the arena. IDs are the
         same: dense from 0 in allocation order. An exact reserve from dex header counts was
         rejected. `method_ids` counts references and overlaps across dex files, so it is not
         the number of nodes or infos, and any allocation after an exact reserve would double the
         whole arena again. A trim after load fails the same way, because infos are still
         interned during decompilation. `ClassInfo` (smaller, and the hot `compare_to` key) and
         the other arenas are unchanged. Tests: `ir::arena::chunk_arena_tests::m4_chunk_arena_same_ids_as_arena`
         (IDs, reads, `alloc_with`, `get2_mut` within and across chunks, slack under one chunk
         against `Arena`), `m4_chunk_arena_small_stays_small`.
       - **M5: `AccessInfo` by value.** Before, it was a `Shared<AccessInfoData>` handle: 8 B
         per holder plus a 48 B heap object, 2.37M of them on Uber Eats (108 MB). Now it is the
         8 B data itself; `Option<AccessInfo>` is also 8 B.
         - *Mutation.* Java's `AccessInfo` is immutable: both fields are final and there is no
           setter. `add`, `remove`, `changeVisibility` and `getVisibility` return `this` or a new
           object, and nodes change flags only through `setAccessFlags(new)`. So no copy can
           observe a mutation made through another reference.
         - *Identity.* The class has no `equals`/`hashCode` and is never a map key or an
           identity-hash input. Java observes its identity in one place:
           `FixAccessModifiers.changeVisibility` (`newAccFlags != accessFlags`). That test is now
           Java's own condition for the `return this` branch of `changeVisibility`, the current
           visibility bits equal to the flag (`AccessInfo::change_visibility_returns_this`), so
           it stays exact even for a flag with non-visibility bits.
         - *Removed.* `AccessInfo::ptr_eq` is gone. The ported `AccessInfoTest.changeVisibilityNoOp`
           (`isSameAs`) checks the same branch.
         - *Deviation.* This departs from TYPES.tsv's `identity` equality for this class, and
           the one observation point above replaces it.

         Test: `java_unit::access_info_test::m5_change_visibility_identity_branch` (every
         current/target visibility with other bits; the branch, the new flags, the type and the
         size).
       - **M3: one read of the APK per load, not two copies.** Done as a single read, not a real
         mmap:
         - `FileChannel.map` (APKs of 100 MB or more) now reads the region once, straight into
           the buffer's `Arc<[i8]>` (`nio::new_zeroed_byte_array` + `Arc::get_mut`). Before, it
           read into a `Vec<u8>` and then copied it into the `Arc`.
         - The under-100 MB path of `JadxZipParser.load` reads into that array directly. Before,
           it used a `Box<[i8]>` that `ByteBuffer.wrap` copied.
         - `RandomAccessFile.read(byte[], off, len)` reads into the destination directly, with
           the same single `read` call and count, instead of going through a `len`-byte
           temporary. (This bullet was written before the code: the change itself landed in 31 c,
           so `jadx-rs-m` and `jadx-rs-r` still hold the temporary.)

         The six loads of the APK are Java's own: each `JadxZipParser` loads once, and sharing
         one buffer between parsers would be a cache.

         Why not a real mmap:
         - (1) `ByteBuffer`'s backing store is `Arc<[i8]>` in the frozen shared core. A mapped
           variant needs a new owner type under every buffer, plus `unsafe` mapping code with a
           non-Unix fallback.
         - (2) A mapped file truncated while it is open raises SIGBUS and kills the process,
           where the JDK throws `InternalError`.
         - (3) Mapped pages that zip parsing touches still count in max RSS. Over a single read,
           an mmap only adds that the kept buffer's pages become reclaimable.

         Test: `jadx_java::java::nio::m3_tests::m3_single_read_same_bytes` (`map` at an offset,
         `readFully` at an offset, EOF leaves the array untouched).

       *Results* (`-j 1`, one run each, sequential, main = `artifacts/deep/jadx-rs-main`):
       - **Identity.** `diff -r` main vs new is empty for candycrush, connectbot-1.11.1,
         vlc-3.7.2 and ubereats. Exit codes are the same (3 = finished with errors, as main),
         and the WARN/ERROR log lines are identical.
       - **Tests.** `cargo test --workspace`: all pass, including the 9 new tests above.

       | APK | main wall / user s / max RSS KB | new wall / user s / max RSS KB | RSS |
       |---|---|---|---|
       | connectbot-1.11.1 | 18.79 / 14.44 / 2,959,360 | 17.30 / 14.20 / 2,201,136 | −758 MB (−25.6%) |
       | candycrush | 39.10 / 35.50 / 1,460,840 | 39.08 / 35.72 / 1,363,588 | −97 MB (−6.7%) |
       | vlc-3.7.2 | 34.24 / 32.17 / 1,169,896 | 34.44 / 32.49 / 1,114,928 | −55 MB (−4.7%) |
       | ubereats | 3:13.42 / 178.42 / 6,459,140 | 3:15.23 / 179.34 / 5,886,244 | −573 MB (−8.9%) |

       - **RSS.** connectbot is M2 (the `TerminalKt` peak). On the others, the drop is mainly M1,
         plus M4, M5 and M3.
       - **User time.** It changed by −1.7% to +1.0% between the two runs, which is within
         single-run noise. The `ChunkArena` read costs one more dependent load than `Arena`;
         if a later interleaved timing shows a real cost, that is the item to look at.
    b) *CPU.* Items in the order they were done; each change is marked `PORTING.md 31 b) <id>` in
       the code. Binary: `artifacts/deep/jadx-rs-r` (parts a + b, Fedora rustc 1.99.0, no PGO); run
       logs and `time -v` files: `artifacts/deep/r-runs/`.
       - **Rejecter measurement (before C2).** Temporary counters (removed; data in
         `artifacts/deep/c2-rejecters-doordash.tsv`), one DoorDash `-j 1` run. `inBounds` ran
         70,029,124 times for `getImplementations` candidates (38,808 accepted) and 441,972 times
         for every other candidate list. No comparison returned `UNKNOWN` on either path. The
         implementations lists come from wildcard use types (object name `java.lang.Object`, all
         196,533 classes): `? super T` 33.6M checks, `?` 12.2M, `? super <class>` 5.3M,
         `? super <array>` 2.8M; plain class use types 13.7M, generic objects 1.5M. The first
         rejecting bound, by kind (bound / type / compare result):
         | rejecter | checks |
         |---|---|
         | USE, type variable without bounds, CONFLICT | 25.8M |
         | ASSIGN, `Object`, NARROW | 10.9M |
         | ASSIGN, generic object, NARROW | 9.6M |
         | ASSIGN, type variable without bounds, CONFLICT | 5.5M |
         | ASSIGN, `? super T`, NARROW | 5.1M |
         | ASSIGN, plain class, CONFLICT / NARROW | 3.5M / 1.0M |
         | ASSIGN, `?`, NARROW | 3.1M |
         | ASSIGN, array, CONFLICT | 2.2M |
         | USE, plain class, CONFLICT | 1.3M |
         | USE, unknown type, CONFLICT | 1.2M |
         Bound sets with a type variable with bounds or an outer generic object (not analysed, see
         C2 a) covered 0.41M of the 70M.
       - **C2: FixTypes candidate fill** (`type_search.rs`, `type_update.rs`, `type_utils.rs`,
         `clsp_graph.rs`).
         - (b) `fillTypeCandidates` computes each bound's `getType()` once (the loop that builds
           `assigns`/`uses` already called it) and keeps the types in a local `Vec<HoistedBound>`
           for every `inBounds` of that call (`TypeUpdate::in_bounds_hoisted`, same checks in the
           same order). Nothing in the fill call changes what `getType()` reads: the candidate
           loops only add to the local candidate set, `getWiderTypes`/`getNarrowTypes` and the
           APUT scan only read, and `getType()`'s one side effect (`replaceClassGenerics`
           storing `ClassTypeVarsAttr` on a class) already happened in that first loop.
           `checkBound` reads only `bound.getBound()`. The value identity of the hoisted types
           does not matter: `compareTypes` uses `same() || equals()`, which is `equals()`, and
           `same(UNKNOWN)` in `checkAssignForUnknown` sees the same stored object either way.
         - (c) `replaceClassGenerics` borrows the class attribute's type map instead of copying it
           (Java aliases it; `mergeTypeMaps` only ever mutates `addition`); the later mappings are
           computed in the same order and merged by `merge_type_maps_cow` with Java's rules.
           `getClassGenerics` returns the borrowed list (both callers only read it).
         - (a) Exact prefilter for `getImplementations` candidates (`add_implementation_candidates`).
           Every candidate is a plain known class (ClassInfo types are plain `ObjectType`s).
           `plain_class_mask` derives from TypeCompare, per bound, a superset of the classes the
           bound can accept: graph-free bound types (unknown, array, primitive, type variable
           without bounds) depend only on `C == Object`, so the real `checkBound` is run on
           `Object` and on `String`; a plain class `B` accepts as USE only `B` and its
           descendants, as ASSIGN only `B`, `Object` and `B`'s known ancestors; a generic object or
           wildcard named `b` (`WIDER_BY_GENERIC` for `C == b`, else as a plain class `b`) the same,
           USE of `b == Object` being unrestricted; `Object` itself accepts everything as USE and
           only `Object` as ASSIGN. A bound whose class is unknown (could compare `UNKNOWN`, the
           one log line), a type variable with bounds or an outer generic object makes the whole
           call fall back to the original loop. The survivors (a few nodes, tested by
           `implementations_contain` = membership in `getImplementations`, or a descendant
           bitset AND) go through the unchanged per-candidate check in class name order, so the
           collected list, its order, the 10-candidate limit and every warning are unchanged.
           `Nothing` (e.g. any USE bound that is a type variable without bounds) skips the
           implementations set entirely; only the bounds before the first `Nothing` must be
           analysable, since the original loop stops at the first rejecting bound.
         - Tests: `type_search::c2_tests::c2_prefilter_same_candidates_as_brute_force` (android
           classpath graph; 27 bound types incl. interfaces, generic objects, `T`,
           `N extends Number`, `?`, `? super T`, `? extends Number`, arrays, primitives, unknowns,
           an unknown class and a generic of it; singles and pairs on four use types, pairs and
           sampled triples with prefilled sets on `Object`/`Serializable`; also asserts that no
           evaluated comparison is `UNKNOWN` whenever the prefilter is used),
           `c2_implementations_contain_matches_set`, and the ported
           `utils_type_utils_test` (borrowed `getClassGenerics`).
       - **C4: MarkFinally `collectAllSuccessorsUntil`** (`block_utils.rs`,
         `try_catch_edge_block_map.rs`). A per-call `BlockCidSet` (bitset by `cid`, kept in step
         with the list) replaces the `blocks.contains` scan; `BlockNode.equals` is cid equality,
         so it answers the same. `removeAll(finallyBlocks)` tests a cid set of `finallyBlocks`,
         cleared together with the list in the live-list case. Test:
         `block_utils::c4_tests::c4_cid_set_matches_list_scan`.
       - **C5: UsageInfo sorting** (`class_info.rs`, `jstr.rs`). `ClassInfo::compare_to` returns
         `Equal` for the same ClassInfo (Java compares the name with itself: 0).
         `JStr::java_cmp` skips the common prefix 8 code units at a time and short-cuts shared
         storage; same order (first differing unit, else length). Test:
         `jadx_java::java::jstr::c5_tests::c5_java_cmp_matches_naive`.
       - **C7: RenameVisitor `canRename`** (`rename_visitor.rs`): the related-methods set is
         iterated in place (no copy) and `mth.getParentClass()` is read once; `ClassNode.equals`
         already starts with the id comparison. No unit test (needs override attributes on a
         loaded root); covered by the identity runs.
       - **C10: small copies.** `fillTypeCandidates` collects the bound handles instead of
         cloning the whole `TypeBounds` set; `TypeUpdate`'s `inBounds(updateInfo, ...)` walks the
         live bound set by index instead of copying it (nothing in the loop changes the set);
         `TypeSearch.run` walks `mth.getSVars()` by index twice instead of copying it twice (the
         loops only write the search state). Skipped: `searchFieldByShortId` (only reached from
         comments and user renames, not hot; a name-first test would skip `TypeGen.signature` on
         the other fields, which can NPE on an unknown type, so it is not clearly equivalent).
       - **C3: `Ctx::body` per loop.** Done where one walk reads only through `&Ctx`: the
         `collectAllSuccessorsUntil` walk (cid and successor reads through `BlockNode::c_id_in`
         / `successors_in` on one borrowed body), the `removeAll` loop above, and `ArgsList`
         `addArgs` (arg kind tests and wrapped insn on one borrowed body). Skipped: IfRegion,
         BlockProcessor, SSATransform and `shrink_method`: their loops pass `&mut Ctx` to the
         helpers (the borrow cannot be held across them) and the remaining calls are a long tail
         of single accessor reads; the real fix is K6 (`Ctx` holding the body), not this round.

       *Results* (`-j 1`, main = `artifacts/deep/jadx-rs-main`, new = `artifacts/deep/jadx-rs-r`):
       - **Identity.** `diff -r` is empty: duolingo and candycrush against
         `artifacts/perf/golden/`, doordash and vlc-3.7.2 against a main run. Exit code 3 on all,
         as main; WARN/ERROR log lines identical to main (doordash, vlc-3.7.2, candycrush).
       - **Tests.** `cargo test --workspace`: all pass.
       - **Timing**, interleaved main, new, main, new; min of 2 (user s / wall / max RSS KB):

       | APK | main | new | user time |
       |---|---|---|---|
       | doordash | 237.03 / 4:16.84 / 5,985,772 | 193.63 / 3:31.74 / 5,673,692 | −18.3% |
       | vlc-3.7.2 | 33.79 / 0:35.66 / 1,173,348 | 30.68 / 0:32.09 / 1,128,136 | −9.2% |

         Runs: doordash main 237.03, 240.22; new 194.00, 193.63. vlc main 34.04, 33.79; new
         30.68, 31.20. The new binary also carries part a (whose user-time effect was within
         ±2%); no per-item split was measured.

    c) *Verification* (review fixes, final identity, timing, bridge). Binary
       `artifacts/deep/jadx-rs-final` (parts a + b + the fixes below; Fedora rustc 1.99.0 in
       `.comment`, no PGO). Logs: `artifacts/deep/final/` (`corpus.log`, `play.log`, `timing.log`,
       `cargo-test.log`, `bridge.log`, `runs/*.time`, scripts in `final/scripts/`).
       - **Review fixes** (each marked `PORTING.md 31 c` in the code):
         - *M3 `RandomAccessFile.read(byte[], off, len)`*: the change 31 a described was not in
           the code. It now reads straight into `b[off..off+len]` with the same single `read`
           call, count and `-1` at EOF (Java's native `readBytes` fills the caller's array).
           `m3_single_read_same_bytes` also checks a short read into a window at an offset.
         - *M1 sweep-audit mode*: the CodeVar reset in `Unit::sweep` is skipped when
           `JADX_SWEEP_AUDIT=1`, as the swept arenas are kept there.
         - *nio doc comment*: the `IntoByteArray` doc is back on the trait.
         - *M5 TYPES.tsv*: the `AccessInfo` row's override column notes the by-value storage and
           `change_visibility_returns_this` (equality column left as generated).
         - *C2(b) `HoistedBound.type_`*: a plain `ArgType`; a null `getType()` throws in the fill
           call's first pass before any candidate check, so `inBounds`' null skip is unreachable
           on this path. Same behaviour, no dead branch.
         - *Tests added*: `c2_prefilter_same_candidates_with_app_and_missing_parents` (app classes
           with missing superclasses / interfaces, chains through them, an app class implementing
           a classpath interface), `c3_add_args_same_as_accessor_loops`,
           `c4_collect_all_successors_until_same_as_list_walk` (list and stop-condition call order
           against the `list.contains` walk, both successor kinds, repeated cid 0),
           `c7_can_rename_same_as_copy_loop` (the K2 fixture helpers `cls` / `mth` in
           `process_class::tests` are now `pub(crate)` for it).
         - *Evidence corrections to b)*: its "WARN/ERROR log lines identical" compared only the
           default-level log (the error count line). Here doordash ran with `--log-level warn` on
           both binaries: 33,122 log lines (18,048 WARN, 1,721 ERROR, 35 "unknown hierarchy"),
           `diff` empty. Its doordash "new" row is the per-field minimum of two runs (user from
           the second run, wall from the first). The overlap worry in b) did not happen (main2
           ended before r2 started).
         - *Harness*: `artifacts/deep/scripts/gate.sh` now matches every `jadx-rs*` process name
           and exits 1 (does not proceed) when memory stays low for 20 min or a heavy process runs
           for 60 min.
       - **Tests.** `cargo check --workspace --tests` clean (only the existing warnings);
         `cargo test --workspace -q`: 616 passed, 0 failed, 7 ignored.
       - **Identity, corpus** (`-j 1`, scored with `tools/apk-diff/normalize.py` against
         `ref/<n>` and `play-out/java/candycrush`): `.list` and udiff equal to
         `artifacts/perf/final` for all 14 (mini, connectbot-1.8.7-2015, k9mail-5.208-2017,
         shatteredpd-4.0.2, oreo-a11y, opencamera-1.56.2, antennapod-3.12.3, seal-1.13.1,
         libretube-32.1, newpipe-0.29.1, AuroraStore-4.8.1, connectbot-1.11.1, vlc-3.7.2,
         candycrush); exit codes as before (mini 0, the rest 3), no panics.
       - **Identity, Play** (main `artifacts/deep/jadx-rs-main` vs final, `-j 1`): `diff -r` of the
         trees empty and the logs identical for duolingo, reddit, spotify, airbnb (including the
         `StackOverflowError` class), doordash (warn log), ubereats, whatsapp; exit code 3 on
         both for every app, same `.java` counts.
       - **Timing** (corpus: interleaved main/final, per-field minimum of 3; Play: the single
         identity runs above; doordash both with `--log-level warn`):

       | APK | runs | main wall / user s / RSS KB | final wall / user s / RSS KB | wall | user | RSS |
       |---|---|---|---|---|---|---|
       | AuroraStore-4.8.1 | 3 | 0:12.94 / 12.43 / 609,208 | 0:12.85 / 12.33 / 569,468 | -0.7% | -0.8% | -6.5% |
       | vlc-3.7.2 | 3 | 0:32.91 / 31.71 / 1,179,860 | 0:30.40 / 29.22 / 1,131,904 | -7.6% | -7.9% | -4.1% |
       | candycrush | 3 | 0:37.03 / 35.01 / 1,497,312 | 0:36.59 / 34.59 / 1,370,120 | -1.2% | -1.2% | -8.5% |
       | connectbot-1.11.1 | 3 | 0:15.87 / 14.12 / 2,969,760 | 0:15.27 / 14.01 / 2,203,504 | -3.8% | -0.8% | -25.8% |
       | duolingo | 1 | 1:48.37 / 100.49 / 3,090,772 | 1:47.63 / 98.35 / 2,893,700 | -0.7% | -2.1% | -6.4% |
       | reddit | 1 | 2:17.83 / 128.11 / 4,048,780 | 2:13.68 / 124.65 / 3,657,904 | -3.0% | -2.7% | -9.7% |
       | spotify | 1 | 2:06.88 / 117.53 / 4,155,436 | 2:05.35 / 116.53 / 3,840,324 | -1.2% | -0.9% | -7.6% |
       | airbnb | 1 | 3:17.55 / 184.32 / 5,031,120 | 3:14.91 / 181.70 / 4,650,068 | -1.3% | -1.4% | -7.6% |
       | doordash (warn log) | 1 | 3:54.07 / 217.72 / 6,036,588 | 3:16.49 / 181.58 / 5,698,212 | -16.1% | -16.6% | -5.6% |
       | ubereats | 1 | 3:13.36 / 177.31 / 6,455,912 | 3:06.00 / 169.97 / 5,905,912 | -3.8% | -4.1% | -8.5% |
       | whatsapp | 1 | 3:52.46 / 220.75 / 4,807,368 | 3:48.11 / 216.42 / 4,526,492 | -1.9% | -2.0% | -5.8% |

       - **Bridge** (`tools/test-bridge/run.sh`, `JADX_RS_BIN` = debug build of this tree):
         1018 tests, pass 1011, fail 7; vs baseline pass->pass 1011, fail->fail 7, no
         regressions; Rust ports of Java unit tests pass 211; java-input tests pass 51.


32. **Memory diet 1 (wf/mem).** Goal: lower peak RSS. The rules of 31 still apply: output, exit
    code and logs byte-identical to main (6b9be79), no caches or memo tables, nothing
    app-specific, no parallel or nondeterministic processing. Owner rulings for this round: (1)
    one shared copy per distinct string (type/class names) is allowed as dedup, provided nothing
    computed is looked up from the table; (2) the APK may be memory-mapped where Java maps it
    (`FileChannel.map`), with SIGBUS on mid-run truncation accepted (DIVERGENCES.md "Mapped
    files"). Evidence (not re-measured): `artifacts/deep/memory/{report.md,heaptrack/}`.
    Artifacts: `artifacts/mem/` (binaries `jadx-rs-main`, `jadx-rs-all1`, ablations
    `jadx-rs-noD1..noD4`, patch `all1.patch`, runs and `time -v` files in `runs/`).
    A) *D1-D4.* Each change is marked `PORTING.md §32 <id>` in the code.
       - **D1: one copy of each class-name string.** `InfoStorage.strings` (26 B2: method/field
         names and short ids) now also holds the class names inside the types stored by
         `ClassInfo` (`from_type_owned`), `MethodInfo` arg/return types, `FieldInfo` types, a
         class's super type and interfaces, and the types parsed by `SignatureProcessor`
         (class, field and method signatures), plus `ClassInfo`'s package, short and full name.
         `ArgType::dedup_names_in_place` swaps each `obj_name` for the equal shared copy, in
         place, and only in type objects that the handle alone references (`Arc::get_mut`); a
         type object with other references, and the static types, are left alone. So no
         `ArgType` object is created, merged or replaced: `same()` (Java `==` on types) and every
         `equals`/`hashCode`/`compareTo` give what they gave before. `JList::elements_in_place`
         gives the elements without a `modCount` change (only equal-value part swaps use it).
         Identity check: `JStr` has no identity API (no `ptr_eq`, no identity hash, no
         `IdentityHashMap` key use); the only pointer compare on its storage is the
         `java_cmp` fast path (equal pointer and length -> `Equal`, the same result as the
         element compare). The `ptr_eq` / `same` / identity-hash uses in the tree are on
         `Shared` handles, `ArgType` objects, arena IDs and `ObjectIdentity` objects, none of
         which D1 merges. Nothing is looked up instead of computed: the table returns an equal
         string only. Tests: `info_storage::d1_tests::{d1_dedup_shares_names_keeps_objects,
         d1_dedup_nested_generic_types}` (shared storage; same objects, text, hash, equality;
         aliased and static types untouched; nested generic/wildcard/array/outer types).
       - **D2: the APK is mapped, not read.** `FileChannel.map(READ_ONLY, ..)` is a real
         `mmap(PROT_READ, MAP_SHARED)` from the page-aligned position, as the JDK's
         `FileChannelImpl.map` (an empty region is not mapped, as in the JDK). `ByteBuffer`'s
         storage is `ByteStore` (heap `Arc<[i8]>` or `Arc<MappedRegion>`, 16 B); the mapping is
         unmapped when the last buffer over it is dropped and outlives the channel's `close`
         (Java: buffers stay valid after close). Java maps only in `JadxZipParser`
         (`fileChannel.map(READ_ONLY, 0, size)`); `DexFileLoader` reads dex entries into
         `byte[]` (`readAllBytes`), so dex buffers stay heap arrays, as Java's. Non-unix
         targets keep the 31 a M3 single read. `libc` was already in `Cargo.lock`; it is now a
         `cfg(unix)` dependency of jadx-java. Test: `nio::d2_tests::d2_map_same_bytes_as_read`
         (same bytes and buffer state as a read at aligned/unaligned positions, across pages,
         empty regions; slices/duplicates; valid after close).
       - **D3: smaller `Shared<T>` header.** Both header fields are needed: the concrete type
         is read by `downcast`/`is` on `Shared<dyn Trait>` (Java casts and `instanceof`, mostly
         on attributes), and the borrow flag turns aliased re-entrant access into a panic instead
         of undefined behaviour. They shrink: the type is a `&'static TypeId` to a promoted
         constant (8 B instead of 16 B) and the borrow state an `AtomicI32` (a guard count never
         nears 2^31), so `SharedCell<u64>` is 24 B instead of 40 B (8 B less per object for an
         8-aligned value, 16 B for a 4-aligned or empty one). A separate handle type without the
         type id for non-downcast uses was not done: it would split the one `Shared` API used by
         every port file. Test: `shared::tests::d3_shared_cell_header_size` (sizes; equal-layout
         types still told apart by `is`/`downcast`).
       - **D4: usage lists and override attrs.** (a) `MethodNode.methodsUsed` is held as the
         log of the operations that built the Java set (`MethodsUsedLog`, a `ThinVec<u32>`: the
         `HashSet` constructor capacity, then `add`s and `removeIf` batches as method ids). A
         Java `HashMap`'s table, chains and tree bins are a deterministic function of the
         capacity and the operation sequence (the port's tie-break order is fixed, and the keys
         read only the final `mthInfo` and its immutable hash), so `getUsed` replays the log into
         a fresh `java::util::HashSet` and gets Java's set in Java's iteration order, then logs
         its `removeInvalidMethodsUsed` removals. `setUsed` writes the exact-size log; `addUsed`
         appends. 4 B per element instead of a hash table of at least 16 buckets per method. The
         CLI never reads the set (`JavaMethod.getUsed` is API only; each call costs one replay,
         O(log length), and returns the set by value). This is a representation,
         not a cache: nothing is stored to skip a computation. `useIn` and `UseSet` are
         unchanged. (b) `MethodOverrideAttr.baseMethods` is an `Arc<HashSet>`: Java shares the
         set object between the attrs `applyOverrideAttr` builds and between an attr and the
         merge result when `Utils.mergeSets` returns one of its arguments (one side empty); it is
         never mutated after construction. The visitor now passes the attr's own set on in those
         cases instead of cloning it; a real merge still builds a new set in `mergeSets` order.
         Tests: `method_node::d4_tests::{d4_methods_used_log_same_set_and_order` (4000 random
         `setUsed`/`setUseIn`→`addUsed`/`useIn` shrink/`getUsed` operations over 150 methods
         against the pre-§32 eager set: same elements, same order), `d4_methods_used_log_layout}`
         (log encoding, `MethodsUsedLog` 8 B, `MethodNode` stays 160 B).
       - **Measurements** (`-j 1`, `time -v`, MemoryMax=8G scope; wall / user s / max RSS KB).
         Output trees and logs: `diff -r` vs main empty for ubereats, candycrush, vlc-3.7.2,
         connectbot-1.11.1; duolingo `diff -r` vs golden empty and log equal to main's. A
         rebuild of this tree is byte-identical to `jadx-rs-all1`.

       | app | main | D1-D4 | RSS |
       |---|---|---|---|
       | ubereats | 3:10.01 / 175.49 / 5,848,868 | 3:04.29 / 169.41 / 5,077,936 | -13.2% |
       | candycrush | 0:37.12 / 34.86 / 1,380,860 | 0:36.67 / 34.61 / 1,270,220 | -8.0% |
       | vlc-3.7.2 | 0:30.60 / 29.46 / 1,132,540 | 0:30.30 / 29.22 / 1,041,624 | -8.0% |
       | connectbot-1.11.1 | 0:15.62 / 14.13 / 2,265,972 | 0:15.67 / 14.12 / 2,255,208 | -0.5% |
       | duolingo | (31: 2,893,700) | 1:43.21 / 96.84 / 2,658,408 | |

       Ablations on ubereats (all items but one; max RSS KB, delta vs all four): no D1
       5,375,536 (+297,600), no D2 5,192,424 (+114,488), no D3 5,150,888 (+72,952), no D4
       5,305,516 (+227,580). User time did not regress (ubereats -3.5%).
    B) *D5: compact strings.* Marked `PORTING.md §32 D5` in the code.
       - **`JStr` storage.** Like Java 9+ `String` (`coder` LATIN1/UTF16), a string whose UTF-16
         units are all `<= 0xFF` is stored one byte per unit, any other two bytes per unit. The
         handle stays one `Arc<[u8]>` (16 B, so no struct grows): units first, then one coder
         byte; the empty string is the empty slice (no allocation, as before). UTF16 units start
         at the 8-aligned `Arc` data and are read in place as `&[u16]`. The representation is
         canonical (every constructor compresses when it can, as `new String(char[])` and
         `StringBuilder.toString()` do), so derived equality is still a byte compare, and
         `Hash` is written by hand to make the same `Hasher` calls as the former `Arc<[u16]>`
         (`[u16]::hash`; a LATIN1 string is widened into a stack buffer, or a heap one past 256
         units), so every hashed collection, including `FxHashMap` iteration, is unchanged.
         Every operation still works on UTF-16 units (length, `charAt`, `codePointAt`,
         `compareTo`, `hashCode`, indexes, substring/replace/concat/split/trim/case/
         `equalsIgnoreCase`, `Display`, UTF-8 encoding). API: `units()` gives a borrowed
         `JStrUnits` view (`Latin1(&[u8])` / `Utf16(&[u16])`: `len`, `at`, `get`, `iter`,
         `slice`, `==`, `starts_with`, `position`, `to_jstr`, `to_cow`); `as_utf16()` keeps its
         name but returns `Cow<[u16]>` (borrowed for UTF16, a widened copy for LATIN1).
         Identity: D5 merges nothing (a clone still shares its storage, as before); the only
         storage-pointer compare is still the `java_cmp` fast path, and the test-only
         `storage_addr` replaces `as_utf16().as_ptr()` in the D1 tests.
       - **`StringBuilder` (`JStrBuilder`).** LATIN1 `Vec<u8>` until a unit `> 0xFF` is
         appended, then inflated to `Vec<u16>` (Java `AbstractStringBuilder.inflate`); `units()`
         borrows, `as_utf16()` is a `Cow`; `Debug` prints as the former derive.
       - **Copy-free hot paths.** Reads that would widen a LATIN1 string on every call use the
         view: code writer `get_string_without_first_empty_line` (the class-code copy), the
         `PrintWriter`/`getBytes` UTF-8 and US-ASCII encoders and `Files.writeString` (output
         saving), `File` path encoding, `ClassInfo::alias_full_name_equals` (now takes a
         `JStrUnits`) and the binary-XML class lookup, `MethodInfo` raw full id, `CodeGenUtils`
         new-line split, `LogUtils.escape`, `NameGen`, `RenameVisitor`, `StringUtils`,
         `CodeUtils`, `JadxCodeRename.compareTo`. `MUtf8.decode` decodes into a temporary
         `char[]` (stack up to 256) and builds the string with `new String(out, 0, k)`, as Java.
         The other (cold: mapping I/O, Kotlin metadata, CLI, gson, resources) call sites take
         `&*s.as_utf16()`.
       - **Tests.** `jstr::d5_tests::{d5_layout` (16 B handle, 1 B/unit LATIN1, 2 B/unit UTF16,
         alignment), `d5_every_operation_matches_utf16_reference` (6000 random pairs of LATIN1 and
         non-LATIN1 strings, incl. surrogates and lengths past the 256-unit hash buffer: every
         `JStr` operation, exceptions, `Hash` with `FxHasher` and SipHash, Kotlin helpers, against
         the pre-D5 implementation kept verbatim as the test-only module `jstr_ref_utf16.rs`),
         `d5_builder_matches_utf16_reference}` (3000 random append/set_length/code-point
         sequences, LATIN1 and inflating).
       - **Measurements** (`-j 1`, same session; wall / user s / max RSS KB). `diff -r` and log
         diff vs main empty on ubereats, candycrush, vlc-3.7.2, connectbot-1.11.1; duolingo
         `diff -r` vs golden empty, log equal to D1-D4's.

       | app | main | D1-D4 | D1-D5 | D5 alone |
       |---|---|---|---|---|
       | ubereats | 2:58.24 / 167.84 / 5,974,724 | 2:53.83 / 166.06 / 5,144,868 | 2:59.02 / 168.66 / 4,930,864 | -214,004 (-4.2%) |
       | candycrush | 0:37.37 / 35.14 / 1,379,004 | (A) 1,270,220 | 0:36.97 / 34.75 / 1,224,356 | -45,864 |
       | vlc-3.7.2 | 0:30.26 / 29.25 / 1,137,692 | (A) 1,041,624 | 0:30.62 / 29.61 / 1,007,860 | -33,764 |
       | connectbot-1.11.1 | 0:14.50 / 14.01 / 2,224,572 | 0:14.79 / 14.28 / 2,260,796 | 0:14.73 / 14.19 / 2,222,496 | -38,300 |
       | duolingo | | (A) 2,655,216 | 1:41.32 / 96.92 / 2,633,116 | -22,100 |

       ubereats D1-D5 vs main: -17.5%. User time +1.6% vs D1-D4 on ubereats (unit-view
       dispatch, `Hash` widening), within noise elsewhere. connectbot's peak class
       (`TerminalKt`, 390 MB of code) contains one `…` (U+2026), so its code buffer is UTF16
       in Java too and stays two bytes per unit.
    C) *D6 body structs, D7 late-run RSS gap.* Marked `PORTING.md §32 D6` / `§32 D7` in the code.
       - **D6 `SSAVar` 88 -> 80 B.** `code_var` is an `OptId<CodeVarId>` (4 B, `u32::MAX` =
         null; CodeVar IDs are `u32` and never reach it) instead of `Option<CodeVarId>` (8 B).
         All reads are in `ssa_var.rs`; const size assert.
       - **D6 `BitSet` one-word arrays inline.** A `words` array of length 1 (every set of at
         most 64 bits: most dominator, frontier and post-dominator sets of a body) is stored in
         the 8 B pointer slot instead of an 8 B heap block: no allocation for it (also less
         dominator churn). `len1 = words.length + 1` (`NonZeroU32`) keeps `Option<BitSet>` at
         16 B. Storage only: `words()` is the same slice, `words.length`, `wordsInUse`,
         growth (`ensureCapacity` doubling), `clone()` trimming, `size()`, hash, `toString` and
         exceptions are unchanged. Tests `util::d6_bitset_tests::{d6_bitset_layout,
         d6_bitset_matches_boxed_reference}`: 3000 random sequences of every mutator and query
         (incl. negative / reversed ranges and `EmptyBitSet` kind) against the pre-D6 boxed
         implementation kept verbatim as the test-only module `bitset_ref.rs`, comparing words,
         `size()`, length, cardinality, hash, `toString`, `Debug` and exceptions after each step.
       - **D6 not done, and why.** `BlockNode` (184 B: 181 B of fields), `InsnNode` (80 B: 77),
         `InsnArg` (48 B: 48 with an 8-aligned 16 B kind), `AbstractRegion` (56 B: 52 with an
         8-aligned 32 B kind) and `CodeVar` (64 B: 59) only move to a smaller 8-byte slot if
         4-8 B more go, and what is left is `JList` (24 B: modCount and kind must stay for
         Java's CME and unmodifiable-list behavior), `AttrNode` (16 B), `BitSet` (16 B), enum
         payloads and `i32` Java ints whose range is not bounded below 2^31 (`cid`, `pos`,
         offsets, line numbers). Narrowing `result` / `parent_insn` / `parent` / `clean_set`
         alone frees bytes that the alignment padding absorbs. Boxing `BlockNode.domFrontier`
         or `dominatesOn` (alive and mostly non-empty in a retained body) would add a heap block
         per block for 8-16 B saved. D6 total: ubereats max RSS -53 MB (4,888,552 vs ~4,942,000
         KB, D1-D5 average of 3 runs), user time within noise; output identical to main.
       - **D7 measurement (current tree, counting allocator, ubereats, `d7-tmpmem.patch`).** The
         gap remains: live peak 4,256 MB at ~88k classes with RSS 4,739 MB (+483 MB); after it
         live falls to 3,061 MB while RSS stays at 4.76-4.79 GB, and max RSS (4.93-4.95 GB) is
         set in that tail. `RssFile` is only 33 MB (the mapped APK is not the cause).
         `mi_collect(true)` at every 8,000th class freed 0-8 MB, and `MIMALLOC_PURGE_DELAY=0`
         saved 37 MB: the gap is not freed-but-retained memory but partly live pages
         (fragmentation from bodies freed in a different order than allocated, interleaved with
         global data allocated by the same passes). A per-unit heap destroyed at unit drop is
         not possible as such: the passes that build a body also create objects that outlive it
         (attributes, types and CodeVars reachable from root data), and routing by future
         lifetime would need a lifetime at every allocation site; not tried.
       - **D7 what helps: allocator configuration (no cache, output unaffected).**
         (1) mimalloc v2 instead of the crate default v3 (`jadx-cli/Cargo.toml` feature `v2`):
         ubereats 4,860,424 / 4,882,012 KB vs v3 4,930,864 / 4,945,004 / 4,950,212 (-71 MB),
         user 165.3 / 165.8 vs 168.7 / 166.6 / 165.5 s. (2) No transparent huge pages
         (`main.rs` `disable_transparent_huge_pages`: `prctl(PR_SET_THP_DISABLE)` at startup;
         this machine runs THP in `madvise` mode and mimalloc madvises its arenas): a partly
         freed 2 MiB region otherwise stays resident whole. The gain depends on the host THP
         mode (the JVM's `-XX:-UseTransparentHugePages` default avoids huge pages only under
         `madvise`/`never`; under `always` its heap gets them too). v3 + THP off 4,820,484 / 4,795,200
         KB (user 171.2 / 172.6, +3.4%); v2 + THP off 4,728,172 KB (user 170.6). Test
         `jadx-cli main::tests::d7_thp_disabled`. Rejected: `MIMALLOC_PURGE_DELAY=0` on top
         (-43 MB, +1.4 s sys).
       - **Measurements, combined tree D1-D7** (`-j 1`; wall / user s / max RSS KB; impl =
         `artifacts/mem/jadx-rs-impl`). `diff -r` and log diff vs main empty on ubereats,
         candycrush, vlc-3.7.2; duolingo `diff -r` vs golden empty, log equal to D5's.

       | app | main | D1-D5 | D1-D7 | vs main |
       |---|---|---|---|---|
       | ubereats | 2:56.54 / 166.39 / 5,963,812 | ~166.9 / ~4,942,000 (3 runs) | 3:00.38 / 170.44 / 4,698,980; 2:58.28 / 168.57 / 4,698,224 | -21.2% RSS, user +1.9% |
       | doordash | 3:11.45 / 180.76 / 5,711,132; 3:07.39 / 178.38 / 5,756,352 | 3:02.76 / 174.03 / 5,112,908 | 3:08.67 / 180.04 / 4,901,664; 3:07.45 / 178.50 / 4,902,888 | -14.5% RSS, user -0.2% |
       | connectbot-1.11.1 | 0:14.62 / 14.10 / 2,268,600 | 0:14.94 / 14.21 / 2,218,456 | 0:15.89 / 14.53 / 2,137,036 | -5.8% RSS, user +3.0% |
       | candycrush | 0:36.64 / 34.63 / 1,391,684 | 0:37.00 / 35.01 / 1,231,972 | 0:37.46 / 35.06 / 1,158,668 | -16.7% RSS, user +1.2% |
       | vlc-3.7.2 | 0:30.51 / 29.44 / 1,129,844 | 0:30.62 / 29.61 / 1,007,860 | 0:31.19 / 29.62 / 923,788 | -18.2% RSS, user +0.6% |
       | duolingo | | 1:41.32 / 96.92 / 2,633,116 | 1:44.56 / 98.84 / 2,500,708 | -5.0% vs D1-D5 |

       The user-time cost is THP off (more TLB misses; also +0.4-0.8 s sys from 4 KiB faults);
       v2 alone is CPU-neutral or faster. connectbot's +3.0% (0.43 s) buys -131 MB.

    D) *Verification* (final tree D1-D7 plus review fixes; binary `artifacts/mem/jadx-rs-final`,
       rustc 1.99.0; artifacts in `artifacts/mem/final/`).
       - **Review fixes.** (1) `nio.rs` `MappedRegion` comment and DIVERGENCES.md "Mapped files"
         now also cover an I/O error of the backing storage (SIGBUS vs Java `InternalError`) and
         a file rewritten in place (formally UB in Rust; Java reads the new bytes). (2)
         `shared.rs` `get_ref`: a shared count at `i32::MAX` is a borrow conflict instead of an
         overflow into the "exclusive" state (test `d3_shared_count_saturates_as_conflict`). (3)
         D7 doc: the JVM avoids huge pages by default only under THP `madvise`/`never`; the gain
         depends on the host THP mode. (4) `d7_thp_disabled` notes that it sets the flag for the
         whole test binary. (5) D4 doc: each API `getUsed` call is one O(log) replay returning the
         set by value. None of these changes output.
       - **Tests.** `cargo check --workspace --tests` clean (only pre-existing warnings);
         `cargo test --workspace -q`: 629 passed, 0 failed, 7 ignored (`final/cargo-test.log`).
         Test bridge: 1018 tests, pass 1011 / fail 7, vs baseline pass->pass 1011, fail->fail 7,
         0 regressions; Rust ports of Java unit tests pass 211; java-input pass 51
         (`final/bridge.log`).
       - **Identity.** All 14 corpus APKs (`-j 1`, scored with `tools/apk-diff/normalize.py`):
         `.list` and udiff equal to `artifacts/deep/final` (LIST_EQ UDIFF_EQ, 0 panics). Play
         apps duolingo, reddit, spotify, airbnb, doordash, ubereats, whatsapp with
         `--log-level warn`, main (6b9be79) vs final: `diff -r` empty, log diff empty, rc 3 = 3.
       - **Main vs final** (`-j 1`; Play apps one run each; AuroraStore, vlc, candycrush,
         connectbot interleaved, min of 3 per column):

       | app | wall | user s | max RSS KB |
       |---|---|---|---|
       | duolingo | 1:43.42 → 1:44.53 (+1.1%) | 98.05 → 98.95 (+0.9%) | 2,918,364 → 2,500,288 (-14.3%) |
       | reddit | 2:10.60 → 2:10.14 (-0.4%) | 124.21 → 124.20 (-0.0%) | 3,679,660 → 3,094,020 (-15.9%) |
       | spotify | 2:02.46 → 2:03.19 (+0.6%) | 116.06 → 117.18 (+1.0%) | 3,855,460 → 3,487,216 (-9.6%) |
       | airbnb | 3:07.23 → 3:09.75 (+1.3%) | 179.50 → 182.24 (+1.5%) | 4,667,664 → 4,135,516 (-11.4%) |
       | doordash | 3:13.52 → 3:13.37 (-0.1%) | 183.66 → 183.94 (+0.2%) | 5,754,456 → 4,909,692 (-14.7%) |
       | ubereats | 3:02.80 → 2:59.23 (-2.0%) | 171.67 → 169.73 (-1.1%) | 5,955,836 → 4,701,556 (-21.1%) |
       | whatsapp | 3:42.28 → 3:41.42 (-0.4%) | 213.88 → 213.81 (-0.0%) | 4,549,236 → 3,956,684 (-13.0%) |
       | AuroraStore-4.8.1 | 0:12.92 → 0:13.10 (+1.4%) | 12.43 → 12.47 (+0.3%) | 564,152 → 447,864 (-20.6%) |
       | vlc-3.7.2 | 0:30.60 → 0:30.97 (+1.2%) | 29.54 → 29.51 (-0.1%) | 1,128,932 → 922,776 (-18.3%) |
       | candycrush | 0:36.65 → 0:37.31 (+1.8%) | 34.72 → 34.87 (+0.4%) | 1,369,980 → 1,156,664 (-15.6%) |
       | connectbot-1.11.1 | 0:14.97 → 0:15.83 (+5.7%) | 14.03 → 14.40 (+2.6%) | 2,266,232 → 2,137,040 (-5.7%) |

       No app exceeds +3% user time. connectbot's wall +0.86 s is mostly system time (0.83-1.00
       → 1.36 s: 4 KiB faults with THP off, D7); removing the `prctl` call trades it back for
       roughly half of D7's RSS gain.

33. **Dex bytes read in place (wf/dexview).** E1: for an APK of 100 MB or more (the size at
    which `JadxZipParser` maps the file, as Java does), an uncompressed (`STORED`) dex entry is
    no longer copied onto the heap: `IZipEntry::get_stored_view` (not Java; default `None`;
    `JadxZipEntry` -> `JadxZipParser::get_stored_view`) returns a read-only `ByteBuffer` over
    the entry's bytes in the mapping, and `DexFileLoader` builds the `DexReader`s on it
    (`DexReader::new_from_buffer`, `load_from_zip_entry_view`; sub-DEX readers share it as
    Java's share one `byte[]`). The view is position 0, limit = capacity = size, BIG_ENDIAN,
    exactly like `ByteBuffer.wrap(getBytes())`; `verifyEntry` runs as in `getBytes`. Deflated
    entries, heap-loaded (< 100 MB) zips and any range `getBytes` would reject still take
    Java's copy path, so every error path is unchanged. `ByteBuffer::window()` (not Java)
    serves the smali listing, which read `array()` (equal for a wrapped `byte[]`).
    Test: `e1_window_matches_array_and_copy`.
    - **Effect.** The dex bytes (ubereats: 26 STORED dex, 182 MB) move from anonymous memory to
      clean file-backed pages of the mapping. Max RSS is unchanged (touched mapped pages count
      in RSS), but the kernel can drop and re-read them under memory pressure instead of
      OOM-killing the process. Peak RssAnon / RssFile KB, main (0aa2701) -> E1, `-j 1`:

      | app | max RSS | RssAnon | RssFile | user s |
      |---|---|---|---|---|
      | ubereats | 4,700,364 → 4,712,048 | 4,648,996 → 4,461,576 | 33,136 → 231,316 | 170.93 → 171.07 |
      | duolingo | 2,498,232 → 2,549,200 | 2,398,608 → 2,319,348 | 99,616 → 227,360 | 100.41 → 99.42 |
      | reddit | 3,096,220 → 3,103,592 | 3,072,484 → 2,963,948 | 23,700 → 135,976 | 125.45 → 125.84 |
      | airbnb | 4,130,888 → 4,099,528 | 3,990,020 → 3,949,844 | 24,016 → 149,992 | 183.43 → 181.31 |
      | doordash | 4,901,948 → 4,867,872 | 4,762,288 → 4,571,916 | 56,808 → 215,772 | 179.27 → 179.63 |
      | whatsapp | 3,958,240 → 3,951,380 | 3,888,884 → 3,775,408 | 56,280 → 162,096 | 215.25 → 216.47 |

      Under a 4.55 GB cgroup cap (`MemoryMax=4550M`, no swap), ubereats on main is OOM-killed
      after 113,349 of 130,098 files; E1 completes (rc 3, 130,098 files, wall 3:07 vs 3:00
      uncapped).
    - **Identity.** `diff -r` and log diff main vs E1 empty for all six apps above (rc 3 = 3).
      Smaller APKs (corpus, spotify, candycrush, vlc) never reach the new path.
      Artifacts: `jadx-rs-wt/artifacts/dexview`.

34. **Memory diet 2 (wf/mem2).** Picked from a heaptrack profile of main 189e61f on ubereats
    (`jadx-rs-wt/artifacts/prof/report.md`: live peak 4.05 GB, about half of it method bodies;
    the two items below were the cheap, provably identical ones).
    - **F1: `MethodThrowsAttr` set allocated on first add.** `list` is `Option<Box<HashSet>>`
      (16 B instead of 136 B; 966k attributes live at the ubereats peak, most with no
      exception). `new_empty()` replaces both `new MethodThrowsAttr(new HashSet<>())` sites;
      `get_list_mut` creates the set with `HashSet::new()` on first use, which is the state the
      eager empty set would have, so contents and iteration order are unchanged. Readers use
      `list_iter()`. `mergeExceptions` is skipped while the set is not allocated (it changes
      nothing on an empty set).
    - **F2: ID-only `InfoStorage` tables.** `fields`, `uniqueMethods` and `methods` (uniq id) are
      only looked up and inserted, never iterated, removed from or exposed, so their order cannot
      reach output. They are now `hashbrown::HashTable`s of IDs (`(i32, MethodInfoId)` for
      `methods`); an entry's key is read from the arena object (`MethodInfo` shortId + cached
      hash, `FieldInfo` name/type, declaring `ClassInfo` type; all final in Java), so no key
      copy and no per-entry Java-`HashMap` node is stored. Lookup uses Java's `hashCode` (as
      the table hash) and `equals`. `put_by_uniq_id` keeps `put`'s replace semantics.
      `hashbrown` (0.17, no default features) was already in `Cargo.lock` via indexmap.
    - **Tests.** `MethodThrowsAttr` size assert; `f2_tables_match_reference_map` (3000 interning
      calls checked against a std map; uniq-id put/replace). `cargo test --workspace`: 631 pass,
      0 fail. Bridge: 1018 tests, pass 1011 / fail 7, pass->pass 1011, fail->fail 7.
    - **Identity.** 14 corpus APKs: `.list` and udiff equal to `artifacts/deep/final`, 0 panics.
      Play apps (7) and vlc: `diff -r` and log diff main vs F empty, rc 3 = 3.
    - **Main (189e61f) vs F** (`-j 1`, one run each; max RSS KB, user s):

      | app | max RSS | user s |
      |---|---|---|
      | ubereats | 4,719,244 → 4,463,820 (-5.4%) | 171.41 → 171.64 |
      | doordash | 4,914,652 → 4,732,912 (-3.7%) | 179.56 → 180.35 |
      | airbnb | 4,117,224 → 4,015,804 (-2.5%) | 181.80 → 182.71 |
      | whatsapp | 3,958,188 → 3,857,116 (-2.6%) | 218.82 → 216.72 |
      | spotify | 3,486,248 → 3,363,500 (-3.5%) | 118.21 → 117.57 |
      | reddit | 3,105,260 → 2,952,340 (-4.9%) | 125.14 → 126.75 |
      | duolingo | 2,553,716 → 2,455,156 (-3.9%) | 99.20 → 98.25 |
      | vlc-3.7.2 | 914,876 → 862,124 (-5.8%) | |

      Artifacts: `jadx-rs-wt/artifacts/mem2`.
35. **Method-body analysis data released at park (wf/body).** Plan and census:
    `jadx-rs-wt/artifacts/body/census.md` (from the 189e61f ubereats profile). The peak is set by
    the bodies of K1 classes (27a) parked between their processing and their own codegen; Java
    keeps them whole and they must stay (22a). Two kinds of data in them are read only by passes,
    so they are freed when the class is parked: at `retained_unit`, when no pass of the unit is
    on the stack (the sweep's guard), `Unit::release_parked_analysis` visits every loaded body
    whose top-level class is `PROCESS_COMPLETE` and releases them, then the sweep runs (it also
    frees the args and other objects only the released data held). A class processed again
    reloads fresh bodies; codegen and the cross-class readers of 27b read neither kind. A read
    after the release panics with a prefix `java_try` re-raises (`released bounds: `,
    `released dominance: `), so a missed reader fails the run instead of changing output.
    - **R2: type bounds.** `TypeInfo.bounds` (`TypeBounds`) is a `ThinVec` (8 B; `TypeInfo`
      32 -> 16 B, `SSAVar` 80 -> 64 B). Readers of bounds: TypeInferenceVisitor, FixTypesVisitor,
      TypeSearch, and `TypeUpdate.inBounds` through every later `TypeUpdate.apply`
      (MethodInvokeVisitor, OverrideMethodVisitor, DebugInfoApplyVisitor, ProcessVariables, ...):
      all passes, so the release cannot be at FinishTypeInference, only at park.
      `ThinVec::released()` (a shared static header with `cap == 0`, never written or freed)
      marks a released set; `ThinVec` also gained `reserve_exact`, `clear`, `shrink_exact` and
      `Clone`. Growth of the set is unchanged (1, 2, 3, 4, then doubling).
    - **R3: dominance fields.** `doms`, `domFrontier`, `postDoms`, `idom`, `iPostDom` and
      `dominatesOn` move from `BlockNode` to `MethodBody.block_dom` (`BlockDoms`, a `ThinVec` of
      `BlockDom` indexed by `BlockId`; one entry pushed per `BlockNode::new`). `BlockNode`
      184 -> 112 B. All accessors already took `(cx, BlockId)`, so no caller changed except
      `block_utils` (`BlockNode::is_dominator_pos(cx, ..)`). Codegen reads none of these fields.
    - **Not done (census).** Packing parked arenas (R4): needs a decision on CPU cost. A
      "codegen-only compact form" of parked bodies was checked and dropped: codegen reads nearly
      every field (block preds/succs/instructions, insn type/args/result/offset/attrs, arg type
      and kind, SSA assign/use count/code var), so it would be R4 under another name.
    - **Tests.** `thin_vec::tests::released_reserve_clear_clone`;
      `type_info::r2_tests::r2_released_bounds_fail_the_run` and
      `block_node::r3_tests::r3_released_dominance_fails_the_run` (a read of released data is
      re-raised through `java_try`, never caught as a Java exception); size asserts (`TypeInfo`
      16, `SSAVar` 64, `BlockNode` 112, `BlockDom` 72). `tools/sweep_trace_audit.py`: `BlockDom`
      has a `Trace`.
    - **Identity.** 14 corpus APKs: `.list` and udiff equal to `artifacts/deep/final`, 0 panics.
      Play apps (7) and vlc: `diff -r` and log diff main vs R2+R3 empty, rc 3 = 3; no run read
      released data.
    - **Main (869d7db) vs R2+R3** (`-j 1`, one run each; max RSS KB, user s). R2 alone:
      ubereats 4,452,484 -> 4,284,408 (-3.8%), vlc 873,212 -> 853,228.

      | app | max RSS | user s |
      |---|---|---|
      | ubereats | 4,461,976 -> 4,068,168 (-8.8%) | 173.18 -> 173.08 |
      | doordash | 4,730,304 -> 4,423,364 (-6.5%) | 187.31 -> 186.43 |
      | airbnb | 3,992,496 -> 3,498,944 (-12.4%) | 193.23 -> 191.25 |
      | whatsapp | 3,858,636 -> 3,238,956 (-16.1%) | 226.49 -> 259.34 (first run; reruns main 220.35 / 215.55, R2+R3 222.31 / 221.43) |
      | spotify | 3,368,180 -> 2,927,000 (-13.1%) | 123.76 -> 116.71 |
      | reddit | 2,960,736 -> 2,658,552 (-10.2%) | 126.37 -> 126.27 |
      | duolingo | 2,460,956 -> 2,154,140 (-12.5%) | 98.15 -> 98.57 |
      | vlc-3.7.2 | 876,352 -> 829,888 (-5.3%) | 30.11 -> 29.81 |

      Artifacts: `jadx-rs-wt/artifacts/body`.
    - **R1: short lists inline in `JList` (wf/body1).** A `JList` (still 24 B) stores up to
      `INLINE = 8 / size_of::<T>()` elements (2 IDs of 4 B, 1 of 8 B; 0 for larger or 16-aligned
      types) in its pointer slot (`union Store`) and owns no heap block; a third element moves
      them to a heap buffer (capacity `max(2n, n + 1, 4)`), which then grows like `Vec`. Java's
      `ArrayList` has no observable capacity, so where the elements live changes nothing a caller
      sees: contents, `modCount`, list class, exceptions and their order, comparator / predicate
      call order are unchanged. A heap list never moves back inline while mutated (as `Vec` never
      shrinks); `clone`, `From<Vec>`, `from_slice` and `rekind` store short lists inline.
      `add` / `insert` / `remove_at` work in place for both modes (growth is the only slow path),
      so they no longer lend the buffer as a `Vec` per call; consuming iteration (`IntoIter`)
      takes inline elements out without a buffer. New: `JList::from_slice` (`new ArrayList<>(c)`
      of a borrowed list; 28 `JList::from(x.to_vec())` sites), `JList::rekind` (`Utils.lockList`
      without a copy). `BlockNode.dominatesOn` starts inline (Java `new ArrayList<>(3)`).
      - **Tests.** `list::r1_tests::r1_matches_heap_reference`: the former implementation kept
        verbatim as `list_ref.rs` (test only); random sequences of every mutator, `java_get`,
        `clone`, `rekind`, `into_items`, partial `into_iter` from both ends, throwing predicates /
        comparators / iterators, on `u8`, `u32`, `u64`, `[u32; 3]`, `Rc<u32>` and a drop-counting
        type: same elements, `modCount`, kind, results, call counts and no leaked or doubly
        dropped element after every step. `cargo test --workspace` 640 pass, 0 fail. Bridge
        1011 pass->pass, 7 fail->fail.
      - **Identity.** 14 corpus APKs: `.list` and udiff equal, 0 panics. Play apps (7) and vlc:
        `diff -r` and log diff R2+R3 vs R1 empty, rc 3 = 3.
      - **CPU.** A first version (inline/heap branch on every mutation, `Vec` loan per call,
        `into_iter` through a temporary `Vec`) cost +1.06% instructions and ~+1% user time; the
        in-place paths turned it into -0.8% instructions (Spotify `perf stat`, user:
        1,496.0G -> 1,483.9G), cycles within run-to-run noise.
      - **R2+R3 (0d97638) vs R1** (`-j 1`, one run each; max RSS KB, user s):

        | app | max RSS | user s |
        |---|---|---|
        | ubereats | 4,066,260 -> 3,961,240 (-2.6%) | 170.90 -> 169.28 |
        | doordash | 4,411,616 -> 4,357,272 (-1.2%) | 180.05 -> 177.42 |
        | airbnb | 3,502,912 -> 3,405,080 (-2.8%) | 182.76 -> 179.50 |
        | whatsapp | 3,278,256 -> 3,149,236 (-3.9%) | 217.71 -> 216.05 |
        | spotify | 2,925,736 -> 2,843,576 (-2.8%) | 116.38 -> 116.09 |
        | reddit | 2,666,608 -> 2,599,344 (-2.5%) | 125.54 -> 123.25 |
        | duolingo | 2,112,588 -> 2,121,652 (+0.4%; R2+R3 runs vary 2.11-2.16 GB) | 98.43 -> 99.05 |
        | vlc-3.7.2 | 830,276 -> 820,764 (-1.1%) | 30.05 -> 29.65 |


## External libraries

Java outside the JDK, and JDK areas `crate::java` doesn't otherwise cover, map to hand-written
shared-core modules. A ported file never picks a crate: it calls the module below with the Java
API's names in snake_case. External types have no `TYPES.tsv` row; this table is their row
(calling them is not guessing, rule 1).

| Java | Rust (hand-written shared core) |
|---|---|
| Gson (`Gson`, `GsonBuilder`, `FieldNamingPolicy`, `@SerializedName`, `ExclusionStrategy`) | `java::ext::gson`; the (de)serialized class implements `java::lang::reflect::Reflect` |
| `java.lang.reflect.Field`, `getDeclaredFields`, runtime annotations | `java::lang::reflect::{Reflect, ToJValue, JField, JValue, Annotation, ParameterAnn}` |
| JCommander (`@Parameter`, `@DynamicParameter`, `JCommander`, `ParameterDescription`, `ParameterException`, `IStringConverter`) | `jadx_cli::ext::jcommander` + `Reflect` on the args class |
| `org.w3c.dom`, `javax.xml.parsers.DocumentBuilder[Factory]` | `java::xml::dom` (roxmltree backend) |
| `X.class.getResourceAsStream(name)` | `crate::resources::get_resource_as_stream("<fqcn of X>", name) -> Option<Box<dyn InputStream>>` |
| `java.util.Properties` | `java::util::Properties` (`load`, `get_property`, `get_property_or`; JDK grammar) |
| `ServiceLoader.load(S.class)` | `java::util::ServiceLoader::<dyn S>::load() -> Vec<Shared<dyn S>>`; plugin crates' `register_services()` call `register(fn() -> Shared<dyn S>)` (stands in for `META-INF/services`); binaries and the test harness call it once |
| Swing/AWT GUI types (`JComponent`, `JFrame`, `Icon`, `ImageIcon`, `KeyStroke`; `TreeNode`) | `java::ext::gui`: uninhabited `pub enum X {}`; `TreeNode` = empty marker trait. GUI-only default bodies → `unreachable!("GUI-only: <File>:<line>")` |
| `BufferedImage` + `ImageIO` (9-patch) | `java::awt::image::BufferedImage`, `javax::imageio::{read, write_png}` (hand-written PNG codec on miniz_oxide: the reader must consume exactly the bytes the JDK does); local time via `chrono` |
| `java.awt.Color` | keep the `(r, g, b)` tuple port |
| baksmali (`SmaliUtils.getSmaliCode`) | local baksmali-style printer in `smali_utils.rs` (`print_method`/`format_insn`: dex mnemonics plus resolved refs) over the dex-input readers, not `SmaliPrinter` (divergence) |
| `new SimpleDateFormat("HH:mm:ss").format(new Date())` | `java::text::format_local_time_hh_mm_ss()` |
| `jadx.commons.app.*` | ported: crate `jadx-app-commons` (`jadx_app_commons::commons::app::…`); `ProjectDirectories.from` → `directories::ProjectDirs::from` |
| slf4j `LOG.x(..)` | `tracing::x!`, same text; target = `module_path!()` (Java logger `X.class` → X's Rust module via `port-map.tsv`); `isDebugEnabled()` → `tracing::enabled!(Level::DEBUG)` |
| logback (`Logger.setLevel`, `logback.xml`) | `jadx_cli::ext::logging` (`set_level_for_target(&'static str, LevelFilter)`, root `""`; format `"{level:<5} - {msg}"`) |
| `System.getProperty("logback.configurationFile")` | always `None`; keep Java's branch |
| kotlin-metadata-jvm (`kotlin.metadata.*`, `kotlin.Metadata`) | `jadx_kotlin_metadata::ext::kotlin_metadata` (subset; resolved question 19n) |
| raung-disasm (`RaungDisasm`) | `jadx_java_input::ext::raung_disasm` stand-in (divergence; resolved question 19n) |
| mapping-io 0.8.0 (`net.fabricmc.mappingio.*`) | `jadx_rename_mappings::ext::mapping_io` (subset, all 14 formats read/write; resolved question 19n) |
| protobuf-java 3.25.3, aapt2-proto (`com.android.aapt.*`), bundletool (`com.android.bundle.*`) | `jadx_aab_input::ext::{protobuf, aapt2_proto, bundletool}` (subset; resolved question 19n) |
| jadx-java-convert (d8/dx/r8 + ASM: `.class`/`.jar` → DEX) | not ported: jadx-java-input loads `.class`/`.jar` directly; CLI = Java without the plugin (resolved question 19o, `DIVERGENCES.md`) |
| jadx-smali-input (smali assembler) | not ported: `.smali` input unsupported in jadx-rs; CLI = Java without the plugin (resolved question 19o, `DIVERGENCES.md`) |
| Kotlin stdlib (`kotlin.*`, `kotlin.collections.*`, `kotlin.text.*`) | resolved question 19 (std / `java::*`; missing string helpers `java::jstr::kt_*`) |
| jadx-plugins-tools | not in `port-map.tsv`: call sites stay `todo!` |
| jadx-analysis (`jadx.analysis.callgraph.*`) | ported: crate `jadx-analysis` (`jadx_analysis::analysis::callgraph::…`, 28 m) |

- **Gson** writer = port of Gson 2.14 `JsonWriter` pretty mode (2-space indent, `": "`, `[]`/`{}`
  for empty, no trailing newline, null-valued names dropped, Gson escaping incl. HTML mode and
  U+2028/9, UTF-16 units so lone surrogates pass through). Reading (CLI config only):
  `serde_json` (preserve_order) → `JValue` → `Reflect::set_field`; failure throws
  `JSON_SYNTAX_EXCEPTION`. `Reflect::get_fields` lists fields in `getDeclaredFields` order: own
  fields in declaration order, then the superclass's. Names stay camelCase; the `Gson` applies
  `FieldNamingPolicy` at write time, `@SerializedName` overrides. `ExclusionStrategy` =
  `fn(&JField) -> bool`. `Class<T>` params → `PhantomData<T>`, `T: Reflect + Default`.
- **JCommander**: builder/`parse(&[JStr])` throwing `PARAMETER_EXCEPTION` (unchecked);
  `@Parameter` data lives in `JField.annotations` (one `static PARAM_X: ParameterAnn` per field).
  `JCommanderWrapper` field loops → `Reflect::get_fields` / `set_field`.
- **XML DOM**: `DocumentBuilderFactory` flags recorded; `parse(&mut dyn InputStream) ->
  JResult<Document>` (BOM/`encoding=` sniffing); `disallow-doctype-decl` → no DTD; external
  entities never fetched; errors `SAX_PARSE_EXCEPTION` (checked). Node names are qualified names
  as written; `NamedNodeMap` iterates sorted by name (Xerces); missing `getAttribute` → `""`.
- **Resources**: copied verbatim to `crates/jadx-core/resources/<path under src/main/resources>`,
  embedded with `include_bytes!`; `jadx-build-info.properties` expanded by `build.rs` from
  `JADX_VERSION` (default `dev`) / `JADX_BUNDLE_TYPE`. Name resolution = `Class.resolveName`;
  missing → `None`, Java's null check stays.

## Known divergences

`DIVERGENCES.md`: Java behavior that can't be reproduced bit-for-bit, with the Java site and the
Rust behavior. The test phase decides how comparisons treat them; implementers don't mask output.

## Decisions

1. Single-threaded first (jadx's tests force 1 thread); unit slots allow `Sync` later; `Shared<T>` is `Sync`
   only for `T: Send + Sync`, and contention panics instead of blocking (real locking can be
   swapped in behind the same API). Kept for `-j N` too: decompilation stays serial and only
   root-free output work goes to helper threads (resolved question 20). Byte-identical parallel
   class processing was evaluated and rejected with measurements (resolved question 22).
2. Scopes: root / unit / MethodBody / detached, as above; attributes are shared handles.
3. Test inputs: `tests/inputs/` (808 cases, 757 DEX) + `tests/java-baseline.tsv`.
