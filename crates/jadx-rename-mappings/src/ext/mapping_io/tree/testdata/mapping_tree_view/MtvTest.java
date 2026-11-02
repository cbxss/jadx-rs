// Fixture generator for tree/mapping_tree_view.rs. Run from this directory:
//   javac -cp mapping-io-0.8.0.jar MtvTest.java && java -cp mapping-io-0.8.0.jar:. MtvTest > expected.txt
import net.fabricmc.mappingio.*;
import net.fabricmc.mappingio.format.*;
import net.fabricmc.mappingio.tree.*;
import net.fabricmc.mappingio.tree.MappingTreeView.*;
import java.io.*;
import java.nio.file.*;
import java.util.*;
import java.util.function.*;

public class MtvTest {
  static final String[][] INPUTS = {
    {"in.tiny2", "TINY_2_FILE"}, {"in.tiny1", "TINY_FILE"}, {"in.mapping", "ENIGMA_FILE"},
    {"in.txt", "PROGUARD_FILE"}, {"in.srg", "SRG_FILE"}, {"in.tsrg", "TSRG_2_FILE"}, {"in.jobf", "JOBF_FILE"},
  };

  static String t(Supplier<Object> s) {
    try { Object o = s.get(); return o instanceof ElementMappingView ? el((ElementMappingView) o) : String.valueOf(o); }
    catch (RuntimeException e) { return "!" + e; }
  }

  static String el(ElementMappingView v) {
    if (v == null) return "null";
    if (v instanceof ClassMappingView) return "class " + v.getSrcName();
    if (v instanceof FieldMappingView) return "field " + v.getSrcName() + " " + ((MemberMappingView) v).getSrcDesc();
    if (v instanceof MethodMappingView) return "method " + v.getSrcName() + " " + ((MemberMappingView) v).getSrcDesc();
    if (v instanceof MethodArgMappingView) return "arg " + ((MethodArgMappingView) v).getArgPosition();
    return "var " + ((MethodVarMappingView) v).getLvtRowIndex();
  }

  static String common(ElementMappingView v, int max) {
    List<String> d = new ArrayList<>();
    for (int i = 0; i < max; i++) d.add(v.getDstName(i));
    return "src=" + v.getSrcName() + " dst=" + d + " comment=" + v.getComment() + " name-1=" + v.getName(-1);
  }

  public static void main(String[] a) throws Exception {
    for (String[] in : INPUTS) {
      MemoryMappingTree mt = new MemoryMappingTree();
      MappingReader.read(Paths.get(in[0]), MappingFormat.valueOf(in[1]), mt);
      MappingTreeView tree = mt;
      int max = tree.getMaxNamespaceId();
      System.out.println("== " + in[0] + " " + in[1]);
      System.out.println("src " + tree.getSrcNamespace() + " dst " + tree.getDstNamespaces() + " max " + max + " min " + tree.getMinNamespaceId());
      for (String ns : new String[] {tree.getSrcNamespace(), max > 0 ? tree.getDstNamespaces().get(0) : "x", "bogus"})
        System.out.println("nsId " + ns + " " + tree.getNamespaceId(ns));
      System.out.println("nsName -1 " + tree.getNamespaceName(-1) + " 0 " + t(() -> tree.getNamespaceName(0)));
      // getNamespaceName(max) is not dumped: its IndexOutOfBoundsException text depends on the
      // List class the reader passed to visitNamespaces (SingletonList vs ArrayList).
      for (ClassMappingView c : tree.getClasses()) {
        System.out.println("class " + common(c, max) + " name0=" + t(() -> c.getName(0)) + " nameNs=" + t(() -> c.getName(tree.getDstNamespaces().isEmpty() ? "x" : tree.getDstNamespaces().get(0))) + " tree=" + (c.getTree() == tree));
        for (FieldMappingView f : c.getFields())
          System.out.println("  field " + common(f, max) + " desc=" + f.getSrcDesc() + " owner=" + f.getOwner().getSrcName() + " desc0=" + t(() -> f.getDesc(0)) + " dstDesc0=" + t(() -> f.getDstDesc(0)) + " desc-1=" + f.getDesc(-1));
        for (MethodMappingView m : c.getMethods()) {
          System.out.println("  method " + common(m, max) + " desc=" + m.getSrcDesc() + " owner=" + m.getOwner().getSrcName() + " desc0=" + t(() -> m.getDesc(0)) + " dstDesc0=" + t(() -> m.getDstDesc(0)));
          for (MethodArgMappingView p : m.getArgs())
            System.out.println("    arg " + p.getArgPosition() + " " + p.getLvIndex() + " " + common(p, max) + " method=" + p.getMethod().getSrcName());
          for (MethodVarMappingView v : m.getVars())
            System.out.println("    var " + v.getLvtRowIndex() + " " + v.getLvIndex() + " " + v.getStartOpIdx() + " " + v.getEndOpIdx() + " " + common(v, max) + " method=" + v.getMethod().getSrcName());
        }
      }
      ClassMappingView ca = tree.getClass("a/A");
      System.out.println("getClass a/A " + el(ca));
      System.out.println("getClass nope " + el(tree.getClass("nope")));
      System.out.println("getClass com/x/Alpha@0 " + t(() -> tree.getClass("com/x/Alpha", 0)));
      System.out.println("getClass a/A@-1 " + t(() -> tree.getClass("a/A", -1)));
      System.out.println("identity " + (ca == tree.getClasses().iterator().next()));
      if (ca != null) {
        String[][] fq = {{"f1", "I"}, {"f1", null}, {"f1", "J"}, {"f2", null}, {"nope", null}};
        for (String[] q : fq) System.out.println("getField " + q[0] + " " + q[1] + " " + el(ca.getField(q[0], q[1])));
        String[][] mq = {{"m1", null}, {"m1", "(ILa/B;)"}, {"m1", "(ILa/B;)La/A;"}, {"m1", "(I)V"}, {"m1", "(ILa/B;)La/A;X"}, {"m2", "()V"}, {"nope", "()V"}};
        for (String[] q : mq) System.out.println("getMethod " + q[0] + " " + q[1] + " " + el(ca.getMethod(q[0], q[1])));
        System.out.println("getField count@0 " + t(() -> ca.getField("count", null, 0)));
        System.out.println("getField count@0 I " + t(() -> ca.getField("count", "I", 0)));
        System.out.println("getMethod make@0 " + t(() -> ca.getMethod("make", null, 0)));
        System.out.println("getMethod make@0 (I " + t(() -> ca.getMethod("make", "(ILcom/x/Beta;)", 0)));
        System.out.println("getMethod make@0 full " + t(() -> ca.getMethod("make", "(ILcom/x/Beta;)Lcom/x/Alpha;", 0)));
        System.out.println("getMethod m1@-1 " + t(() -> ca.getMethod("m1", null, -1)));
        System.out.println("tree.getField " + t(() -> tree.getField("a/A", "f1", null)));
        System.out.println("tree.getField@0 " + t(() -> tree.getField("com/x/Alpha", "count", "I", 0)));
        System.out.println("tree.getMethod " + t(() -> tree.getMethod("a/A", "m1", null)));
        System.out.println("tree.getMethod@0 " + t(() -> tree.getMethod("com/x/Alpha", "make", null, 0)));
        System.out.println("tree.getMethod nope " + t(() -> tree.getMethod("nope", "m1", null)));
        System.out.println("member identity " + (ca.getField("f1", null) == ca.getField("f1", "I")));
        System.out.println("getDstName -1 " + t(() -> ca.getDstName(-1)));
        System.out.println("getDstName max " + t(() -> ca.getDstName(max)));
      }
      ClassMappingView cc = tree.getClass("a/C");
      if (cc != null) {
        String[][] mq = {{"m3", null}, {"m3", "(J)V"}, {"m3", "(J)"}, {"m3", "(I)"}, {"m3", "(Z)V"}};
        for (String[] q : mq) System.out.println("a/C getMethod " + q[0] + " " + q[1] + " " + el(cc.getMethod(q[0], q[1])));
        System.out.println("a/C getMethod goLong@0 " + t(() -> cc.getMethod("goLong", null, 0)));
      }
      System.out.println("mapClassName a/A@0 " + t(() -> tree.mapClassName("a/A", 0)));
      System.out.println("mapClassName a/A@-1 " + t(() -> tree.mapClassName("a/A", -1)));
      System.out.println("mapClassName a/Z@0 " + t(() -> tree.mapClassName("a/Z", 0)));
      System.out.println("mapClassName com/x/Alpha 0->-1 " + t(() -> tree.mapClassName("com/x/Alpha", 0, -1)));
      System.out.println("mapDesc " + t(() -> tree.mapDesc("(La/A;[La/B;ILa/Z;)La/C;", 0)));
      System.out.println("mapDesc range " + t(() -> tree.mapDesc("XX(La/A;)VYY", 2, 10, 0)));
      System.out.println("mapDesc same " + t(() -> tree.mapDesc("La/A;", 0, 0)));
      System.out.println("mapDesc bad " + t(() -> tree.mapDesc("(La/A", 0)));
    }
  }
}
