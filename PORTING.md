# Porting guide (v2.1)

Goal: **the same jadx, in Rust.** A mechanical, file-by-file port of skylot/jadx @
`6b3116f0c42c2d34feee7babd26af93e6ed128bf` (local: `~/Code/jadx`). Do not redesign. Refactor
toward idiomatic Rust only after the port passes the test suite.

Status: **v2.1, frozen** after 3 prep reviews, a 3-file trial (6 file reviews) and port cluster 1
(36 files; its 79 `todo!`s drove the "Resolved questions" section and the new core APIs). When a
ported file is wrong because this guide is wrong, fix the guide and re-port — never per-file
workarounds.

## Phases (the Bun pattern)

1. **Prep** — this guide, the tables (`OWNERSHIP.tsv`, `TYPES.tsv`, `OVERLOADS.tsv`), and the
   hand-written shared core (`crate::java`, `crate::ir`). Done.
2. **Trial** — 3 files through the loop. Done; lessons are in this v2.
3. **Port everything** — every row of `port-map.tsv`, run as a workflow. Per file: one
   implementer, two adversarial reviewers, one fixer. *The implementer doesn't review; the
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
- Scope v1: jadx-input-api, jadx-zip, jadx-dex-input, jadx-core, jadx-cli.

## Shared core API (frozen — use, never re-invent)

`crate::java` and `crate::ir` are hand-written, tested, and the only place these concepts exist.
A ported file never defines its own string, error, collection, ID or arena type. If something you
need is missing, write `todo!("needs crate::java::<X>: <what>")` and list it in your report.

| Concept | Use |
|---|---|
| `String` | `JStr` (UTF-16, lone surrogates kept). `java_cmp`, `java_hash`, `len_utf16`, `char_at`, `code_point_at`, `substring`, `index_of*`, `starts_with`, `replace`, `concat`. Native `str` order/len/slicing is forbidden on Java strings |
| `StringBuilder`, string `+` | `JStrBuilder` (`append(&JStr)`, `append_str(&str)` for literals/numbers, `append_char`) |
| `ArrayList` / `List` field | `JList<T>` (modCount; reads via slice deref; `==` is `List.equals`) |
| `Collections.emptyList()` / `singletonList(e)` / `unmodifiableList(l)`, `List.of`, `toList()` | `JList::empty_list()` / `singleton_list(e)` / `unmodifiable(v)` — mutators throw UOE exactly like the JDK |
| boxed primitive or `String` held as `Object` (`Map<Object, ..>` keys, `Object value` params) | `java::JavaBoxed` (wrapper `equals`/`hashCode`/`toString`); `instanceof Integer` → `matches!` |
| `ConcurrentHashMap` | `java::util::ConcurrentHashMap` (lookup like Java; iterating into output needs a `DIVERGENCES.md` entry) |
| for-each over a list the body may modify (directly or via calls) | `ArrayListItr` pattern in `java/list.rs` (Java's skip/CME behavior); re-read the list from its owner each step |
| `HashMap` / `HashSet` | `java::util::HashMap` / `HashSet` — Java's iteration order. Keys implement `JavaHash` |
| `hashCode` helpers | `JavaHash`, `hash::list_hash`, `hash::objects_hash`; an enum's / identity `hashCode()` folded into another hash → `hash::identity_hash_stand_in(ordinal)` |
| `LinkedHashMap` / `LinkedHashSet` | `java::util::LinkedHashMap` / `LinkedHashSet` (`shift_remove` for Java `remove`) |
| `EnumSet` | `java::util::EnumSet<E>` with `E: JavaEnum` (ordinal order) |
| `IdentityHashMap` | `java::util::IdentityMap` (insertion order; Java's is nondeterministic) |
| `TreeMap` / `TreeSet` | `BTreeMap` / `BTreeSet` with a key wrapper whose `Ord` is the Java comparator |
| `Double/Float.toString`, `Integer/Long.toHexString` | `java::fmt::*` (verified against JDK 25) |
| exceptions | `java::exceptions` (below) |
| object IDs, arenas | `ir::ids::*`, `ir::Arena` (`alloc`, `alloc_with`, `get`, `get_mut`, `get2_mut`) |
| body ID held outside its body | `ir::BodyRef<I> { mth, epoch, id }` — check `epoch` on use |
| aliased mutable non-node object (attributes, `VarNode`, value types compared with `==`) | `ir::Shared<T>` (`get()`, `ptr_eq` = Java `==`, `identity()`); attributes are `AttrRef<T>` |
| static type change of a `Shared` object (`IJadxAttribute a = commentsAttr;`, `(T) attr`) | `s.upcast(\|a\| a as _)` / `s.downcast::<T>(\|a\| a)` — same object, `ptr_eq` holds |
| root objects (`ClassNode`, `ClassInfo`, `MethodInfo`, `FieldInfo`, …) | `root.arenas.<x>s` (`RootArenas` in `ir/context.rs`): `alloc` = `new`, `[id]` = deref |
| method context | `ir::context::Ctx` (spec in `ir/context.rs`) |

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
  `MethodInlineAttr`/`FieldInitInsnAttr` hold an owned `InsnTree` (`copy_into(&InsnTree, cx)`).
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
| `static {}` initializer / static final table | `LazyLock` / `const`; checks that throw run at first use with Java's message |
| static mutable state | field on `RootNode` |
| `synchronized` | drop (single-threaded); keep a `// JAVA: synchronized(<obj>)` comment |
| `StackOverflowError` catches | port Java's explicit depth limits; large-stack threads; never emulate the JVM depth |
| stack traces in output | first line `<fqcn>: <message>` exact; frames in one fixed form (`DIVERGENCES.md`) |
| `log.warn/debug(...)` | `tracing::warn!/debug!` with the same text |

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

## Resolved questions (v2.1)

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
5. **Singleton subclass of a value type** (`EmptyAttrStorage.INSTANCE`): a kind variant on the
   value (`AttributeStorageKind::EmptyAttrStorage`); `storage == INSTANCE` → kind check; assigning
   `INSTANCE` → assigning a fresh value of that kind; overridden methods `match` on the kind. Valid
   because Java never mutates through the singleton (`AttrNode.initStorage` replaces it first).
6. **Lists returned by getters.** Internal list or `Collections.emptyList()` → `&[T]` (`&[]` for
   empty). A list living inside a `Shared` object (`AttrList` in attributes) → return the handle
   (`Option<AttrRef<AttrList<T>>>`, `None` for Java's empty list), never a snapshot; callers read via
   `get()` and don't hold the guard across calls. A new immutable list the caller stores or may
   mutate → `JList::empty_list()` / `singleton_list(e)`.
7. **Static init cycles** are ported in the order Java actually runs them. `ArgType` ↔
   `PrimitiveType`: `ArgType` always initializes first (the reverse order throws in
   `ArgType.UNKNOWN`), so `PrimitiveType.OBJECT/ARRAY.boxType` are null → `Option<ArgType>`
   (`OWNERSHIP.tsv` override). Statics → `LazyLock`, which must not re-enter itself.

## Known divergences

`DIVERGENCES.md`: Java behavior that can't be reproduced bit-for-bit, with the Java site and the
Rust behavior. The test phase decides how comparisons treat them; implementers don't mask output.

## Decisions

1. Single-threaded first (jadx's tests force 1 thread); unit slots allow `Sync` later.
2. Scopes: root / unit / MethodBody / detached, as above; attributes are shared handles.
3. Test inputs: `tests/inputs/` (808 cases, 757 DEX) + `tests/java-baseline.tsv`.
