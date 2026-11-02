// Generates text_format_expected.txt (the `toString()` = `TextFormat.printer().printToString` of each
// case, `\` and newline escaped):
//   javac -cp protobuf-java-3.25.3.jar:aapt2-proto-9.2.1-15009934.jar:bundletool-1.18.3.jar -d out TextFormatGen.java
//   java -cp out:<same jars> TextFormatGen < text_format_cases.txt > text_format_expected.txt
// Case line: `<type>|<hex bytes>`; `#` lines and blank lines are skipped.
import com.google.protobuf.*;
import java.io.*;

public class TextFormatGen {
  static byte[] hex(String h) {
    ByteArrayOutputStream o = new ByteArrayOutputStream();
    for (String t : h.trim().split(" +")) {
      if (t.isEmpty()) continue;
      String[] p = t.split("\\*");
      int n = p.length > 1 ? Integer.parseInt(p[1]) : 1;
      for (int i = 0; i < n; i++) o.write(Integer.parseInt(p[0], 16));
    }
    return o.toByteArray();
  }
  static Message parse(String type, byte[] d) throws Exception {
    switch (type) {
      case "Primitive": return com.android.aapt.Resources.Primitive.parseFrom(d);
      case "BundleConfig": return com.android.bundle.Config.BundleConfig.parseFrom(d);
      case "AppDependencies": return com.android.bundle.AppDependenciesOuterClass.AppDependencies.parseFrom(d);
      case "UncompressDexFiles": return com.android.bundle.Config.UncompressDexFiles.parseFrom(d);
      default: throw new RuntimeException(type);
    }
  }
  public static void main(String[] a) throws Exception {
    BufferedReader br = new BufferedReader(new InputStreamReader(System.in, "UTF-8"));
    PrintStream out = new PrintStream(System.out, true, "UTF-8");
    String line;
    while ((line = br.readLine()) != null) {
      if (line.isEmpty() || line.startsWith("#")) continue;
      String[] p = line.split("\\|");
      String r;
      try {
        Message m = parse(p[0].trim(), hex(p.length > 1 ? p[1] : ""));
        r = m.toString();
        if (!r.equals(TextFormat.printer().printToString(m))) throw new RuntimeException("mismatch");
      } catch (Throwable e) {
        r = "!" + e.getClass().getName() + ": " + e.getMessage();
      }
      out.println(r.replace("\\", "\\\\").replace("\n", "\\n"));
    }
  }
}
