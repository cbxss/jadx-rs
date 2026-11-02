// Expected output generator for migration_map_file_reader.rs tests (mapping-io 0.8.0, assertions disabled):
//   jshell -R-da --class-path mapping-io-0.8.0.jar -R-Dfixtures=migration_map_file_reader \
//     MigrationMapFileReaderDump.jsh > migration_map_file_reader_dump.txt
import net.fabricmc.mappingio.*;
import net.fabricmc.mappingio.format.intellij.*;
import java.nio.file.*;
import java.io.*;
import java.util.*;
class Rec implements MappingVisitor {
  StringBuilder sb = new StringBuilder();
  Set<MappingFlag> flags; int passes;
  boolean headerRet = true, contentRet = true, classRet = true, elemRet = true;
  Rec(Set<MappingFlag> flags, int passes) { this.flags = flags; this.passes = passes; }
  void l(String s) { sb.append(s).append('\n'); }
  public Set<MappingFlag> getFlags() { return flags; }
  public boolean visitHeader() { l("header"); return headerRet; }
  public void visitNamespaces(String s, List<String> d) { l("ns " + s + " " + d); }
  public void visitMetadata(String k, String v) { l("meta " + k + " " + v); }
  public boolean visitContent() { l("content"); return contentRet; }
  public boolean visitClass(String n) { l("class " + n); return classRet; }
  public boolean visitField(String n, String d) { l("field " + n + " " + d); return true; }
  public boolean visitMethod(String n, String d) { l("method " + n + " " + d); return true; }
  public boolean visitMethodArg(int a, int lv, String n) { l("arg"); return true; }
  public boolean visitMethodVar(int a, int lv, int s, int e, String n) { l("var"); return true; }
  public boolean visitEnd() { l("end"); passes--; return passes <= 0; }
  public void visitDstName(MappedElementKind k, int ns, String n) { l("dst " + k + " " + ns + " " + n); }
  public void visitDstDesc(MappedElementKind k, int ns, String n) { l("dstdesc " + k + " " + ns + " " + n); }
  public boolean visitElementContent(MappedElementKind k) { l("elem " + k); return elemRet; }
  public void visitComment(MappedElementKind k, String c) { l("comment " + k + " " + c); }
}
String run(String mode, String in) {
  Set<MappingFlag> flags = EnumSet.noneOf(MappingFlag.class);
  int passes = 1;
  if (mode.equals("multi")) { flags.add(MappingFlag.NEEDS_MULTIPLE_PASSES); passes = 2; }
  if (mode.equals("nomark")) passes = 2;
  Rec r = new Rec(flags, passes);
  if (mode.equals("noclass")) r.classRet = false;
  if (mode.equals("noelem")) r.elemRet = false;
  if (mode.equals("nocontent")) r.contentRet = false;
  if (mode.equals("noheader")) r.headerRet = false;
  try {
    if (mode.equals("ns")) MigrationMapFileReader.read(new StringReader(in), "official", "named", r);
    else MigrationMapFileReader.read(new StringReader(in), r);
  } catch (Throwable t) { r.l("! " + t); }
  return r.sb.toString();
}
String dir = System.getProperty("fixtures");
String[] names = new File(dir).list(); Arrays.sort(names);
String[] modes = {"plain", "ns", "multi", "nomark", "noclass", "noelem", "nocontent", "noheader"};
for (String n : names) {
  String content = new String(Files.readAllBytes(Paths.get(dir, n)), "UTF-8");
  System.out.print("== " + n + "\n");
  for (String m : modes) System.out.print("-- " + m + "\n" + run(m, content));
}
/exit
