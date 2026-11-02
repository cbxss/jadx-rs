// Generates coded_input_stream_expected.txt: javac -cp protobuf-java-3.25.3.jar -d out Cis.java && java -cp out:protobuf-java-3.25.3.jar Cis < coded_input_stream_cases.txt 2>/dev/null | grep -v ^WARNING
import com.google.protobuf.*;
import java.io.*;
import java.util.*;

public class Cis {
  static class Trickle extends ByteArrayInputStream {
    Trickle(byte[] b) { super(b); }
    @Override public synchronized int read(byte[] b, int off, int len) { return super.read(b, off, Math.min(len, 3)); }
    @Override public synchronized int available() { return 0; }
    @Override public synchronized long skip(long n) { return super.skip(Math.min(n, 2)); }
  }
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
  static String esc(String s) {
    StringBuilder sb = new StringBuilder();
    for (char c : s.toCharArray()) { if (c < 0x20 || c > 0x7e) sb.append(String.format("\\u%04x", (int) c)); else sb.append(c); }
    return sb.toString();
  }
  static String hexOf(byte[] b) { StringBuilder sb = new StringBuilder(); for (byte x : b) sb.append(String.format("%02x", x)); return sb.toString(); }
  static String unk(CodedInputStream in) throws IOException {
    StringBuilder sb = new StringBuilder("{");
    while (true) {
      int tag = in.readTag();
      if (tag == 0) break;
      int num = tag >>> 3;
      switch (tag & 7) {
        case 0: sb.append(num).append("v").append(in.readInt64()).append(","); break;
        case 1: sb.append(num).append("x").append(in.readFixed64()).append(","); break;
        case 2: sb.append(num).append("b").append(hexOf(in.readBytes().toByteArray())).append(","); break;
        case 3: {
          final String[] r = new String[1];
          // readGroup with a builder: emulate via Empty.Builder? use UnknownFieldSet builder
          UnknownFieldSet.Builder sub = UnknownFieldSet.newBuilder();
          in.readGroup(num, sub, ExtensionRegistryLite.getEmptyRegistry());
          sb.append(num).append("g").append(sub.build().asMap().keySet()).append(",");
          break;
        }
        case 4: sb.append("END"); return sb.append("}").toString();
        case 5: sb.append(num).append("f").append(in.readFixed32()).append(","); break;
        default: throw new RuntimeException("wt");
      }
    }
    return sb.append("}").toString();
  }
  static String run(CodedInputStream in, String ops) {
    StringBuilder out = new StringBuilder();
    try {
      for (String op : ops.split(" ")) {
        String r;
        switch (op) {
          case "tag": r = "" + in.readTag(); break;
          case "i32": r = "" + in.readInt32(); break;
          case "i64": r = "" + in.readInt64(); break;
          case "u64": r = "" + in.readUInt64(); break;
          case "s32": r = "" + in.readSInt32(); break;
          case "s64": r = "" + in.readSInt64(); break;
          case "f32": r = "" + in.readFixed32(); break;
          case "f64": r = "" + in.readFixed64(); break;
          case "flt": r = "" + Float.floatToRawIntBits(in.readFloat()); break;
          case "dbl": r = "" + Double.doubleToRawLongBits(in.readDouble()); break;
          case "bool": r = "" + in.readBool(); break;
          case "str": r = esc(in.readString()); break;
          case "stru": r = esc(in.readStringRequireUtf8()); break;
          case "bytes": r = hexOf(in.readBytes().toByteArray()); break;
          case "barr": r = hexOf(in.readByteArray()); break;
          case "skip": r = "" + in.skipField(in.getLastTag()); break;
          case "skipmsg": in.skipMessage(); r = "ok"; break;
          case "end0": in.checkLastTagWas(0); r = "ok"; break;
          case "unk": r = unk(in); break;
          case "msg": r = in.readMessage(UnknownFieldSet.getDefaultInstance().getParserForType(), ExtensionRegistryLite.getEmptyRegistry()).asMap().keySet().toString(); break;
          case "slen": { String s = in.readString(); r = s.length() + ":" + s.hashCode(); break; }
          case "sulen": { String s = in.readStringRequireUtf8(); r = s.length() + ":" + s.hashCode(); break; }
          case "blen": { byte[] b = in.readByteArray(); int h = 0; for (byte x : b) h = h * 31 + x; r = b.length + ":" + h; break; }
          case "bslen": { byte[] b = in.readBytes().toByteArray(); int h = 0; for (byte x : b) h = h * 31 + x; r = b.length + ":" + h; break; }
          case "atend": r = "" + in.isAtEnd(); break;
          case "raw3": r = hexOf(in.readRawBytes(3)); break;
          case "skip3": in.skipRawBytes(3); r = "ok"; break;
          case "push2": r = "" + in.pushLimit(2); break;
          case "lim": r = in.getTotalBytesRead() + "/" + in.getBytesUntilLimit(); break;
          case "rec2": in.setRecursionLimit(2); r = "ok"; break;
          default: throw new RuntimeException(op);
        }
        out.append(r).append(";");
      }
    } catch (Throwable e) {
      out.append("!").append(e.getClass().getName()).append(": ").append(String.valueOf(e.getMessage()).replace("\n", "\\n"));
    }
    return out.toString();
  }
  public static void main(String[] a) throws Exception {
    BufferedReader br = new BufferedReader(new InputStreamReader(System.in));
    String line;
    while ((line = br.readLine()) != null) {
      if (line.isEmpty()) continue;
      String[] p = line.split("\\|");
      byte[] data = hex(p[0]);
      String ops = p[1].trim();
      String ra = run(CodedInputStream.newInstance(data), ops);
      String rs = run(CodedInputStream.newInstance(new ByteArrayInputStream(data)), ops);
      String rs4 = run(CodedInputStream.newInstance(new ByteArrayInputStream(data), 4), ops);
      String rt = run(CodedInputStream.newInstance(new Trickle(data)), ops);
      System.out.println("A " + ra + "\nS " + rs + "\n4 " + rs4 + "\nT " + rt);
    }
  }
}
