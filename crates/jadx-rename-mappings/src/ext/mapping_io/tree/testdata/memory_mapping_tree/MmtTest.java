import net.fabricmc.mappingio.*;
import net.fabricmc.mappingio.tree.*;
import java.nio.file.*;
import java.util.*;

// Interprets ops.txt against MemoryMappingTree (visitor side, namespace setters) and dumps the
// tree through accept() into a recording visitor with the requested flags.
// Run: java -cp mapping-io-0.8.0.jar MmtTest.java ops.txt > expected.txt
public class MmtTest {
  static String n(String s) { return s.equals("-") ? null : s; }

  static class Rec implements MappingVisitor {
    final Set<MappingFlag> flags;
    Rec(Set<MappingFlag> flags) { this.flags = flags; }
    void p(String s) { System.out.println("  " + s); }
    public Set<MappingFlag> getFlags() { return flags; }
    public void visitNamespaces(String s, List<String> d) { p("visitNamespaces " + s + " " + d); }
    public void visitMetadata(String k, String v) { p("visitMetadata " + k + " " + v); }
    public boolean visitClass(String n) { p("visitClass " + n); return true; }
    public boolean visitField(String n, String d) { p("visitField " + n + " " + d); return true; }
    public boolean visitMethod(String n, String d) { p("visitMethod " + n + " " + d); return true; }
    public boolean visitMethodArg(int a, int l, String n) { p("visitMethodArg " + a + " " + l + " " + n); return true; }
    public boolean visitMethodVar(int r, int l, int s, int e, String n) { p("visitMethodVar " + r + " " + l + " " + s + " " + e + " " + n); return true; }
    public void visitDstName(MappedElementKind k, int ns, String n) { p("visitDstName " + k + " " + ns + " " + n); }
    public void visitDstDesc(MappedElementKind k, int ns, String d) { p("visitDstDesc " + k + " " + ns + " " + d); }
    public void visitComment(MappedElementKind k, String c) { p("visitComment " + k + " " + c); }
  }

  public static void main(String[] args) throws Exception {
    MemoryMappingTree t = null;
    for (String line : Files.readAllLines(Paths.get(args[0]))) {
      if (line.isEmpty() || line.startsWith("#")) continue;
      String[] a = line.split(" ");
      String res = null;
      try {
        switch (a[0]) {
          case "new": t = new MemoryMappingTree(); break;
          case "header": res = String.valueOf(t.visitHeader()); break;
          case "content": res = String.valueOf(t.visitContent()); break;
          case "end": res = String.valueOf(t.visitEnd()); break;
          case "reset": t.reset(); break;
          case "ns": t.visitNamespaces(a[1], Arrays.asList(Arrays.copyOfRange(a, 2, a.length))); break;
          case "meta": t.visitMetadata(a[1], n(a[2])); break;
          case "cls": res = String.valueOf(t.visitClass(a[1])); break;
          case "field": res = String.valueOf(t.visitField(a[1], n(a[2]))); break;
          case "method": res = String.valueOf(t.visitMethod(a[1], n(a[2]))); break;
          case "arg": res = String.valueOf(t.visitMethodArg(Integer.parseInt(a[1]), Integer.parseInt(a[2]), n(a[3]))); break;
          case "var": res = String.valueOf(t.visitMethodVar(Integer.parseInt(a[1]), Integer.parseInt(a[2]), Integer.parseInt(a[3]), Integer.parseInt(a[4]), n(a[5]))); break;
          case "dst": t.visitDstName(MappedElementKind.valueOf(a[1]), Integer.parseInt(a[2]), a[3]); break;
          case "comment": t.visitComment(MappedElementKind.valueOf(a[1]), line.substring(a[0].length() + a[1].length() + 2)); break;
          case "setsrc": res = String.valueOf(t.setSrcNamespace(a[1])); break;
          case "setdst": res = String.valueOf(t.setDstNamespaces(Arrays.asList(Arrays.copyOfRange(a, 1, a.length)))); break;
          case "dump": {
            Set<MappingFlag> flags = EnumSet.noneOf(MappingFlag.class);
            for (int i = 1; i < a.length; i++) flags.add(MappingFlag.valueOf(a[i]));
            System.out.println(line);
            t.accept(new Rec(flags));
            continue;
          }
          default: throw new IllegalStateException(line);
        }
      } catch (RuntimeException e) {
        res = "!" + e;
      }
      System.out.println(res == null ? line : line + " -> " + res);
    }
  }
}
