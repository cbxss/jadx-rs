import net.fabricmc.mappingio.*;
import net.fabricmc.mappingio.tree.*;
import java.nio.file.*;
import java.util.*;

// Generates expected.txt (visit orders of a MemoryMappingTree built from input.txt) and
// vectors.txt (VisitOrder's public static string comparisons on random strings) with the real
// mapping-io 0.8.0. Run: java -cp mapping-io-0.8.0.jar VoTest.java  (in this directory)
public class VoTest {
  static class Rec implements MappingVisitor {
    List<String> log = new ArrayList<>();
    public void visitNamespaces(String s, List<String> d) {}
    public boolean visitClass(String n) { log.add("c " + n); return true; }
    public boolean visitField(String n, String d) { log.add("\tf " + n + " " + d); return true; }
    public boolean visitMethod(String n, String d) { log.add("\tm " + n + " " + d); return true; }
    public boolean visitMethodArg(int a, int l, String n) { log.add("\t\ta " + a + " " + l + " " + n); return true; }
    public boolean visitMethodVar(int a, int l, int s, int e, String n) { log.add("\t\tv " + a + " " + l + " " + s + " " + e + " " + n); return true; }
    public void visitDstName(MappedElementKind k, int ns, String n) {}
    public void visitComment(MappedElementKind k, String c) {}
  }

  static String unesc(String s) {
    StringBuilder sb = new StringBuilder();
    for (int i = 0; i < s.length(); i++) {
      if (s.startsWith("\\u", i)) { sb.append((char) Integer.parseInt(s.substring(i + 2, i + 6), 16)); i += 5; }
      else sb.append(s.charAt(i));
    }
    return sb.toString();
  }

  static String hex(String s) {
    if (s == null) return "null";
    if (s.isEmpty()) return "-";
    StringBuilder sb = new StringBuilder();
    for (int i = 0; i < s.length(); i++) { if (i > 0) sb.append(','); sb.append(Integer.toHexString(s.charAt(i))); }
    return sb.toString();
  }

  public static void main(String[] args) throws Exception {
    MemoryMappingTree t = new MemoryMappingTree();
    t.visitNamespaces("src", List.of("dst"));
    t.visitContent();
    for (String line : Files.readAllLines(Path.of("input.txt"))) {
      String[] p = unesc(line).split(" ");
      switch (p[0]) {
        case "c": t.visitClass(p[1]); break;
        case "f": t.visitField(p[1], p[2]); break;
        case "m": t.visitMethod(p[1], p[2]); break;
        case "a": t.visitMethodArg(Integer.parseInt(p[1]), Integer.parseInt(p[2]), p[3]); break;
        case "v": t.visitMethodVar(Integer.parseInt(p[1]), Integer.parseInt(p[2]), Integer.parseInt(p[3]), Integer.parseInt(p[4]), p[5]); break;
      }
    }
    t.visitEnd();
    Map<String, VisitOrder> orders = new LinkedHashMap<>();
    orders.put("input", VisitOrder.createByInputOrder());
    orders.put("name", VisitOrder.createByName());
    orders.put("custom", VisitOrder.createByInputOrder().classesBySrcNameShortFirst()
        .fieldComparator(VisitOrder.compareBySrcNameDescShortFirst()).methodsBySrcNameDesc()
        .methodArgsByPosition().methodVarsByLvtRowIndex().methodsFirst().methodVarsFirst());
    orders.put("custom2", VisitOrder.createByName().fieldComparator(VisitOrder.compareBySrcNameShortFirst())
        .methodComparator(VisitOrder.compareBySrcNameShortFirst()).methodsFirst().fieldsFirst()
        .methodVarsFirst().methodArgsFirst());
    StringBuilder out = new StringBuilder();
    for (Map.Entry<String, VisitOrder> e : orders.entrySet()) {
      Rec r = new Rec();
      t.accept(r, e.getValue());
      out.append("== ").append(e.getKey()).append('\n');
      for (String s : r.log) {
        StringBuilder sb = new StringBuilder();
        for (char ch : s.toCharArray()) { if (ch > 0x7e) sb.append(String.format("\\u%04x", (int) ch)); else sb.append(ch); }
        out.append(sb).append('\n');
      }
    }
    Files.writeString(Path.of("expected.txt"), out.toString());

    // string comparison vectors
    char[] alphabet = ("aAbBzZeE0123456789$$$//_-;()[L.<>  \u0000\u0001\u00e9\u00c9\u00df\u00e6\u0308\u0301"
        + "\u0660\u0661\u0669\u4e00\ud83d\ude00\ud800\u00a0\u0130\u0131").toCharArray();
    Random rnd = new Random(42);
    StringBuilder v = new StringBuilder();
    v.append("# a\tb\tcompare\tcompareShortFirst\tcompareNestaware\tcompareShortFirstNestaware\tcompareNullLast\n");
    List<String[]> pairs = new ArrayList<>();
    pairs.add(new String[] {null, null});
    pairs.add(new String[] {null, "a"});
    pairs.add(new String[] {"a", null});
    pairs.add(new String[] {"", ""});
    pairs.add(new String[] {"", "a"});
    String[] fixed = {"a", "A", "b", "B", "a1", "a01", "a001", "a10", "a2", "a9", "a0", "a00", "00", "0", "x$1", "x$10", "x$2",
        "x$1$1", "x$", "x$$", "x1$", "a_b", "a-b", "ab", "a b", "Ljava/lang/String;", "(I)V", "(II)V", "()V", "[I", "I",
        "\u00e9", "e", "E", "f", "\u00df", "ss", "SS", "st", "\u00e6", "ae", "af", "e\u0308\u0301", "e\u0344",
        "\u0660", "\u06610", "10", "1\u0660", "a\u0000", "a", "\ud83d\ude00", "\ud83d\ude01", "\u4e00", "\uffff",
        "\u0308\u0301", "\u0344", "\u0301\u0308", "\ud900\udc61", "\ud900\udc62", "b\ud900\udc61"};
    for (String a : fixed) for (String b : fixed) pairs.add(new String[] {a, b});
    for (int i = 0; i < 3000; i++) {
      String[] pr = new String[2];
      for (int k = 0; k < 2; k++) {
        int len = rnd.nextInt(7);
        StringBuilder sb = new StringBuilder();
        for (int j = 0; j < len; j++) sb.append(alphabet[rnd.nextInt(alphabet.length)]);
        pr[k] = sb.toString();
      }
      if (rnd.nextInt(4) == 0) pr[1] = pr[0].substring(0, rnd.nextInt(pr[0].length() + 1)) + pr[1];
      pairs.add(pr);
    }
    for (String[] pr : pairs) {
      String a = pr[0], b = pr[1];
      v.append(hex(a)).append('\t').append(hex(b)).append('\t')
          .append(VisitOrder.compare(a, b)).append('\t')
          .append(VisitOrder.compareShortFirst(a, b)).append('\t')
          .append(VisitOrder.compareNestaware(a, b)).append('\t')
          .append(VisitOrder.compareShortFirstNestaware(a, b)).append('\t')
          .append(VisitOrder.compareNullLast(a, b)).append('\n');
    }
    Files.writeString(Path.of("vectors.txt"), v.toString());
  }
}
