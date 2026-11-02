// Fixture generator for format/enigma/enigma_file_reader.rs (mapping-io 0.8.0).
// Run (in this directory):
//   javac -cp mapping-io-0.8.0.jar -d /tmp/out EnigmaReaderTest.java
//   java -cp mapping-io-0.8.0.jar:/tmp/out EnigmaReaderTest > expected.txt
// A recording visitor logs every MappingVisitor call made by EnigmaFileReader.read(Reader, ..).
import net.fabricmc.mappingio.*;
import net.fabricmc.mappingio.format.enigma.*;
import java.io.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;

public class EnigmaReaderTest {
  static class Rec implements MappingVisitor {
    Set<MappingFlag> flags; int endFalse; boolean skip;
    Rec(Set<MappingFlag> f, int endFalse, boolean skip) { flags = f; this.endFalse = endFalse; this.skip = skip; }
    void log(String s) { System.out.println(s); }
    public Set<MappingFlag> getFlags() { return flags; }
    public boolean visitHeader() { log("visitHeader"); return true; }
    public void visitNamespaces(String s, List<String> d) { log("visitNamespaces " + s + " " + d); }
    public void visitMetadata(String k, String v) { log("visitMetadata " + k + " " + v); }
    public boolean visitContent() { log("visitContent"); return true; }
    public boolean visitClass(String n) { log("visitClass " + n); return !(skip && n.startsWith("Skip")); }
    public boolean visitField(String n, String d) { log("visitField " + n + " " + d); return !(skip && n.equals("c")); }
    public boolean visitMethod(String n, String d) { log("visitMethod " + n + " " + d); return !(skip && n.equals("e")); }
    public boolean visitMethodArg(int a, int l, String n) { log("visitMethodArg " + a + " " + l + " " + n); return !(skip && l == 2); }
    public boolean visitMethodVar(int a, int l, int s, int e, String n) { log("visitMethodVar " + a + " " + l + " " + s + " " + e + " " + n); return true; }
    public boolean visitEnd() { log("visitEnd"); return endFalse-- <= 0; }
    public void visitDstName(MappedElementKind k, int ns, String n) { log("visitDstName " + k + " " + ns + " " + n); }
    public void visitDstDesc(MappedElementKind k, int ns, String n) { log("visitDstDesc " + k + " " + ns + " " + n); }
    public boolean visitElementContent(MappedElementKind k) { log("visitElementContent " + k); return !(skip && k == MappedElementKind.METHOD); }
    public void visitComment(MappedElementKind k, String c) { log("visitComment " + k + " " + c.replace("\n", "\\n")); }
  }

  static void run(String name, String file, Set<MappingFlag> flags, int endFalse, boolean skip, boolean custom) throws Exception {
    System.out.println("== " + name);
    try (Reader r = Files.newBufferedReader(Paths.get(file), StandardCharsets.UTF_8)) {
      Rec rec = new Rec(flags, endFalse, skip);
      if (custom) EnigmaFileReader.read(r, "official", "named", rec);
      else EnigmaFileReader.read(r, rec);
    } catch (Exception e) {
      System.out.println("EXC " + e.getClass().getName() + ": " + e.getMessage());
    }
  }

  public static void main(String[] args) throws Exception {
    run("plain", "input.mapping", EnumSet.noneOf(MappingFlag.class), 0, false, false);
    run("custom-ns skip", "input.mapping", EnumSet.noneOf(MappingFlag.class), 0, true, true);
    run("multiple-passes", "input.mapping", EnumSet.of(MappingFlag.NEEDS_MULTIPLE_PASSES), 1, false, false);
    run("repeat-unmarked", "repeat.mapping", EnumSet.noneOf(MappingFlag.class), 1, false, false);
    run("uniqueness", "input.mapping", EnumSet.of(MappingFlag.NEEDS_ELEMENT_UNIQUENESS), 0, false, false);
    for (String e : new String[] {"err_member_name", "err_member_desc", "err_class_name", "err_arg_index", "err_arg_index2"}) {
      run(e, e + ".mapping", EnumSet.noneOf(MappingFlag.class), 0, false, false);
    }
  }
}
