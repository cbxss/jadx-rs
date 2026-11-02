import java.nio.file.*;
import java.util.*;
import java.util.stream.*;
import net.fabricmc.mappingio.*;
import net.fabricmc.mappingio.format.enigma.*;
import static net.fabricmc.mappingio.MappedElementKind.*;

public class Dump {
  static void dump(Path root) throws Exception {
    try (Stream<Path> s = Files.walk(root)) {
      for (Path p : s.sorted().collect(Collectors.toList())) {
        if (p.equals(root)) continue;
        String rel = root.relativize(p).toString();
        if (Files.isDirectory(p)) System.out.println("DIR " + rel);
        else System.out.println("FILE " + rel + "\n" + new String(Files.readAllBytes(p), "UTF-8").replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n\n") + "<EOF>");
      }
    }
  }
  static void cls(MappingWriter w, String src, String dst) throws Exception {
    if (w.visitClass(src)) {
      if (dst != null) w.visitDstName(CLASS, 0, dst);
      w.visitElementContent(CLASS);
    }
  }
  public static void main(String[] a) throws Exception {
    Path base = Paths.get(a[0]);
    // scenario 1: non-contiguous classes of one file, nested inner, dirs cleanup
    Path out = base.resolve("s1");
    Files.createDirectories(out.resolve("old/deep"));
    Files.write(out.resolve("old/deep/x.mapping"), "CLASS x\n".getBytes());
    Files.write(out.resolve("old/keep.txt"), "k\n".getBytes());
    Files.createDirectories(out.resolve("empty"));
    Files.write(out.resolve("top.mapping"), "CLASS top\n".getBytes());
    MappingWriter w = new EnigmaDirWriter(out, true);
    System.out.println("header " + w.visitHeader());
    w.visitNamespaces("official", Arrays.asList("named"));
    System.out.println("content " + w.visitContent());
    cls(w, "a", "com/example/Foo");
    w.visitComment(CLASS, "multi\nline\tcomment\\x\n");
    if (w.visitField("f", "I")) { w.visitDstName(FIELD, 0, "count"); w.visitElementContent(FIELD); }
    System.out.println("fieldNoDesc " + w.visitField("g", null));
    if (w.visitMethod("m", "()V")) { w.visitDstName(METHOD, 0, "run"); w.visitDstName(METHOD, 1, "ignored"); w.visitElementContent(METHOD);
      if (w.visitMethodArg(0, 1, null)) { w.visitDstName(METHOD_ARG, 0, "p"); w.visitElementContent(METHOD_ARG); w.visitComment(METHOD_ARG, "arg c"); }
      System.out.println("var " + w.visitMethodVar(0, 2, 0, 1, null));
    }
    cls(w, "b", "com/example/Bar");
    cls(w, "a$c", "com/example/Foo$Inner");
    cls(w, "a$c$d", "com/example/Foo$Inner$Deep");
    cls(w, "a$e$f", null);
    cls(w, "b$1", "com/example/Bar$1");
    cls(w, "pkg/x$y", "pkg/x$Y");
    cls(w, "nodst", null);
    cls(w, "q", "q2/$Weird$In");
    System.out.println("end " + w.visitEnd());
    dump(out);
    // scenario 2: deleteExisting=false, append to existing file
    Path out2 = base.resolve("s2");
    Files.createDirectories(out2.resolve("com"));
    Files.write(out2.resolve("com/A.mapping"), "CLASS com/A\n\tCLASS B\n\t\tCLASS C X\n\tFIELD a b I\n".getBytes());
    Files.write(out2.resolve("stale.mapping"), "CLASS stale\n".getBytes());
    w = new EnigmaDirWriter(out2, false);
    System.out.println("header " + w.visitHeader());
    cls(w, "com/A$B$C", null);
    cls(w, "com/A$B$D", "com/A$B$E");
    cls(w, "com/A$Z", null);
    w.visitEnd();
    dump(out2);
    // scenario 3: invalid name
    Path out3 = base.resolve("s3");
    w = new EnigmaDirWriter(out3, true);
    w.visitHeader();
    try { cls(w, "a", "../../evil"); } catch (Throwable t) { System.out.println("ERR " + t); }
    System.out.println("exists " + Files.exists(out3));
    // scenario 4: header on missing dir, then close without classes
    Path out4 = base.resolve("s4/none");
    w = new EnigmaDirWriter(out4, true);
    System.out.println("header " + w.visitHeader());
    w.close(); w.close();
    System.out.println("exists " + Files.exists(out4));
  }
}
