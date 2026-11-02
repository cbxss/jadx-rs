import net.fabricmc.mappingio.*;
import net.fabricmc.mappingio.tree.*;
import java.util.*;
import java.util.function.Supplier;

// Exercises the MappingTree mutators (setSrcNamespace / setDstNamespaces) on a MemoryMappingTree:
// return values, the guard exceptions, and dst-name remapping of a populated tree.
public class MtTest {
  static String t(Supplier<Object> f) {
    try {
      return String.valueOf(f.get());
    } catch (RuntimeException e) {
      return "!" + e;
    }
  }

  static void dump(MappingTree t) {
    System.out.println("src " + t.getSrcNamespace() + " dst " + t.getDstNamespaces());
    for (MappingTree.ClassMapping c : t.getClasses()) {
      StringBuilder sb = new StringBuilder("class " + c.getSrcName());
      for (int i = 0; i < t.getDstNamespaces().size(); i++) sb.append(" ").append(c.getDstName(i));
      System.out.println(sb);
      for (MappingTree.FieldMapping f : c.getFields()) {
        StringBuilder fb = new StringBuilder("  field " + f.getSrcName() + " " + f.getSrcDesc());
        for (int i = 0; i < t.getDstNamespaces().size(); i++) fb.append(" ").append(f.getDstName(i));
        System.out.println(fb);
      }
    }
  }

  public static void main(String[] a) throws Exception {
    System.out.println("== empty");
    MappingTree e = new MemoryMappingTree();
    System.out.println("setSrc " + t(() -> e.setSrcNamespace("a")));
    System.out.println("setSrc " + t(() -> e.setSrcNamespace("src")));
    System.out.println("setDst " + t(() -> e.setDstNamespaces(Arrays.asList("x", "y"))));
    System.out.println("setDst " + t(() -> e.setDstNamespaces(Arrays.asList("d", "d", "src"))));
    dump(e);
    System.out.println("setSrc " + t(() -> e.setSrcNamespace("d")));
    System.out.println("setDst " + t(() -> e.setDstNamespaces(Collections.emptyList())));
    dump(e);

    System.out.println("== populated");
    MemoryMappingTree p = new MemoryMappingTree();
    p.visitNamespaces("src", Arrays.asList("n1", "n2", "n3"));
    p.visitClass("A");
    p.visitDstName(MappedElementKind.CLASS, 0, "A1");
    p.visitDstName(MappedElementKind.CLASS, 1, "A2");
    p.visitDstName(MappedElementKind.CLASS, 2, "A3");
    p.visitField("f", "I");
    p.visitDstName(MappedElementKind.FIELD, 0, "f1");
    p.visitDstName(MappedElementKind.FIELD, 2, "f3");
    p.visitClass("B");
    p.visitDstName(MappedElementKind.CLASS, 1, "B2");
    p.visitEnd();
    dump(p);
    System.out.println("setSrc " + t(() -> p.setSrcNamespace("n2")));
    dump(p);
    System.out.println("setDst " + t(() -> p.setDstNamespaces(Arrays.asList("n1", "src"))));
    System.out.println("setDst " + t(() -> p.setDstNamespaces(Arrays.asList("n1", "n3", "n3"))));
    dump(p);
    System.out.println("setDst " + t(() -> p.setDstNamespaces(Arrays.asList("n3", "n1"))));
    dump(p);
    System.out.println("setDst " + t(() -> p.setDstNamespaces(Arrays.asList("n3", "n1", "n4"))));
    dump(p);
    System.out.println("setDst " + t(() -> p.setDstNamespaces(Arrays.asList("n3"))));
    dump(p);
    System.out.println("setDst " + t(() -> p.setDstNamespaces(Arrays.asList("n5", "n3"))));
    dump(p);
    System.out.println("setSrc " + t(() -> p.setSrcNamespace("other")));
    dump(p);

    System.out.println("== visit pass");
    MemoryMappingTree v = new MemoryMappingTree();
    System.out.println("visitHeader " + v.visitHeader());
    System.out.println("setSrc " + t(() -> v.setSrcNamespace("s")));
    v.visitNamespaces("s", Arrays.asList("d0"));
    System.out.println("setSrc " + t(() -> v.setSrcNamespace("s1")));
    System.out.println("setDst " + t(() -> v.setDstNamespaces(Arrays.asList("d"))));
    System.out.println("visitContent " + v.visitContent());
    System.out.println("visitClass " + v.visitClass("C"));
    v.visitDstName(MappedElementKind.CLASS, 0, "C0");
    System.out.println("visitEnd " + v.visitEnd());
    System.out.println("setSrc " + t(() -> v.setSrcNamespace("s2")));
    System.out.println("setDst " + t(() -> v.setDstNamespaces(Arrays.asList("d", "d0"))));
    dump(v);
    v.visitNamespaces("s2", Arrays.asList("d"));
    System.out.println("setSrc " + t(() -> v.setSrcNamespace("s3")));
    v.reset();
    System.out.println("setSrc " + t(() -> v.setSrcNamespace("s3")));
    dump(v);
  }
}
