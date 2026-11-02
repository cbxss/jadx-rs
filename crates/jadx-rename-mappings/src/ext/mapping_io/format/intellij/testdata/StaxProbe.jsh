// Expected output generator for the stream-level tests of migration_map_file_reader.rs (JDK 25
// built-in SJSXP, the XMLInputFactory MigrationMapFileReader uses):
//   jshell -R-Dfixtures=stax_probe StaxProbe.jsh > stax_probe_dump.txt
import javax.xml.stream.*;
import java.nio.file.*;
import java.io.*;
import java.util.*;
String esc(String s) { if (s == null) return "null"; StringBuilder b = new StringBuilder(); for (char c : s.toCharArray()) { if (c < 0x20 || c > 0x7e) b.append(String.format("\\u%04x", (int)c)); else b.append(c);} return b.toString(); }
String run(String in) {
  StringBuilder sb = new StringBuilder();
  try {
    XMLStreamReader r = XMLInputFactory.newInstance().createXMLStreamReader(new StringReader(in));
    sb.append("created\n");
    while (r.hasNext()) {
      int ev = r.next();
      if (ev == 1) {
        sb.append("S ").append(r.getLocalName()).append(" ").append(r.getLocation().getLineNumber()).append(":").append(r.getLocation().getColumnNumber());
        for (String a : new String[]{"value","type","oldName","newName"}) { String v = r.getAttributeValue(null, a); if (v != null) sb.append(" ").append(a).append("=").append(esc(v)); }
        sb.append("\n");
      } else if (ev == 2) {
        sb.append("E ").append(r.getLocalName()).append("\n");
      } else if (ev == 8) sb.append("END\n");
    }
  } catch (Throwable t) { sb.append("! ").append(esc(String.valueOf(t))).append("\n"); }
  return sb.toString();
}
String dir = System.getProperty("fixtures");
String[] names = new File(dir).list(); Arrays.sort(names);
for (String n : names) {
  String content = new String(Files.readAllBytes(Paths.get(dir, n)), "UTF-8");
  System.out.print("== " + n + "\n" + run(content));
}
/exit
