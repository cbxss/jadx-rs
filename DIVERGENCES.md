# Known divergences from Java jadx

One entry per Java site: Java behavior → Rust behavior. The test phase decides how comparisons
treat each one; implementers don't mask output on their own. Add entries as they are found.

| Java site | Java behavior | Rust port |
|---|---|---|
| `Utils.getStackTrace`, `CodeGenUtils.addError` | JVM stack frames printed into output | first line `<fqcn>: <message>` exact; frames in one fixed form |
| `StackOverflowError` catches (19 sites, e.g. `TypeInferenceVisitor`, `LoopRegionVisitor`) | depth depends on JVM thread stack (`-Xss`) | Java's explicit limits ported; large-stack threads; no SOE emulation |
| `ClassNode.deepUnload` → `load(clsData, true)` | new Method/Field objects; other holders keep old ones | reload into the same `MethodId`/`FieldId` slots; stale holders see the fresh node |
| `FieldReplaceAttr.replaceObj`, `EnumClassAttr.EnumField.constrInsn` | object refs into another body stay valid after its unload/reload | `(MethodId, epoch, id)`; use after reload is an error |
| hash collections keyed by identity/enum hash and iterated (`OWNERSHIP.tsv` flags `HASH_KEY_*IDENTITY*`, `ITERATED_JAVA_NONDET`; `AttributeStorage.getAttributeStrings`; `toString` sorts and is deterministic) | order varies per JVM run | deterministic order; documented per site when ported |
| `Enum.hashCode` / `Object.hashCode` folded into a value hash (e.g. `ArgType.hashCode` over `PrimitiveType`) | identity hash, varies per JVM run | `hash::identity_hash_stand_in(ordinal)`: deterministic; affects only iteration order of maps keyed by such values |
| `ConcurrentHashMap` iteration (`ConstStorage.ValueStorage.values`) | CHM bucket order after `transfer` | `java::util::HashMap` order; current sites only look up / `removeIf` (order-independent) |
