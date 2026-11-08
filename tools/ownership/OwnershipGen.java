// Generates TYPES.tsv and OWNERSHIP.tsv from the jadx Java sources using JavaParser.
//
// Run: tools/ownership/run.sh   (or see the java command there)
//
// Rules follow PORTING.md "Object graph and ownership". Heuristic output is corrected by
// tools/ownership/overrides.tsv (applied last). Fix rules here or rows there; never hand-edit
// the generated TSVs.

import com.github.javaparser.JavaParser;
import com.github.javaparser.ParserConfiguration;
import com.github.javaparser.ast.CompilationUnit;
import com.github.javaparser.ast.ImportDeclaration;
import com.github.javaparser.ast.Node;
import com.github.javaparser.ast.body.*;
import com.github.javaparser.ast.expr.*;
import com.github.javaparser.ast.stmt.*;
import com.github.javaparser.ast.type.*;

import java.io.PrintWriter;
import java.nio.file.*;
import java.util.*;
import java.util.stream.*;

public class OwnershipGen {
	static final String[] MODULES = {
			"jadx-plugins/jadx-input-api", "jadx-commons/jadx-zip", "jadx-plugins/jadx-dex-input", "jadx-core", "jadx-cli",
			"jadx-plugins/jadx-java-input", "jadx-plugins/jadx-xapk-input", "jadx-plugins/jadx-rename-mappings",
			"jadx-plugins/jadx-aab-input", "jadx-commons/jadx-analysis" };

	static class Cls {
		String fqcn, simple, pkg, module, kind, src;
		Cls enclosing;
		TypeDeclaration<?> td;
		CompilationUnit cu;
		List<ClassOrInterfaceType> superTypes = new ArrayList<>();
		List<Cls> supers; // resolved lazily
		List<Cls> subs = new ArrayList<>();
		Map<String, String> eq = new TreeMap<>(); // method -> java | identity | identity-mixed
		List<VariableDeclarator> fields = new ArrayList<>();
	}

	static final Map<String, Cls> byFqcn = new LinkedHashMap<>();

	// ---------- categories (ordered: first match wins) ----------
	static final LinkedHashMap<String, String[]> CATEGORY = new LinkedHashMap<>(); // ancestor fqcn suffix -> {scope, rust}
	static {
		cat("dex.nodes.RootNode", "root", "/*&RootNode param*/");
		cat("dex.nodes.ClassNode", "root", "ClassId");
		cat("dex.nodes.MethodNode", "root", "MethodId");
		cat("dex.nodes.FieldNode", "root", "FieldId");
		cat("dex.nodes.PackageNode", "root", "PackageId");
		cat("dex.info.ClassInfo", "root", "ClassInfoId");
		cat("dex.info.MethodInfo", "root", "MethodInfoId");
		cat("dex.info.FieldInfo", "root", "FieldInfoId");
		cat("clsp.ClspClass", "root", "ClspClassId");
		cat("clsp.ClspMethod", "root", "ClspMethodId");
		cat("dex.nodes.BlockNode", "body", "BlockId");
		cat("dex.nodes.InsnNode", "body", "InsnId");
		cat("dex.instructions.args.InsnArg", "body", "ArgId");
		cat("dex.instructions.args.SSAVar", "body", "SsaVarId");
		cat("dex.nodes.IRegion", "body", "RegionId");
		cat("dex.nodes.InsnContainer", "body", "InsnContainerId");
		cat("dex.attributes.nodes.LoopInfo", "body", "LoopId");
		cat("dex.trycatch.ExceptionHandler", "body", "HandlerId");
		cat("dex.trycatch.TryCatchBlockAttr", "body", "TryBlockId");
		cat("dex.regions.conditions.IfCondition", "body", "CondId");
		cat("dex.regions.conditions.Compare", "body", "CompareId");
		cat("dex.instructions.args.CodeVar", "unit", "CodeVarId");
		cat("dex.instructions.args.ArgType", "argtype", "ArgType");
	}

	static void cat(String suffix, String scope, String rust) {
		CATEGORY.put("jadx.core." + suffix, new String[] { scope, rust });
	}

	// Interfaces mapped to a named enum of references (implementors span categories).
	static final Map<String, String> IFACE_ENUM = new LinkedHashMap<>();
	static {
		IFACE_ENUM.put("jadx.core.dex.nodes.IContainer", "Container");
		IFACE_ENUM.put("jadx.core.dex.nodes.IBlock", "BlockRef");
		IFACE_ENUM.put("jadx.core.dex.nodes.IMethodDetails", "MethodDetails");
		IFACE_ENUM.put("jadx.api.metadata.ICodeNodeRef", "CodeNodeRef");
		IFACE_ENUM.put("jadx.core.dex.nodes.IFieldInfoRef", "FieldInfoRef");
	}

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
					throw new IllegalStateException("parse failed: " + f + " " + res.getProblems());
				}
				CompilationUnit cu = res.getResult().get();
				String pkg = cu.getPackageDeclaration().map(p -> p.getNameAsString()).orElse("");
				for (TypeDeclaration<?> td : cu.getTypes()) {
					collect(td, cu, pkg, null, mod, jadx.relativize(f).toString());
				}
			}
		}
		for (Cls c : byFqcn.values()) {
			for (Cls s : supers(c)) {
				s.subs.add(c);
			}
		}
		Map<String, String[]> overrides = readOverrides(out.resolve("tools/ownership/overrides.tsv"));
		writeTypes(out.resolve("TYPES.tsv"), overrides);
		writeFields(out.resolve("OWNERSHIP.tsv"), overrides);
		writeOverloads(out.resolve("OVERLOADS.tsv"));
	}

	// ---------- overload naming ----------
	static String snake(String n) {
		return n.replaceAll("([a-z0-9])([A-Z])", "$1_$2").replaceAll("([A-Z])([A-Z][a-z])", "$1_$2").toLowerCase();
	}

	static String paramSuffix(Parameter p) {
		Type t = p.getType();
		String arr = "";
		while (t.isArrayType()) {
			arr += "_arr";
			t = t.asArrayType().getComponentType();
		}
		String base = t.isClassOrInterfaceType() ? t.asClassOrInterfaceType().getNameAsString() : t.asString();
		return snake(base) + arr + (p.isVarArgs() ? "_varargs" : "");
	}

	static String signature(CallableDeclaration<?> m) {
		return m.getParameters().stream().map(OwnershipGen::paramSuffix).collect(Collectors.joining("_"));
	}

	/**
	 * Java overloads -> one fixed Rust name. A method name is overloaded if the class hierarchy
	 * (all ancestors and descendants) declares it with more than one parameter signature. Then
	 * the zero-parameter variant keeps the plain name and the others get `_<param types>`.
	 * Constructors: `new` / `new_<param types>`. Same signature => same name across the hierarchy.
	 */
	static void writeOverloads(Path p) throws Exception {
		try (PrintWriter w = new PrintWriter(Files.newBufferedWriter(p))) {
			w.println("class\tjava_method\tparams\trust_name");
			for (Cls c : byFqcn.values()) {
				Set<Cls> family = new LinkedHashSet<>(ancestors(c));
				family.addAll(descendants(c));
				Map<String, Set<String>> sigs = new HashMap<>();
				for (Cls f : family) {
					for (MethodDeclaration md : f.td.getMethods()) {
						sigs.computeIfAbsent(md.getNameAsString(), k -> new TreeSet<>()).add(signature(md));
					}
				}
				for (MethodDeclaration md : c.td.getMethods()) {
					String n = md.getNameAsString();
					if (sigs.get(n).size() < 2) {
						continue;
					}
					String sig = signature(md);
					String rust = snake(n) + (sig.isEmpty() ? "" : "_" + sig);
					w.println(String.join("\t", c.fqcn, n, md.getParameters().toString(), rust));
				}
				List<ConstructorDeclaration> ctors = c.td.getConstructors();
				if (ctors.size() > 1) {
					for (ConstructorDeclaration cd : ctors) {
						String sig = signature(cd);
						w.println(String.join("\t", c.fqcn, "<init>", cd.getParameters().toString(),
								sig.isEmpty() ? "new" : "new_" + sig));
					}
				}
			}
		}
	}

	static void collect(TypeDeclaration<?> td, CompilationUnit cu, String pkg, Cls enclosing, String mod, String src) {
		Cls c = new Cls();
		c.simple = td.getNameAsString();
		c.fqcn = (enclosing != null ? enclosing.fqcn : pkg) + (pkg.isEmpty() && enclosing == null ? "" : ".") + c.simple;
		c.pkg = pkg;
		c.enclosing = enclosing;
		c.module = mod;
		c.src = src;
		c.td = td;
		c.cu = cu;
		if (td instanceof ClassOrInterfaceDeclaration cid) {
			c.kind = cid.isInterface() ? "interface" : (cid.isAbstract() ? "abstract class" : "class");
			c.superTypes.addAll(cid.getExtendedTypes());
			c.superTypes.addAll(cid.getImplementedTypes());
		} else if (td instanceof EnumDeclaration ed) {
			c.kind = "enum";
			c.superTypes.addAll(ed.getImplementedTypes());
		} else if (td instanceof RecordDeclaration rd) {
			c.kind = "record";
			c.superTypes.addAll(rd.getImplementedTypes());
		} else {
			c.kind = "annotation";
		}
		for (MethodDeclaration md : td.getMethods()) {
			String n = md.getNameAsString();
			if (md.isStatic() || !Set.of("equals", "hashCode", "compareTo").contains(n)) {
				continue;
			}
			c.eq.put(n, eqKind(md));
		}
		for (FieldDeclaration fd : td.getFields()) {
			if (!fd.isStatic()) {
				c.fields.addAll(fd.getVariables());
			}
		}
		byFqcn.put(c.fqcn, c);
		for (BodyDeclaration<?> m : td.getMembers()) {
			if (m instanceof TypeDeclaration<?> inner) {
				collect(inner, cu, pkg, c, mod, src);
			}
		}
	}

	/** java = own logic; identity = only delegates to super (Object); identity-mixed = mixes super.hashCode(). */
	static String eqKind(MethodDeclaration md) {
		var body = md.getBody();
		if (body.isEmpty()) {
			return "abstract";
		}
		List<Statement> st = body.get().getStatements();
		if (st.size() == 1 && st.get(0) instanceof ReturnStmt r && r.getExpression().isPresent()
				&& r.getExpression().get() instanceof MethodCallExpr mc && mc.getScope().isPresent()
				&& mc.getScope().get() instanceof SuperExpr) {
			return "identity";
		}
		boolean mixesSuper = body.get().findAll(MethodCallExpr.class).stream()
				.anyMatch(mc -> mc.getScope().isPresent() && mc.getScope().get() instanceof SuperExpr);
		return mixesSuper ? "identity-mixed" : "java";
	}

	// ---------- name resolution (imports, enclosing scopes, same package) ----------
	static Cls resolve(String name, Cls ctx) {
		String first = name.contains(".") ? name.substring(0, name.indexOf('.')) : name;
		String rest = name.contains(".") ? name.substring(name.indexOf('.')) : "";
		Cls base = resolveSimple(first, ctx);
		if (base == null) {
			return byFqcn.get(name); // already fully qualified
		}
		return rest.isEmpty() ? base : byFqcn.get(base.fqcn + rest);
	}

	static Cls resolveSimple(String n, Cls ctx) {
		// self, enclosing types and their nested members (and inherited nested members)
		for (Cls e = ctx; e != null; e = e.enclosing) {
			if (e.simple.equals(n)) {
				return e;
			}
			Cls nested = byFqcn.get(e.fqcn + "." + n);
			if (nested != null) {
				return nested;
			}
		}
		CompilationUnit cu = ctx.cu;
		for (ImportDeclaration imp : cu.getImports()) {
			if (!imp.isAsterisk() && !imp.isStatic() && imp.getName().getIdentifier().equals(n)) {
				return byFqcn.get(imp.getNameAsString());
			}
		}
		Cls samePkg = byFqcn.get(ctx.pkg + "." + n);
		if (samePkg != null) {
			return samePkg;
		}
		for (ImportDeclaration imp : cu.getImports()) {
			if (imp.isAsterisk() && !imp.isStatic()) {
				Cls c = byFqcn.get(imp.getNameAsString() + "." + n);
				if (c != null) {
					return c;
				}
			}
		}
		return null;
	}

	static List<Cls> supers(Cls c) {
		if (c.supers == null) {
			c.supers = new ArrayList<>();
			for (ClassOrInterfaceType t : c.superTypes) {
				Cls r = resolve(t.getNameWithScope(), c.enclosing != null ? c.enclosing : c);
				if (r == null) {
					r = resolve(t.getNameWithScope(), c);
				}
				if (r != null && r != c) {
					c.supers.add(r);
				}
			}
		}
		return c.supers;
	}

	static Set<Cls> ancestors(Cls c) {
		Set<Cls> seen = new LinkedHashSet<>();
		Deque<Cls> q = new ArrayDeque<>(List.of(c));
		while (!q.isEmpty()) {
			Cls s = q.poll();
			if (seen.add(s)) {
				q.addAll(supers(s));
			}
		}
		return seen;
	}

	static Set<Cls> descendants(Cls c) {
		Set<Cls> seen = new LinkedHashSet<>();
		Deque<Cls> q = new ArrayDeque<>(List.of(c));
		while (!q.isEmpty()) {
			Cls s = q.poll();
			if (seen.add(s)) {
				q.addAll(s.subs);
			}
		}
		return seen;
	}

	static boolean isA(Cls c, String fqcn) {
		return ancestors(c).stream().anyMatch(a -> a.fqcn.equals(fqcn));
	}

	static String extendsChain(Cls c) {
		List<String> chain = new ArrayList<>();
		Set<Cls> seen = new HashSet<>();
		Cls cur = c;
		while (cur != null && seen.add(cur)) {
			Cls next = supers(cur).stream().filter(s -> !s.kind.equals("interface")).findFirst().orElse(null);
			if (next != null) {
				chain.add(next.simple);
			}
			cur = next;
		}
		return String.join(" > ", chain);
	}

	/** {scope, rust} of a jadx type. */
	static String[] category(Cls c) {
		if (IFACE_ENUM.containsKey(c.fqcn)) {
			return new String[] { "ref-enum", IFACE_ENUM.get(c.fqcn) };
		}
		for (var e : CATEGORY.entrySet()) {
			if (isA(c, e.getKey())) {
				return e.getValue();
			}
		}
		if (isA(c, "jadx.api.plugins.input.data.attributes.IJadxAttrType")) {
			return new String[] { "value", "AttrTypeKey" };
		}
		if (isA(c, "jadx.api.plugins.input.data.attributes.IJadxAttribute")) {
			boolean pinned = isA(c, "jadx.api.plugins.input.data.attributes.PinnedAttribute");
			// immutable values with Java equals are plain values, not shared attribute objects
			boolean mutable = c.fields.stream().anyMatch(v -> !isFinal(v)) || !c.eq.containsKey("equals")
					|| c.kind.equals("interface") || c.kind.equals("abstract class");
			if (!mutable) {
				return new String[] { pinned ? "pinned-attr" : "attr-value", c.simple };
			}
			return new String[] { pinned ? "pinned-attr" : "attr", "AttrRef<" + c.simple + ">" };
		}
		return new String[] { "value", null };
	}

	static boolean isFinal(VariableDeclarator v) {
		return v.getParentNode().map(p -> ((FieldDeclaration) p).isFinal()).orElse(false);
	}

	/** Effective equality semantics of a type across its whole subtype tree. */
	static String equality(Cls c) {
		if (c.kind.equals("enum")) {
			return "enum(identity-hash)";
		}
		Set<String> kinds = new TreeSet<>();
		for (Cls d : descendants(c)) {
			if (d.kind.equals("interface")) {
				continue;
			}
			String own = null;
			for (Cls a : ancestors(d)) { // nearest declaration wins (ancestors are BFS from d)
				if (a.eq.containsKey("hashCode") || a.eq.containsKey("equals")) {
					own = a.eq.getOrDefault("hashCode", a.eq.get("equals"));
					break;
				}
			}
			kinds.add(own == null ? "identity" : own);
		}
		kinds.remove("abstract");
		return kinds.isEmpty() ? "identity" : String.join("|", kinds);
	}

	// ---------- type mapping ----------
	static final Map<String, String> PRIM = Map.ofEntries(
			Map.entry("int", "i32"), Map.entry("long", "i64"), Map.entry("short", "i16"), Map.entry("byte", "i8"),
			Map.entry("char", "u16"), Map.entry("boolean", "bool"), Map.entry("float", "f32"), Map.entry("double", "f64"));
	static final Map<String, String> BOXED = Map.ofEntries(
			Map.entry("Integer", "i32"), Map.entry("Long", "i64"), Map.entry("Short", "i16"), Map.entry("Byte", "i8"),
			Map.entry("Character", "u16"), Map.entry("Boolean", "bool"), Map.entry("Float", "f32"),
			Map.entry("Double", "f64"));
	static final Map<String, String> COLL = Map.ofEntries(
			Map.entry("List", "Vec"), Map.entry("ArrayList", "Vec"), Map.entry("LinkedList", "VecDeque"),
			Map.entry("CopyOnWriteArrayList", "Vec"), Map.entry("Collection", "Vec"), Map.entry("Iterable", "Vec"),
			Map.entry("Deque", "VecDeque"), Map.entry("ArrayDeque", "VecDeque"), Map.entry("Queue", "VecDeque"),
			Map.entry("Stack", "Vec"), Map.entry("PriorityQueue", "BinaryHeap/*java cmp*/"),
			Map.entry("Set", "java_util::HashSet"), Map.entry("HashSet", "java_util::HashSet"),
			Map.entry("LinkedHashSet", "IndexSet"), Map.entry("TreeSet", "BTreeSet/*java cmp*/"),
			Map.entry("SortedSet", "BTreeSet/*java cmp*/"), Map.entry("NavigableSet", "BTreeSet/*java cmp*/"),
			Map.entry("EnumSet", "EnumSet"),
			Map.entry("Map", "java_util::HashMap"), Map.entry("HashMap", "java_util::HashMap"),
			Map.entry("LinkedHashMap", "IndexMap"), Map.entry("TreeMap", "BTreeMap/*java cmp*/"),
			Map.entry("SortedMap", "BTreeMap/*java cmp*/"), Map.entry("NavigableMap", "BTreeMap/*java cmp*/"),
			Map.entry("EnumMap", "EnumMap"), Map.entry("IdentityHashMap", "IdentityMap"),
			Map.entry("ConcurrentHashMap", "java_util::ConcurrentHashMap"),
			Map.entry("ConcurrentMap", "java_util::ConcurrentHashMap"), Map.entry("WeakHashMap", "WeakMap/*review*/"),
			Map.entry("Optional", "Option"), Map.entry("AtomicInteger", "AtomicI32"), Map.entry("AtomicLong", "AtomicI64"),
			Map.entry("AtomicBoolean", "AtomicBool"), Map.entry("AtomicReference", "AtomicRef/*review*/"));
	static final Set<String> FUNC = Set.of("Function", "BiFunction", "Predicate", "BiPredicate", "Supplier",
			"Consumer", "BiConsumer", "Runnable", "Callable", "UnaryOperator", "BinaryOperator", "Comparator",
			"ToIntFunction", "IntFunction");

	static class Ctx {
		Cls owner;
		Set<String> refScopes = new TreeSet<>();
		List<String> notes = new ArrayList<>();
	}

	static String rust(Type t, Ctx x, String concreteOuter) {
		if (t.isPrimitiveType()) {
			return PRIM.get(t.asString());
		}
		if (t.isArrayType()) {
			return "Box<[" + rust(t.asArrayType().getComponentType(), x, null) + "]>";
		}
		if (t.isWildcardType()) {
			var w = t.asWildcardType();
			return w.getExtendedType().map(e -> rust(e, x, null))
					.or(() -> w.getSuperType().map(e -> rust(e, x, null))).orElse("/*?*/");
		}
		if (!t.isClassOrInterfaceType()) {
			return t.asString();
		}
		ClassOrInterfaceType ct = t.asClassOrInterfaceType();
		String name = ct.getNameAsString();
		List<Type> targs = ct.getTypeArguments().map(ArrayList<Type>::new).orElse(new ArrayList<>());
		String args = targs.stream().map(a -> rust(a, x, null)).collect(Collectors.joining(", "));
		if (name.equals("String") || name.equals("CharSequence")) {
			return "JStr";
		}
		if (BOXED.containsKey(name)) {
			return BOXED.get(name);
		}
		if (name.equals("Object")) {
			x.notes.add("OBJECT_TYPE");
			return "/*Object: enum of actual uses*/";
		}
		if (name.equals("BitSet")) {
			return "BitSet";
		}
		if (name.equals("Throwable") || name.equals("Exception") || name.endsWith("Exception")) {
			return "JavaThrowable";
		}
		if (FUNC.contains(name)) {
			return "Box<dyn Fn/*" + name + (args.isEmpty() ? "" : "<" + args + ">") + "*/>";
		}
		if (name.equals("Iterator") || name.equals("ListIterator")) {
			return "/*index cursor*/";
		}
		if (COLL.containsKey(name)) {
			String coll = COLL.get(concreteOuter != null ? concreteOuter : name);
			if (coll == null) {
				coll = COLL.get(name);
			}
			if (coll.startsWith("java_util::Hash") || coll.equals("java_util::ConcurrentHashMap")) {
				ct.getTypeArguments().filter(a -> !a.isEmpty()).ifPresent(a -> {
					Type key = a.get(0);
					if (key.isClassOrInterfaceType()) {
						Cls kc = resolve(key.asClassOrInterfaceType().getNameWithScope(), x.owner);
						if (kc != null) {
							String eqk = equality(kc);
							if (eqk.contains("identity")) {
								x.notes.add("HASH_KEY_" + eqk.toUpperCase().replace('|', '_').replace('(', '_')
										.replace(")", "").replace('-', '_'));
							}
						}
					}
				});
			}
			if (coll.contains("java cmp")) {
				x.notes.add("SORTED_NEEDS_JAVA_CMP");
			}
			return coll + (args.isEmpty() ? "" : "<" + args + ">");
		}
		Cls c = resolve(ct.getNameWithScope(), x.owner);
		if (c == null) {
			return name + (args.isEmpty() ? "" : "<" + args + ">");
		}
		String[] catg = category(c);
		x.refScopes.add(catg[0]);
		if (catg[1] != null) {
			return catg[1];
		}
		return name + (args.isEmpty() ? "" : "<" + args + ">");
	}

	// ---------- per-field AST analysis ----------
	/** Members of the class body excluding nested type declarations. */
	static List<Node> ownMembers(Cls c) {
		List<Node> l = new ArrayList<>();
		for (BodyDeclaration<?> m : c.td.getMembers()) {
			if (!(m instanceof TypeDeclaration<?>)) {
				l.add(m);
			}
		}
		if (c.td instanceof EnumDeclaration ed) {
			l.addAll(ed.getEntries());
		}
		return l;
	}

	/** Does expression e refer to field f of the owner (this.f, or unshadowed simple name f)? */
	static boolean refersToField(Expression e, String f) {
		if (e instanceof FieldAccessExpr fa) {
			return fa.getNameAsString().equals(f) && fa.getScope() instanceof ThisExpr;
		}
		if (e instanceof NameExpr ne && ne.getNameAsString().equals(f)) {
			return !shadowed(ne, f);
		}
		return false;
	}

	static boolean shadowed(Node n, String name) {
		for (Node p = n.getParentNode().orElse(null); p != null; p = p.getParentNode().orElse(null)) {
			if (p instanceof TypeDeclaration<?>) {
				return false;
			}
			if (p instanceof CallableDeclaration<?> cd
					&& cd.getParameters().stream().anyMatch(prm -> prm.getNameAsString().equals(name))) {
				return true;
			}
			if (p instanceof LambdaExpr le
					&& le.getParameters().stream().anyMatch(prm -> prm.getNameAsString().equals(name))) {
				return true;
			}
			if (p instanceof CatchClause cc && cc.getParameter().getNameAsString().equals(name)) {
				return true;
			}
			// local declared in an enclosing block / for / try-with-resources
			for (VariableDeclarator v : p.findAll(VariableDeclarator.class, vd -> vd.getNameAsString().equals(name))) {
				if (!(v.getParentNode().orElse(null) instanceof FieldDeclaration)) {
					return true;
				}
			}
			if (p instanceof CallableDeclaration<?>) {
				return false;
			}
		}
		return false;
	}

	static class FieldFacts {
		boolean nullable;
		String nullReason = "";
		Set<String> concrete = new TreeSet<>();
		boolean fromParam, fromNew;
		boolean iterated;
	}

	static FieldFacts analyze(Cls c, VariableDeclarator v) {
		FieldFacts ff = new FieldFacts();
		String f = v.getNameAsString();
		FieldDeclaration fd = (FieldDeclaration) v.getParentNode().get();
		boolean primitive = v.getType().isPrimitiveType();
		if (fd.getAnnotationByName("Nullable").isPresent()) {
			ff.nullable = true;
			ff.nullReason = "@Nullable";
		}
		v.getInitializer().ifPresent(init -> addAssigned(ff, init));
		List<Node> members = ownMembers(c);
		for (Node m : members) {
			for (AssignExpr a : m.findAll(AssignExpr.class)) {
				if (refersToField(a.getTarget(), f)) {
					addAssigned(ff, a.getValue());
					if (a.getValue() instanceof NameExpr ne && m instanceof CallableDeclaration<?> cd
							&& cd.getParameters().stream().anyMatch(p -> p.getNameAsString().equals(ne.getNameAsString()))) {
						ff.fromParam = true;
					}
					if (a.getValue() instanceof NullLiteralExpr && !ff.nullable) {
						ff.nullable = true;
						ff.nullReason = "assigned null";
					}
				}
			}
			for (BinaryExpr b : m.findAll(BinaryExpr.class)) {
				if ((b.getOperator() == BinaryExpr.Operator.EQUALS || b.getOperator() == BinaryExpr.Operator.NOT_EQUALS)
						&& ((b.getRight() instanceof NullLiteralExpr && refersToField(b.getLeft(), f))
								|| (b.getLeft() instanceof NullLiteralExpr && refersToField(b.getRight(), f)))
						&& !ff.nullable) {
					ff.nullable = true;
					ff.nullReason = "null check";
				}
			}
			// getter annotated @Nullable that returns the field
			if (m instanceof MethodDeclaration md && md.getAnnotationByName("Nullable").isPresent()
					&& md.findAll(ReturnStmt.class).stream().anyMatch(r -> r.getExpression().map(e -> refersToField(e, f)).orElse(false))
					&& !ff.nullable) {
				ff.nullable = true;
				ff.nullReason = "@Nullable getter";
			}
			for (ForEachStmt fe : m.findAll(ForEachStmt.class)) {
				if (refersToField(fe.getIterable(), f) || (fe.getIterable() instanceof MethodCallExpr mc
						&& mc.getScope().map(s -> refersToField(s, f)).orElse(false))) {
					ff.iterated = true;
				}
			}
			for (MethodCallExpr mc : m.findAll(MethodCallExpr.class)) {
				if (mc.getScope().map(s -> refersToField(s, f)).orElse(false) && Set.of("forEach", "stream",
						"iterator", "values", "keySet", "entrySet", "toArray", "removeIf").contains(mc.getNameAsString())) {
					ff.iterated = true;
				}
			}
			if (m instanceof MethodDeclaration md && md.getBody().isPresent() && md.findAll(ReturnStmt.class).stream()
					.anyMatch(r -> r.getExpression().map(e -> refersToField(e, f)).orElse(false))) {
				ff.iterated |= false; // returned to callers: unknown iteration; left to reviewers
			}
		}
		// Java default-null: non-final reference field, no initializer, not assigned in every constructor
		if (!primitive && !ff.nullable && v.getInitializer().isEmpty()) {
			List<ConstructorDeclaration> ctors = c.td.getConstructors();
			boolean allAssign = !ctors.isEmpty() && ctors.stream().allMatch(ctor -> {
				var stmts = ctor.getBody().getStatements();
				if (!stmts.isEmpty() && stmts.get(0) instanceof ExplicitConstructorInvocationStmt eci && eci.isThis()) {
					return true;
				}
				return stmts.stream().anyMatch(s -> s instanceof ExpressionStmt es && es.getExpression() instanceof AssignExpr a
						&& refersToField(a.getTarget(), f) && !(a.getValue() instanceof NullLiteralExpr));
			});
			if (!allAssign && !c.kind.equals("record")) {
				ff.nullable = true;
				ff.nullReason = "default null (not set in every constructor)";
			}
		}
		if (BOXED.containsKey(v.getType().asString()) && !ff.nullable) {
			ff.nullable = true;
			ff.nullReason = "boxed";
		}
		if (primitive) {
			ff.nullable = false;
		}
		return ff;
	}

	static void addAssigned(FieldFacts ff, Expression e) {
		if (e instanceof ObjectCreationExpr oc) {
			ff.concrete.add(oc.getType().getNameAsString());
			ff.fromNew = true;
		} else if (e instanceof MethodCallExpr mc && mc.getScope().isPresent()) {
			String scope = mc.getScope().get().toString();
			if (scope.equals("EnumSet")) {
				ff.concrete.add("EnumSet");
			} else if (scope.equals("Collections") && mc.getNameAsString().startsWith("empty")) {
				ff.concrete.add("(empty)");
			} else if (scope.equals("Collections") && mc.getNameAsString().startsWith("singleton")) {
				ff.concrete.add("(singleton)");
			}
		} else if (e instanceof ConditionalExpr ce) {
			addAssigned(ff, ce.getThenExpr());
			addAssigned(ff, ce.getElseExpr());
		}
	}

	// ---------- output ----------
	static Map<String, String[]> readOverrides(Path p) throws Exception {
		Map<String, String[]> m = new LinkedHashMap<>();
		if (!Files.exists(p)) {
			return m;
		}
		for (String line : Files.readAllLines(p)) {
			if (line.isBlank() || line.startsWith("#") || line.startsWith("class\t")) {
				continue;
			}
			String[] cols = line.split("\t", -1);
			if (cols.length < 5) {
				throw new IllegalStateException("bad override line: " + line);
			}
			m.put(cols[0] + "\t" + cols[1], cols);
		}
		return m;
	}

	static void writeTypes(Path p, Map<String, String[]> ov) throws Exception {
		try (PrintWriter w = new PrintWriter(Files.newBufferedWriter(p))) {
			w.println("class\tkind\tsource\textends_chain\tscope\trust\tequality\timplementors\toverride");
			for (Cls c : byFqcn.values()) {
				String[] catg = category(c);
				String impl = "";
				if (c.kind.equals("interface") || c.kind.equals("abstract class")) {
					impl = descendants(c).stream().filter(d -> d != c && !d.kind.equals("interface"))
							.map(d -> d.simple).collect(Collectors.joining(","));
				}
				String[] o = ov.get(c.fqcn + "\t(class)");
				w.println(String.join("\t", c.fqcn, c.kind, c.src, extendsChain(c),
						o != null ? o[3] : catg[0], o != null ? o[2] : (catg[1] == null ? "" : catg[1]),
						equality(c), impl, o != null ? o[4] : ""));
			}
		}
	}

	static void writeFields(Path p, Map<String, String[]> ov) throws Exception {
		Set<String> used = new HashSet<>();
		try (PrintWriter w = new PrintWriter(Files.newBufferedWriter(p))) {
			w.println("class\tfield\tjava_type\tconcrete\tfinal\tnullable\townership\towner_scope\textends_chain"
					+ "\trust\tref_scopes\tflags\toverride");
			for (Cls c : byFqcn.values()) {
				String[] ocls = ov.get(c.fqcn + "\t(class)");
				String ownerScope = ocls != null ? ocls[3] : category(c)[0];
				boolean isMethodNode = c.fqcn.equals("jadx.core.dex.nodes.MethodNode");
				for (VariableDeclarator v : c.fields) {
					FieldFacts ff = analyze(c, v);
					Ctx x = new Ctx();
					x.owner = c;
					String concreteColl = ff.concrete.stream().filter(COLL::containsKey).findFirst().orElse(null);
					if (ff.concrete.stream().filter(COLL::containsKey).count() > 1) {
						x.notes.add("MULTIPLE_CONCRETE_TYPES");
						concreteColl = null;
					}
					String rust = rust(v.getType(), x, concreteColl);
					if (ff.nullable) {
						rust = "Option<" + rust + ">";
					}
					String scope = ownerScope;
					if (isMethodNode && x.refScopes.contains("body")) {
						scope = "body(MethodBody)";
					} else if (scope.equals("value") && x.refScopes.contains("body")) {
						scope = "body-value";
					}
					List<String> flags = new ArrayList<>(x.notes);
					if (x.refScopes.contains("body") && (scope.equals("root") || scope.equals("pinned-attr")
							|| scope.equals("attr-value") && false)) {
						flags.add("VIOLATION_BODY_REF_FROM_" + scope.toUpperCase().replace('-', '_'));
					}
					if (scope.equals("unit") && x.refScopes.contains("body")) {
						flags.add("UNIT_HOLDS_BODY_REF_NEEDS_METHOD_ID");
					}
					if (ff.iterated && flags.stream().anyMatch(fl -> fl.startsWith("HASH_KEY_"))) {
						flags.add("ITERATED_JAVA_NONDET");
					}
					String ownership = ff.fromParam ? "borrowed?" : (ff.fromNew ? "owned" : "");
					String key = c.fqcn + "\t" + v.getNameAsString();
					String[] o = ov.get(key);
					String overrideNote = "";
					if (o != null) {
						used.add(key);
						rust = o[2];
						scope = o[3];
						overrideNote = o[4];
						flags.removeIf(fl -> fl.equals("OBJECT_TYPE") || fl.startsWith("VIOLATION_"));
					}
					flags = new ArrayList<>(new LinkedHashSet<>(flags));
					w.println(String.join("\t", c.fqcn, v.getNameAsString(), v.getType().asString(),
							String.join("|", ff.concrete), isFinal(v) ? "final" : "",
							ff.nullable ? ff.nullReason : "", ownership, scope, extendsChain(c), rust,
							String.join(",", x.refScopes), String.join(",", flags), overrideNote));
				}
			}
		}
		for (String k : ov.keySet()) {
			if (!k.endsWith("\t(class)") && !used.contains(k)) {
				throw new IllegalStateException("override matches no field: " + k);
			}
		}
	}
}
