// Dumps the Locale.ROOT RuleBasedCollator per-BMP-char collation elements and the BMP
// Character.isDigit ranges as Rust source (pasted into alphanumeric_comparator.rs).
// Run: jshell -q TableDump.jsh > table.rs.txt   (OpenJDK 25.0.4)
import java.text.*;
var c = (RuleBasedCollator) Collator.getInstance(java.util.Locale.ROOT);
List<Integer> orders(String s) { var it = c.getCollationElementIterator(s); var l = new ArrayList<Integer>(); int o; while ((o=it.next())!=CollationElementIterator.NULLORDER) l.add(o); return l; }
var sb = new StringBuilder();
sb.append("// decomposition=" + c.getDecomposition() + " strength=" + c.getStrength() + "\n");
sb.append("static ROOT_ORDERS: &[(u16, &[u32])] = &[\n");
for (int ch=0; ch<0x10000; ch++) { var o=orders(String.valueOf((char)ch)); if(o.size()==2&&o.get(0)==0x7FFF0000) continue;
  sb.append(String.format("\t(0x%04X, &[%s]),\n", ch, String.join(", ", o.stream().map(x -> String.format("0x%08X", x)).toList()))); }
sb.append("];\n\nstatic DIGIT_RANGES: &[(u16, u16)] = &[\n");
for (int ch=0; ch<0x10000; ch++) { if (!Character.isDigit((char)ch)) continue; int s=ch; while (ch+1<0x10000 && Character.isDigit((char)(ch+1))) ch++; sb.append(String.format("\t(0x%04X, 0x%04X),\n", s, ch)); }
sb.append("];\n");
System.out.print(sb);
/exit
