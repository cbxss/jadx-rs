import net.fabricmc.mappingio.*;
import net.fabricmc.mappingio.adapter.*;
import java.util.*;

public class NsTest {
  static class Rec implements MappingVisitor {
    List<String> log = new ArrayList<>();
    Set<MappingFlag> flags; boolean contentRet = true; boolean classRet = true;
    Rec(Set<MappingFlag> f) { flags = f; }
    public Set<MappingFlag> getFlags() { log.add("getFlags"); return flags; }
    public void reset() { log.add("reset"); }
    public boolean visitHeader() { log.add("visitHeader"); return true; }
    public void visitNamespaces(String s, List<String> d) { log.add("visitNamespaces " + s + " " + d); }
    public void visitMetadata(String k, String v) { log.add("visitMetadata " + k + " " + v); }
    public boolean visitContent() { log.add("visitContent"); return contentRet; }
    public boolean visitClass(String n) { log.add("visitClass " + n); return classRet || !n.startsWith("Skip"); }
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

  static void drive(MappingVisitor v, String src, List<String> dst) throws Exception {
    int passes = 0;
    do {
      if (++passes > 5) throw new Exception("loop");
      if (v.visitHeader()) { v.visitNamespaces(src, dst); v.visitMetadata("k", "v"); }
      if (v.visitContent()) {
        if (v.visitClass("pkg/A")) {
          v.visitDstName(MappedElementKind.CLASS, 0, "pkg/B");
          v.visitDstName(MappedElementKind.CLASS, 1, "pkg/C");
          if (v.visitElementContent(MappedElementKind.CLASS)) {
            v.visitComment(MappedElementKind.CLASS, "class comment");
            if (v.visitField("f", "Lpkg/A;")) {
              v.visitDstName(MappedElementKind.FIELD, 0, "g");
              v.visitDstDesc(MappedElementKind.FIELD, 0, "Lpkg/B;");
              v.visitDstDesc(MappedElementKind.FIELD, 1, "Lpkg/C;");
              v.visitElementContent(MappedElementKind.FIELD);
            }
            if (v.visitField("nodesc", null)) {
              v.visitDstName(MappedElementKind.FIELD, 1, "nd1");
              v.visitElementContent(MappedElementKind.FIELD);
            }
            if (v.visitMethod("m", "(Lpkg/A;Lpkg/D;)Lpkg/A;")) {
              v.visitDstName(MappedElementKind.METHOD, 0, "n");
              v.visitDstName(MappedElementKind.METHOD, 1, "o");
              if (v.visitElementContent(MappedElementKind.METHOD)) {
                v.visitComment(MappedElementKind.METHOD, "mc");
                if (v.visitMethodArg(0, 1, "x")) {
                  v.visitDstName(MappedElementKind.METHOD_ARG, 0, "y");
                  v.visitElementContent(MappedElementKind.METHOD_ARG);
                }
                if (v.visitMethodArg(1, 2, null)) {
                  v.visitDstName(MappedElementKind.METHOD_ARG, 1, "z");
                  v.visitElementContent(MappedElementKind.METHOD_ARG);
                }
                if (v.visitMethodVar(3, 4, 5, 6, "lv")) {
                  v.visitDstName(MappedElementKind.METHOD_VAR, 0, "lw");
                  v.visitElementContent(MappedElementKind.METHOD_VAR);
                }
              }
            }
            if (v.visitMethod("<init>", "()V")) {
              v.visitElementContent(MappedElementKind.METHOD);
            }
          }
        }
        if (v.visitClass("pkg/D")) {
          v.visitDstName(MappedElementKind.CLASS, 1, "pkg/DC");
          if (v.visitElementContent(MappedElementKind.CLASS)) {
            if (v.visitMethod("keep", "(Lpkg/D;)V")) {
              v.visitElementContent(MappedElementKind.METHOD);
            }
          }
        }
      }
    } while (!v.visitEnd());
  }

  static void run(String name, Set<MappingFlag> flags, String newNs, boolean drop, String src, List<String> dst) {
    Rec r = new Rec(flags);
    MappingSourceNsSwitch s = new MappingSourceNsSwitch(r, newNs, drop);
    System.out.println("== " + name);
    System.out.println("flags " + s.getFlags());
    try { drive(s, src, dst); } catch (Throwable t) { System.out.println("EXC " + t); }
    for (String l : r.log) System.out.println(l);
  }

  public static void main(String[] a) {
    List<String> dst = Arrays.asList("b", "c");
    run("basic", EnumSet.noneOf(MappingFlag.class), "b", false, "a", dst);
    run("drop", EnumSet.noneOf(MappingFlag.class), "b", true, "a", dst);
    run("descs", EnumSet.of(MappingFlag.NEEDS_DST_FIELD_DESC), "c", false, "a", dst);
    run("passthrough", EnumSet.of(MappingFlag.NEEDS_SRC_FIELD_DESC), "a", false, "a", dst);
    run("invalid", EnumSet.noneOf(MappingFlag.class), "zz", false, "a", dst);
  }
}
