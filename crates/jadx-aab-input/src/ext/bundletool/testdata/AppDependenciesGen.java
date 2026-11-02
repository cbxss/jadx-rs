// Generates the fixtures of app_dependencies.rs from the real bundletool 1.18.3 classes on
// protobuf-java 3.25.3:
//   javac -cp protobuf-java-3.25.3.jar:bundletool-1.18.3.jar -d out AppDependenciesGen.java
//   java -cp out:<same jars> AppDependenciesGen desc > app_dependencies_descriptor.txt
//   java -cp out:<same jars> AppDependenciesGen < app_dependencies_cases.txt > app_dependencies_expected.txt
// `desc`: every message of AppDependenciesOuterClass.getDescriptor() (nested types after their parent).
// Case line: `<Type>|<hex bytes>` (`<Type>` = Java nested name in `AppDependenciesOuterClass`, e.g.
// `Library.Digests`; `XX*N` =
// byte repeated N times); `#` lines and blank lines are skipped. Output per case:
// `OK <getSerializedSize()> <dump> <toString()>` or `ERR <exception>`, where <dump> calls every
// generated getter by reflection (fields in declaration order, then the oneof cases; `?<hasX()>` for
// every field with presence: all singular fields of this proto2 file); a message of another file
// (google/protobuf/wrappers.proto) is dumped as `<full name>[<getSerializedSize()>]` (its content is
// in toString()). `\`, newline are escaped.
import com.google.protobuf.*;
import com.google.protobuf.Descriptors.*;
import java.io.*;
import java.lang.reflect.Method;
import java.util.*;

public class AppDependenciesGen {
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

  static String cap(String s) { return Character.toUpperCase(s.charAt(0)) + s.substring(1); }

  static String camel(String s) {
    StringBuilder sb = new StringBuilder();
    boolean up = true;
    for (char c : s.toCharArray()) {
      if (c == '_') { up = true; continue; }
      if (Character.isDigit(c)) { sb.append(c); up = true; continue; }
      sb.append(up ? Character.toUpperCase(c) : c);
      up = false;
    }
    return sb.toString();
  }

  static Object call(Object o, String name, Object... args) throws Exception {
    Class<?>[] types = new Class<?>[args.length];
    for (int i = 0; i < args.length; i++) types[i] = int.class;
    Method m = o.getClass().getMethod(name, types);
    return m.invoke(o, args);
  }

  static String q(String s) {
    return "\"" + s.replace("\\", "\\\\").replace("\"", "\\\"").replace("\n", "\\n").replace("\0", "\\0") + "\"";
  }

  static String scalar(FieldDescriptor fd, Object v) {
    switch (fd.getJavaType()) {
      case STRING: return q((String) v);
      case BYTE_STRING: {
        StringBuilder sb = new StringBuilder("0x");
        for (byte b : ((ByteString) v).toByteArray()) sb.append(String.format("%02x", b));
        return sb.toString();
      }
      default: return String.valueOf(v);
    }
  }

  static String dump(Message m) throws Exception {
    if (!m.getDescriptorForType().getFile().getName().equals("app_dependencies.proto"))
      return m.getDescriptorForType().getFullName() + "[" + m.getSerializedSize() + "]";
    Descriptor d = m.getDescriptorForType();
    StringBuilder sb = new StringBuilder(d.getName()).append("{");
    boolean first = true;
    for (FieldDescriptor fd : d.getFields()) {
      if (!first) sb.append(",");
      first = false;
      String c = camel(fd.getName());
      sb.append(fd.getName());
      if (fd.isRepeated()) {
        int n = (Integer) call(m, "get" + c + "Count");
        List<?> list = (List<?>) call(m, "get" + c + "List");
        if (list.size() != n) throw new RuntimeException("count");
        sb.append("#").append(n).append("=[");
        for (int i = 0; i < n; i++) {
          if (i > 0) sb.append(",");
          Object e = call(m, "get" + c, i);
          if (!e.equals(list.get(i))) throw new RuntimeException("list");
          if (fd.getJavaType() == FieldDescriptor.JavaType.MESSAGE) sb.append(dump((Message) e));
          else if (fd.getJavaType() == FieldDescriptor.JavaType.ENUM) {
            List<?> vl = (List<?>) call(m, "get" + c + "ValueList");
            if (!vl.get(i).equals(call(m, "get" + c + "Value", i))) throw new RuntimeException("vlist");
            sb.append(vl.get(i)).append("/").append(((java.lang.Enum<?>) e).name());
          } else sb.append(scalar(fd, e));
        }
        sb.append("]");
        continue;
      }
      boolean hasHas = fd.hasPresence();
      boolean has = hasHas && (Boolean) call(m, "has" + c);
      if (hasHas) sb.append("?").append(has);
      Object v = call(m, "get" + c);
      if (fd.getJavaType() == FieldDescriptor.JavaType.MESSAGE) {
        if (has) sb.append("=").append(dump((Message) v));
        else if (((Message) v).getSerializedSize() != 0) throw new RuntimeException("default");
      } else if (fd.getJavaType() == FieldDescriptor.JavaType.ENUM) {
        sb.append("=").append(call(m, "get" + c + "Value")).append("/").append(((java.lang.Enum<?>) v).name());
      } else {
        sb.append("=").append(scalar(fd, v));
        if (fd.getJavaType() == FieldDescriptor.JavaType.STRING) {
          ByteString b = (ByteString) call(m, "get" + c + "Bytes");
          sb.append("/").append(b.size());
        }
      }
    }
    for (OneofDescriptor od : d.getOneofs()) {
      Object cs = call(m, "get" + camel(od.getName()) + "Case");
      sb.append(",case:").append(od.getName()).append("=").append(((java.lang.Enum<?>) cs).name()).append("/")
          .append(((Internal.EnumLite) cs).getNumber());
    }
    return sb.append("}").toString();
  }

  static void desc(Descriptor d, PrintStream out) {
    out.println("message " + d.getFullName() + " oneofs=" + d.getOneofs().stream().map(o -> o.getName()).toList());
    for (FieldDescriptor fd : d.getFields()) {
      String t = fd.getType().name();
      if (fd.getType() == FieldDescriptor.Type.MESSAGE) t += ":" + fd.getMessageType().getFullName();
      if (fd.getType() == FieldDescriptor.Type.ENUM) t += ":" + fd.getEnumType().getFullName();
      out.println("  " + fd.getName() + "=" + fd.getNumber() + " " + t + (fd.isRepeated() ? " repeated" : "")
          + (fd.getContainingOneof() != null ? " oneof=" + fd.getContainingOneof().getIndex() : ""));
    }
    for (EnumDescriptor e : d.getEnumTypes()) desc(e, out);
    for (Descriptor n : d.getNestedTypes()) desc(n, out);
  }

  static void desc(EnumDescriptor e, PrintStream out) {
    StringBuilder sb = new StringBuilder("enum " + e.getFullName() + (e.isClosed() ? " closed" : " open"));
    for (EnumValueDescriptor v : e.getValues()) sb.append(" ").append(v.getName()).append("=").append(v.getNumber());
    out.println(sb);
  }

  public static void main(String[] a) throws Exception {
    PrintStream out = new PrintStream(System.out, true, "UTF-8");
    if (a.length > 0 && a[0].equals("desc")) {
      for (EnumDescriptor e : com.android.bundle.AppDependenciesOuterClass.getDescriptor().getEnumTypes()) desc(e, out);
      for (Descriptor d : com.android.bundle.AppDependenciesOuterClass.getDescriptor().getMessageTypes()) desc(d, out);
      return;
    }
    BufferedReader br = new BufferedReader(new InputStreamReader(System.in, "UTF-8"));
    String line;
    while ((line = br.readLine()) != null) {
      if (line.isEmpty() || line.startsWith("#")) continue;
      String[] p = line.split("\\|", -1);
      String r;
      try {
        Class<?> c = Class.forName("com.android.bundle.AppDependenciesOuterClass$" + p[0].trim().replace('.', '$'));
        byte[] data = hex(p[1]);
        Message m = (Message) c.getMethod("parseFrom", byte[].class).invoke(null, (Object) data);
        Message m2 = (Message) c.getMethod("parseFrom", InputStream.class).invoke(null, new ByteArrayInputStream(data));
        if (!m.equals(m2)) throw new RuntimeException("stream");
        r = "OK " + m.getSerializedSize() + " " + dump(m) + " " + m.toString();
      } catch (java.lang.reflect.InvocationTargetException e) {
        r = "ERR " + e.getCause();
      }
      out.println(r.replace("\\", "\\\\").replace("\n", "\\n"));
    }
  }
}
