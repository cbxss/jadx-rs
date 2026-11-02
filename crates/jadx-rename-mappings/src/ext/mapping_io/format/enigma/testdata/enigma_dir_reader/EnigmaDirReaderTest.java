// Fixture generator for format/enigma/enigma_dir_reader.rs (mapping-io 0.8.0).
// Run from the jadx-rename-mappings crate root (paths in messages are relative to it):
//   javac -cp mapping-io-0.8.0.jar -d /tmp/out <this dir>/EnigmaDirReaderTest.java
//   java -cp mapping-io-0.8.0.jar:/tmp/out EnigmaDirReaderTest > <this dir>/expected.txt
// Only directories holding a single *.mapping file (anywhere in the tree) are used, so the
// output does not depend on directory iteration order.
import net.fabricmc.mappingio.*;
import net.fabricmc.mappingio.format.enigma.*;
import java.nio.file.*;
import java.util.*;

public class EnigmaDirReaderTest {
  static final String D = "src/ext/mapping_io/format/enigma/testdata/enigma_dir_reader/";

  static class Rec implements MappingVisitor {
    Set<MappingFlag> flags; int endFalse; boolean header; boolean content;
    Rec(Set<MappingFlag> f, int endFalse, boolean header, boolean content) { flags = f; this.endFalse = endFalse; this.header = header; this.content = content; }
    void log(String s) { System.out.println(s); }
    public Set<MappingFlag> getFlags() { return flags; }
    public boolean visitHeader() { log("visitHeader"); return header; }
    public void visitNamespaces(String s, List<String> d) { log("visitNamespaces " + s + " " + d); }
    public void visitMetadata(String k, String v) { log("visitMetadata " + k + " " + v); }
    public boolean visitContent() { log("visitContent"); return content; }
    public boolean visitClass(String n) { log("visitClass " + n); return true; }
    public boolean visitField(String n, String d) { log("visitField " + n + " " + d); return true; }
    public boolean visitMethod(String n, String d) { log("visitMethod " + n + " " + d); return true; }
    public boolean visitMethodArg(int a, int l, String n) { log("visitMethodArg " + a + " " + l + " " + n); return true; }
    public boolean visitMethodVar(int a, int l, int s, int e, String n) { log("visitMethodVar " + a + " " + l + " " + s + " " + e + " " + n); return true; }
    public boolean visitEnd() { log("visitEnd"); return endFalse-- <= 0; }
    public void visitDstName(MappedElementKind k, int ns, String n) { log("visitDstName " + k + " " + ns + " " + n); }
    public void visitDstDesc(MappedElementKind k, int ns, String n) { log("visitDstDesc " + k + " " + ns + " " + n); }
    public boolean visitElementContent(MappedElementKind k) { log("visitElementContent " + k); return true; }
    public void visitComment(MappedElementKind k, String c) { log("visitComment " + k + " " + c.replace("\n", "\\n")); }
  }

  static void run(String name, String dir, Set<MappingFlag> flags, int endFalse, boolean header, boolean content, boolean custom) {
    System.out.println("== " + name);
    try {
      Rec rec = new Rec(flags, endFalse, header, content);
      if (custom) EnigmaDirReader.read(Paths.get(D + dir), "official", "named", rec);
      else EnigmaDirReader.read(Paths.get(D + dir), rec);
    } catch (Exception e) {
      System.out.println("EXC " + e.getClass().getName() + ": " + e.getMessage());
    }
  }

  public static void main(String[] args) {
    Set<MappingFlag> none = EnumSet.noneOf(MappingFlag.class);
    run("single", "single", none, 0, true, true, false);
    run("custom-ns", "single", none, 0, true, true, true);
    run("nested", "nested", none, 0, true, true, false);
    run("no-header", "nested", none, 0, false, true, false);
    run("no-content", "nested", none, 0, true, false, false);
    run("no-mapping-files", "nomap", none, 0, true, true, false);
    run("multiple-passes", "single", EnumSet.of(MappingFlag.NEEDS_MULTIPLE_PASSES), 1, true, true, false);
    run("uniqueness", "nested", EnumSet.of(MappingFlag.NEEDS_ELEMENT_UNIQUENESS), 0, true, true, true);
    run("repeat-without-flag", "nested", none, 1, true, true, false);
    run("bad-file", "bad", none, 0, true, true, false);
    run("bad-utf8", "bad_utf8", none, 0, true, true, false);
    run("missing", "missing", none, 0, true, true, false);
    run("not-a-directory", "notdir_parent/plain.mapping", none, 0, true, true, false);
  }
}
