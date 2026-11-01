// Generates TYPES.tsv and OWNERSHIP.tsv from the jadx Java sources using JavaParser.
//
// Run:  java -cp ~/.m2/repository/com/github/javaparser/javaparser-core/3.27.0/javaparser-core-3.27.0.jar \
//         tools/ownership/OwnershipGen.java ~/Code/jadx .
//
// The scope/rust columns apply the rules in PORTING.md "Object graph and ownership". They are a
// draft for review: reviewers correct rows by hand, then the table is frozen.

import com.github.javaparser.JavaParser;
import com.github.javaparser.ParserConfiguration;
import com.github.javaparser.ast.CompilationUnit;
import com.github.javaparser.ast.Modifier;
import com.github.javaparser.ast.body.*;
import com.github.javaparser.ast.type.*;

import java.io.PrintWriter;
import java.nio.file.*;
import java.util.*;
import java.util.stream.*;

public class OwnershipGen {
	static final String[] MODULES = {
			"jadx-plugins/jadx-input-api", "jadx-commons/jadx-zip", "jadx-plugins/jadx-dex-input", "jadx-core", "jadx-cli" };

	static class Cls {
		String fqcn, simple, module, kind, src;
		List<String> supers = new ArrayList<>(); // simple names of extends + implements
		Set<String> overrides = new TreeSet<>(); // equals/hashCode/compareTo/toString
		List<FieldDeclaration> fields = new ArrayList<>();
	}

	static final Map<String, Cls> byFqcn = new LinkedHashMap<>();
	static final Map<String, List<Cls>> bySimple = new HashMap<>();

	// Arena scopes from PORTING.md
	static final Map<String, String> ROOT_IDS = Map.of(
			"ClassNode", "ClassId", "MethodNode", "MethodId", "FieldNode", "FieldId", "PackageNode", "PackageId",
			"ClassInfo", "ClassInfoId", "MethodInfo", "MethodInfoId", "FieldInfo", "FieldInfoId");
	static final Map<String, String> BODY_IDS = new LinkedHashMap<>();
	static {
		BODY_IDS.put("BlockNode", "BlockId");
		BODY_IDS.put("InsnNode", "InsnId");
		BODY_IDS.put("InsnArg", "ArgId");
		BODY_IDS.put("SSAVar", "SsaVarId");
		BODY_IDS.put("IContainer", "Container");
		BODY_IDS.put("LoopInfo", "LoopId");
		BODY_IDS.put("ExceptionHandler", "HandlerId");
	}
	static final Map<String, String> UNIT_IDS = Map.of("CodeVar", "CodeVarId");

	public static void main(String[] args) throws Exception {
		Path jadx = Path.of(args[0]);
		Path out = Path.of(args[1]);
		JavaParser parser = new JavaParser(new ParserConfiguration()
				.setLanguageLevel(ParserConfiguration.LanguageLevel.JAVA_17));
		for (String mod : MODULES) {
			Path src = jadx.resolve(mod).resolve("src/main/java");
			List<Path> files;
			try (Stream<Path> s = Files.walk(src)) {
				files = s.filter(p -> p.toString().endsWith(".java")).sorted().collect(Collectors.toList());
			}
			for (Path f : files) {
				var res = parser.parse(f);
				if (!res.isSuccessful() || res.getResult().isEmpty()) {
					System.err.println("PARSE FAIL " + f + " " + res.getProblems());
					continue;
				}
				CompilationUnit cu = res.getResult().get();
				String pkg = cu.getPackageDeclaration().map(p -> p.getNameAsString()).orElse("");
				String rel = jadx.relativize(f).toString();
				for (TypeDeclaration<?> td : cu.getTypes()) {
					collect(td, pkg, mod, rel);
				}
			}
		}
		writeTypes(out.resolve("TYPES.tsv"));
		writeFields(out.resolve("OWNERSHIP.tsv"));
	}

	static void collect(TypeDeclaration<?> td, String prefix, String mod, String src) {
		Cls c = new Cls();
		c.simple = td.getNameAsString();
		c.fqcn = prefix.isEmpty() ? c.simple : prefix + "." + c.simple;
		c.module = mod;
		c.src = src;
		if (td instanceof ClassOrInterfaceDeclaration cid) {
			c.kind = cid.isInterface() ? "interface" : (cid.isAbstract() ? "abstract class" : "class");
			cid.getExtendedTypes().forEach(t -> c.supers.add(t.getNameAsString()));
			cid.getImplementedTypes().forEach(t -> c.supers.add(t.getNameAsString()));
		} else if (td instanceof EnumDeclaration ed) {
			c.kind = "enum";
			ed.getImplementedTypes().forEach(t -> c.supers.add(t.getNameAsString()));
		} else if (td instanceof RecordDeclaration rd) {
			c.kind = "record";
			rd.getImplementedTypes().forEach(t -> c.supers.add(t.getNameAsString()));
		} else {
			c.kind = "annotation";
		}
		for (MethodDeclaration md : td.getMethods()) {
			String n = md.getNameAsString();
			if (Set.of("equals", "hashCode", "compareTo", "toString").contains(n) && !md.isStatic()) {
				c.overrides.add(n);
			}
		}
		for (FieldDeclaration fd : td.getFields()) {
			if (!fd.isStatic()) {
				c.fields.add(fd);
			}
		}
		byFqcn.put(c.fqcn, c);
		bySimple.computeIfAbsent(c.simple, k -> new ArrayList<>()).add(c);
		for (BodyDeclaration<?> m : td.getMembers()) {
			if (m instanceof TypeDeclaration<?> inner) {
				collect(inner, c.fqcn, mod, src);
			}
		}
	}

	static Cls resolve(String simple) {
		List<Cls> l = bySimple.get(simple);
		return l == null ? null : l.get(0);
	}

	/** Simple names of the class and all its jadx-defined ancestors (extends + implements, transitive). */
	static Set<String> ancestors(String simple) {
		Set<String> seen = new LinkedHashSet<>();
		Deque<String> q = new ArrayDeque<>(List.of(simple));
		while (!q.isEmpty()) {
			String s = q.poll();
			if (!seen.add(s)) {
				continue;
			}
			for (Cls c : bySimple.getOrDefault(s, List.of())) {
				q.addAll(c.supers);
			}
		}
		return seen;
	}

	static String extendsChain(Cls c) {
		List<String> chain = new ArrayList<>();
		Cls cur = c;
		Set<String> seen = new HashSet<>();
		while (cur != null && seen.add(cur.simple)) {
			// first super that is a class (not interface) defined in jadx
			Cls next = null;
			for (String s : cur.supers) {
				Cls r = resolve(s);
				if (r != null && !r.kind.equals("interface")) {
					next = r;
					break;
				}
			}
			if (next == null) {
				break;
			}
			chain.add(next.simple);
			cur = next;
		}
		return String.join(" > ", chain);
	}

	static boolean isAttr(String simple) {
		return ancestors(simple).contains("IJadxAttribute");
	}

	static boolean isPinned(String simple) {
		return ancestors(simple).contains("PinnedAttribute");
	}

	/** Scope of a jadx type: root / body / unit / attr / pinned-attr / argtype / value / external. */
	static String scopeOf(String simple) {
		Set<String> anc = ancestors(simple);
		for (String k : ROOT_IDS.keySet()) {
			if (anc.contains(k)) {
				return "root";
			}
		}
		for (String k : BODY_IDS.keySet()) {
			if (anc.contains(k)) {
				return "body";
			}
		}
		if (anc.contains("CodeVar")) {
			return "unit";
		}
		if (anc.contains("ArgType")) {
			return "argtype";
		}
		if (isPinned(simple)) {
			return "pinned-attr";
		}
		if (isAttr(simple)) {
			return "attr";
		}
		return resolve(simple) != null ? "value" : "external";
	}

	static String idFor(String simple) {
		Set<String> anc = ancestors(simple);
		for (var e : ROOT_IDS.entrySet()) {
			if (anc.contains(e.getKey())) {
				return e.getValue();
			}
		}
		for (var e : BODY_IDS.entrySet()) {
			if (anc.contains(e.getKey())) {
				return e.getValue();
			}
		}
		for (var e : UNIT_IDS.entrySet()) {
			if (anc.contains(e.getKey())) {
				return e.getValue();
			}
		}
		if (isAttr(simple) && !anc.contains("ArgType")) {
			return "AttrId";
		}
		return null;
	}

	static final Map<String, String> PRIM = Map.ofEntries(
			Map.entry("int", "i32"), Map.entry("long", "i64"), Map.entry("short", "i16"), Map.entry("byte", "i8"),
			Map.entry("char", "u16"), Map.entry("boolean", "bool"), Map.entry("float", "f32"), Map.entry("double", "f64"),
			Map.entry("Integer", "i32"), Map.entry("Long", "i64"), Map.entry("Short", "i16"), Map.entry("Byte", "i8"),
			Map.entry("Character", "u16"), Map.entry("Boolean", "bool"), Map.entry("Float", "f32"),
			Map.entry("Double", "f64"), Map.entry("String", "JStr"), Map.entry("CharSequence", "JStr"));
	static final Map<String, String> COLL = Map.ofEntries(
			Map.entry("List", "Vec"), Map.entry("ArrayList", "Vec"), Map.entry("LinkedList", "VecDeque"),
			Map.entry("Collection", "Vec"), Map.entry("Iterable", "Vec"), Map.entry("Deque", "VecDeque"),
			Map.entry("ArrayDeque", "VecDeque"), Map.entry("Queue", "VecDeque"), Map.entry("Stack", "Vec"),
			Map.entry("Set", "java_util::HashSet"), Map.entry("HashSet", "java_util::HashSet"),
			Map.entry("LinkedHashSet", "IndexSet"), Map.entry("TreeSet", "BTreeSet/*java cmp key*/"),
			Map.entry("SortedSet", "BTreeSet/*java cmp key*/"), Map.entry("NavigableSet", "BTreeSet/*java cmp key*/"),
			Map.entry("EnumSet", "EnumSet"),
			Map.entry("Map", "java_util::HashMap"), Map.entry("HashMap", "java_util::HashMap"),
			Map.entry("LinkedHashMap", "IndexMap"), Map.entry("TreeMap", "BTreeMap/*java cmp key*/"),
			Map.entry("SortedMap", "BTreeMap/*java cmp key*/"), Map.entry("NavigableMap", "BTreeMap/*java cmp key*/"),
			Map.entry("EnumMap", "EnumMap"), Map.entry("IdentityHashMap", "IdentityMap"),
			Map.entry("ConcurrentHashMap", "java_util::ConcurrentHashMap"),
			Map.entry("ConcurrentMap", "java_util::ConcurrentHashMap"), Map.entry("WeakHashMap", "WeakMap/*review*/"),
			Map.entry("Optional", "Option"), Map.entry("AtomicInteger", "AtomicI32"), Map.entry("AtomicLong", "AtomicI64"),
			Map.entry("AtomicBoolean", "AtomicBool"), Map.entry("AtomicReference", "AtomicRef/*review*/"));

	/** Collected while mapping one field: referenced jadx type scopes. */
	static Set<String> refScopes;

	static String rust(Type t) {
		if (t.isPrimitiveType()) {
			return PRIM.get(t.asString());
		}
		if (t.isArrayType()) {
			return "Box<[" + rust(t.asArrayType().getComponentType()) + "]>";
		}
		if (t.isWildcardType()) {
			return t.asWildcardType().getExtendedType().map(OwnershipGen::rust)
					.or(() -> t.asWildcardType().getSuperType().map(OwnershipGen::rust)).orElse("/*?*/");
		}
		if (!t.isClassOrInterfaceType()) {
			return t.asString();
		}
		ClassOrInterfaceType ct = t.asClassOrInterfaceType();
		String name = ct.getNameAsString();
		List<Type> targs = ct.getTypeArguments().map(ArrayList<Type>::new).orElse(new ArrayList<>());
		if (PRIM.containsKey(name)) {
			return PRIM.get(name);
		}
		if (name.equals("Object")) {
			return "/*Object: enum of actual uses*/";
		}
		if (name.equals("BitSet")) {
			return "BitSet";
		}
		if (COLL.containsKey(name)) {
			String args = targs.stream().map(OwnershipGen::rust).collect(Collectors.joining(", "));
			return COLL.get(name) + (args.isEmpty() ? "" : "<" + args + ">");
		}
		String scope = scopeOf(name);
		refScopes.add(scope);
		if (scope.equals("argtype")) {
			return "ArgType";
		}
		String id = idFor(name);
		if (id != null) {
			return id;
		}
		if (name.equals("RootNode")) {
			return "/*&RootNode param*/";
		}
		String args = targs.stream().map(OwnershipGen::rust).collect(Collectors.joining(", "));
		return name + (args.isEmpty() ? "" : "<" + args + ">");
	}

	static void writeTypes(Path p) throws Exception {
		try (PrintWriter w = new PrintWriter(Files.newBufferedWriter(p))) {
			w.println("class\tkind\tmodule\tsource\textends_chain\tscope\tpinned\toverrides\tinstance_fields");
			for (Cls c : byFqcn.values()) {
				w.println(String.join("\t", c.fqcn, c.kind, c.module, c.src, extendsChain(c), scopeOf(c.simple),
						isPinned(c.simple) ? "yes" : "", String.join(",", c.overrides), String.valueOf(c.fields.size())));
			}
		}
	}

	static void writeFields(Path p) throws Exception {
		try (PrintWriter w = new PrintWriter(Files.newBufferedWriter(p))) {
			w.println("class\tfield\tjava_type\tannotations\tfinal\tinitialized\tnullable\towner_scope\tpinned_owner"
					+ "\textends_chain\trust\tref_scopes\telem_overrides\tflags");
			for (Cls c : byFqcn.values()) {
				String ownerScope = scopeOf(c.simple);
				boolean pinned = isPinned(c.simple);
				String text = null;
				for (FieldDeclaration fd : c.fields) {
					for (VariableDeclarator v : fd.getVariables()) {
						if (text == null) {
							text = readQuiet(c.src);
						}
						String n = v.getNameAsString();
						String annots = fd.getAnnotations().stream().map(a -> "@" + a.getNameAsString())
								.collect(Collectors.joining(" "));
						boolean nullable = annots.contains("@Nullable") || text.matches(
								"(?s).*\\b(this\\.)?" + n + "\\s*(==|!=)\\s*null\\b.*")
								|| text.matches("(?s).*\\b(this\\.)?" + n + "\\s*=\\s*null\\s*;.*");
						refScopes = new TreeSet<>();
						String rust = rust(v.getType());
						if (nullable) {
							rust = "Option<" + rust + ">";
						}
						List<String> flags = new ArrayList<>();
						if (pinned && refScopes.contains("body")) {
							flags.add("PINNED_HOLDS_BODY->detached");
						}
						if (!ownerScope.equals("body") && !ownerScope.equals("unit") && !ownerScope.equals("attr")
								&& refScopes.contains("body")) {
							flags.add("BODY_REF_FROM_" + ownerScope.toUpperCase().replace('-', '_'));
						}
						if (rust.contains("Object:")) {
							flags.add("OBJECT_TYPE");
						}
						if (rust.contains("java cmp key")) {
							flags.add("SORTED_NEEDS_JAVA_CMP");
						}
						if (rust.contains("java_util::Hash")) {
							flags.add("HASH_ORDER");
						}
						// element types' equals/hashCode/compareTo overrides (for collection semantics)
						Set<String> elemOv = new TreeSet<>();
						v.getType().findAll(ClassOrInterfaceType.class).forEach(ct -> {
							Cls r = resolve(ct.getNameAsString());
							if (r != null && !r.overrides.isEmpty()) {
								elemOv.add(r.simple + ":" + String.join("+", r.overrides));
							}
						});
						w.println(String.join("\t", c.fqcn, n, v.getType().asString(), annots,
								fd.isFinal() ? "final" : "", v.getInitializer().isPresent() ? "init" : "",
								nullable ? "nullable" : "", ownerScope, pinned ? "yes" : "", extendsChain(c), rust,
								String.join(",", refScopes), String.join(" ", elemOv), String.join(",", flags)));
					}
				}
			}
		}
	}

	static String readQuiet(String rel) {
		try {
			return Files.readString(Path.of(System.getProperty("jadx.root", System.getenv("HOME") + "/Code/jadx"), rel));
		} catch (Exception e) {
			return "";
		}
	}
}
