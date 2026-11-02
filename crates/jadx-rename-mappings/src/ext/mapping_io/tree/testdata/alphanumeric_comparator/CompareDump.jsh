// Differential fixture. First "S <hex>" per string (UTF-16 units in hex joined by '.', "-" for
// the empty string), then per string i one line "R" + for every string j " c/r/p" where
//   c = Collator.getInstance(ROOT).compare(si, sj), r = new AlphanumericComparator(ROOT).compare(si, sj),
//   p = new AlphanumericComparator().compare(si, sj).
// Run: jshell -q --class-path mapping-io-0.8.0.jar CompareDump.jsh > expected.txt   (OpenJDK 25.0.4)
import java.text.*;
import java.lang.reflect.*;
var cls = Class.forName("net.fabricmc.mappingio.tree.AlphanumericComparator");
var k0 = cls.getDeclaredConstructor(); k0.setAccessible(true);
var k1 = cls.getDeclaredConstructor(java.util.Locale.class); k1.setAccessible(true);
var plain = (Comparator<CharSequence>) k0.newInstance();
var root = (Comparator<CharSequence>) k1.newInstance(java.util.Locale.ROOT);
var coll = Collator.getInstance(java.util.Locale.ROOT);
String hex(String s) { if (s.isEmpty()) return "-"; return String.join(".", s.chars().mapToObj(ch -> String.format("%04x", ch)).toList()); }
var fixed = new ArrayList<String>(List.of("", "a", "A", "b", "B", "_", "$", "a1", "a2", "a10", "a01", "a001", "a0", "a00", "a000",
  "class1", "class2", "class10", "class_10", "Class10", "a1b2", "a1b10", "a01b", "a1b", "007", "7", "07", "70", "0", "00",
  "x0y", "x00y", "x000", "1a", "10a", "9a", "a١", "a٢", "a١٠", "a１", "a０１", "é", "e", "E", "É",
  "ß", "ss", "SS", "Ss", "æ", "ae", "AE", "þ", "th", "TH", "a-b", "ab", "a­b", "a b", "a\u0000b", "à", "à",
  "中", "丮", "a😀", "a😁", "a\uD800", "a\uDC00", "񐁁", "a񀁡", "เก", "$1", "a$1", "a$10",
  "Lcom/a/b;", "com/a/b", "com/a/B", "com/a/b10", "com/a/b9", "net/minecraft/class_1234", "net/minecraft/class_123", "method_10", "method_9",
  "field_1a", "field_1A", "١", "1", "١٢", "12", "a1٢"));
var rnd = new Random(42);
String pool = "aAbBzZ0123456789000_$-/.;éÉßæ̀١１ \u0000";
for (int i = 0; i < 70; i++) { var sb = new StringBuilder(); int n = rnd.nextInt(7); for (int j = 0; j < n; j++) { if (rnd.nextInt(12) == 0) sb.append((char) rnd.nextInt(0x10000)); else sb.append(pool.charAt(rnd.nextInt(pool.length()))); } fixed.add(sb.toString()); }
for (var s : fixed) System.out.println("S " + hex(s));
for (var s1 : fixed) { var sb = new StringBuilder("R"); for (var s2 : fixed) sb.append(" " + coll.compare(s1, s2) + "/" + root.compare(s1, s2) + "/" + plain.compare(s1, s2)); System.out.println(sb); }
/exit
