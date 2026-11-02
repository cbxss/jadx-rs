import net.fabricmc.mappingio.*;
import net.fabricmc.mappingio.adapter.*;
import net.fabricmc.mappingio.tree.*;
import java.util.*;

// Exercises VisitableMappingTree (= new MemoryMappingTree()) the way jadx-rename-mappings does
// (MappingExporter / LoadMappingsPass), printing every visit the tree replays.
public class VtTest {
  static class Rec implements MappingVisitor {
    List<String> log = new ArrayList<>();
    public void reset() { log.add("reset"); }
    public boolean visitHeader() { log.add("visitHeader"); return true; }
    public void visitNamespaces(String s, List<String> d) { log.add("visitNamespaces " + s + " " + d); }
    public void visitMetadata(String k, String v) { log.add("visitMetadata " + k + " " + v); }
    public boolean visitContent() { log.add("visitContent"); return true; }
    public boolean visitClass(String n) { log.add("visitClass " + n); return true; }
    public boolean visitField(String n, String d) { log.add("visitField " + n + " " + d); return true; }
    public boolean visitMethod(String n, String d) { log.add("visitMethod " + n + " " + d); return true; }
    public boolean visitMethodArg(int a, int l, String n) { log.add("visitMethodArg " + a + " " + l + " " + n); return true; }
    public boolean visitMethodVar(int a, int l, int s, int e, String n) { log.add("visitMethodVar " + a + " " + l + " " + s + " " + e + " " + n); return true; }
    public boolean visitEnd() { log.add("visitEnd"); return true; }
    public void visitDstName(MappedElementKind k, int ns, String n) { log.add("visitDstName " + k + " " + ns + " " + n); }
    public void visitDstDesc(MappedElementKind k, int ns, String n) { log.add("visitDstDesc " + k + " " + ns + " " + n); }
    public boolean visitElementContent(MappedElementKind k) { log.add("visitElementContent " + k); return true; }
    public void visitComment(MappedElementKind k, String c) { log.add("visitComment " + k + " " + c); }
  }

  static void dump(String title, Rec r) {
    System.out.println("== " + title);
    for (String s : r.log) System.out.println(s);
  }

  public static void main(String[] a) throws Exception {
    VisitableMappingTree t = new MemoryMappingTree();
    System.out.println("== initial");
    System.out.println("flags " + t.getFlags());
    System.out.println("src " + t.getSrcNamespace());
    System.out.println("dst " + t.getDstNamespaces());

    // MappingExporter-style population
    System.out.println("visitHeader " + t.visitHeader());
    t.visitNamespaces(MappingUtil.NS_SOURCE_FALLBACK, Collections.singletonList(MappingUtil.NS_TARGET_FALLBACK));
    System.out.println("visitContent " + t.visitContent());
    System.out.println("visitClass " + t.visitClass("pkg/Zed"));
    t.visitDstName(MappedElementKind.CLASS, 0, "pkg/Renamed");
    t.visitComment(MappedElementKind.CLASS, "zed comment");
    t.visitClass("pkg/Alpha");
    t.visitField("b", "I");
    t.visitDstName(MappedElementKind.FIELD, 0, "count");
    t.visitClass("pkg/Alpha");
    t.visitField("a", "Ljava/lang/String;");
    t.visitDstName(MappedElementKind.FIELD, 0, "name");
    t.visitComment(MappedElementKind.FIELD, "field comment");
    t.visitClass("pkg/Alpha");
    t.visitMethod("m", "(II)V");
    t.visitDstName(MappedElementKind.METHOD, 0, "run");
    t.visitClass("pkg/Alpha");
    t.visitMethod("m", "(II)V");
    t.visitMethodArg(1, 2, null);
    t.visitDstName(MappedElementKind.METHOD_ARG, 0, "second");
    t.visitClass("pkg/Alpha");
    t.visitMethod("m", "(II)V");
    t.visitMethodArg(0, 1, null);
    t.visitDstName(MappedElementKind.METHOD_ARG, 0, "first");
    t.visitClass("pkg/Alpha");
    t.visitMethod("m", "(II)V");
    t.visitMethodVar(-1, 3, 4, -1, null);
    t.visitDstName(MappedElementKind.METHOD_VAR, 0, "tmp");
    t.visitComment(MappedElementKind.METHOD_VAR, "var comment");
    t.visitClass("pkg/Alpha");
    t.visitMethod("a", "()V");
    t.visitComment(MappedElementKind.METHOD, "method comment");
    System.out.println("visitEnd " + t.visitEnd());

    System.out.println("== after population");
    System.out.println("src " + t.getSrcNamespace());
    System.out.println("dst " + t.getDstNamespaces());

    Rec r1 = new Rec();
    t.accept(r1);
    dump("accept input order", r1);

    Rec r2 = new Rec();
    t.accept(r2, VisitOrder.createByName());
    dump("accept by name", r2);

    // LoadMappingsPass-style: fresh tree, set namespaces, invert via MappingSourceNsSwitch
    VisitableMappingTree t2 = new MemoryMappingTree();
    System.out.println("== setters");
    System.out.println("setSrc " + t2.setSrcNamespace(MappingUtil.NS_SOURCE_FALLBACK));
    System.out.println("setSrc " + t2.setSrcNamespace("source"));
    System.out.println("setDst " + t2.setDstNamespaces(Collections.singletonList(MappingUtil.NS_TARGET_FALLBACK)));
    System.out.println("dst " + t2.getDstNamespaces());

    VisitableMappingTree inv = new MemoryMappingTree();
    t.accept(new MappingSourceNsSwitch(inv, t.getDstNamespaces().get(0)));
    System.out.println("== inverted");
    System.out.println("src " + inv.getSrcNamespace());
    System.out.println("dst " + inv.getDstNamespaces());
    Rec r3 = new Rec();
    inv.accept(r3);
    dump("accept inverted", r3);

    // Copy from another tree (MappingExporter: loadedMappingTree.accept(mappingTree)) then re-visit
    VisitableMappingTree copy = new MemoryMappingTree();
    t.accept(copy);
    copy.visitHeader();
    copy.visitNamespaces("source", Collections.singletonList("target"));
    copy.visitContent();
    copy.visitClass("pkg/Alpha");
    copy.visitDstName(MappedElementKind.CLASS, 0, "pkg/Beta");
    copy.visitClass("pkg/New");
    copy.visitDstName(MappedElementKind.CLASS, 0, "pkg/NewName");
    copy.visitEnd();
    Rec r4 = new Rec();
    copy.accept(r4);
    dump("accept copy", r4);
  }
}
