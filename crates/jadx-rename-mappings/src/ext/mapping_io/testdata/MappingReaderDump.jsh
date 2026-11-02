import net.fabricmc.mappingio.*;
import net.fabricmc.mappingio.format.*;
import java.nio.file.*;
import java.io.*;
import java.util.*;
class Rec implements MappingVisitor {
  public void visitNamespaces(String s, List<String> d) { System.out.println("namespaces " + s + " " + d); }
  public void visitMetadata(String k, String v) { System.out.println("metadata " + k + " " + v); }
  public boolean visitClass(String n) { System.out.println("class " + n); return true; }
  public boolean visitField(String n, String d) { System.out.println("field " + n + " " + d); return true; }
  public boolean visitMethod(String n, String d) { System.out.println("method " + n + " " + d); return true; }
  public boolean visitMethodArg(int a, int l, String n) { System.out.println("arg " + a + " " + l + " " + n); return true; }
  public boolean visitMethodVar(int a, int l, int s, int e, String n) { System.out.println("var " + a + " " + l + " " + s + " " + e + " " + n); return true; }
  public void visitDstName(MappedElementKind k, int ns, String n) { System.out.println("dst_name " + k + " " + ns + " " + n); }
  public void visitDstDesc(MappedElementKind k, int ns, String n) { System.out.println("dst_desc " + k + " " + ns + " " + n); }
  public boolean visitElementContent(MappedElementKind k) { System.out.println("content " + k); return true; }
  public void visitComment(MappedElementKind k, String c) { System.out.println("comment " + k + " " + c); }
  public boolean visitEnd() { System.out.println("end"); return true; }
}
String dir = System.getProperty("fixtures");
String[] names = new File(dir).list(); Arrays.sort(names);
for (String n : names) {
  Path p = Paths.get(dir, n);
  System.out.println("== " + n);
  try { System.out.println("detect " + MappingReader.detectFormat(p)); } catch (Throwable t) { System.out.println("detect ! " + t); }
  try { System.out.println("namespaces " + MappingReader.getNamespaces(p, null)); } catch (Throwable t) { System.out.println("getNamespaces ! " + t); }
  if (!n.endsWith("_marker.xml")) try { MappingReader.read(p, null, new Rec()); } catch (Throwable t) { System.out.println("read ! " + t); }
  if (!Files.isDirectory(p)) {
    try (Reader r = new StringReader(new String(Files.readAllBytes(p), "UTF-8"))) {
      System.out.println("reader detect " + MappingReader.detectFormat(new BufferedReader(r)));
    } catch (Throwable t) { System.out.println("reader detect ! " + t); }
    String content = new String(Files.readAllBytes(p), "UTF-8");
    try { System.out.println("reader namespaces " + MappingReader.getNamespaces(new StringReader(content), null)); } catch (Throwable t) { System.out.println("reader getNamespaces ! " + t); }
    if (!n.endsWith("_marker.xml")) try { System.out.println("reader read"); MappingReader.read(new StringReader(content), null, new Rec()); } catch (Throwable t) { System.out.println("reader read ! " + t); }
  }
}
for (MappingFormat f : MappingFormat.values()) {
  if (f != MappingFormat.INTELLIJ_MIGRATION_MAP_FILE) try { MappingReader.read(new BufferedReader(new StringReader("")), f, new Rec()); System.out.println("empty " + f); } catch (Throwable t) { System.out.println("empty " + f + " ! " + t); }
}
System.out.println("== recaf explicit");
MappingReader.read(Paths.get(dir, "recaf.txt"), MappingFormat.RECAF_SIMPLE_FILE, new Rec());
/exit
