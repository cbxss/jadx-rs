import java.io.*; import java.util.*; import java.nio.file.*;
import net.fabricmc.mappingio.*; import net.fabricmc.mappingio.format.tiny.*;
public class Dump {
  static class Rec implements MappingVisitor {
    StringBuilder sb = new StringBuilder(); int passes; boolean multi; int pass = 0; boolean skipHeader2; boolean noHdr;
    Rec(int passes, boolean multi, boolean skipHeader2){this.passes=passes;this.multi=multi;this.skipHeader2=skipHeader2;}
    void p(String s){sb.append(s).append('\n');}
    public Set<MappingFlag> getFlags(){ return multi? EnumSet.of(MappingFlag.NEEDS_MULTIPLE_PASSES) : MappingFlag.NONE; }
    public boolean visitHeader(){ p("header"); return !(skipHeader2 && pass>0) && !noHdr; }
    public void visitNamespaces(String s, List<String> d){ p("namespaces "+s+" "+d); }
    public void visitMetadata(String k, String v){ p("metadata "+k+" "+v); }
    public boolean visitContent(){ p("content"); return true; }
    public boolean visitClass(String n){ p("class "+n); return !n.equals("skip"); }
    public boolean visitField(String n, String d){ p("field "+n+" "+d); return true; }
    public boolean visitMethod(String n, String d){ p("method "+n+" "+d); return true; }
    public boolean visitMethodArg(int a, int l, String n){ p("arg "+a+" "+l+" "+n); return true; }
    public boolean visitMethodVar(int r, int l, int s, int e, String n){ p("var "+r+" "+l+" "+s+" "+e+" "+n); return true; }
    public boolean visitEnd(){ p("end"); pass++; return pass>=passes; }
    public void visitDstName(MappedElementKind k, int ns, String n){ p("dstName "+k+" "+ns+" "+n); }
    public boolean visitElementContent(MappedElementKind k){ p("elementContent "+k); return true; }
    public void visitComment(MappedElementKind k, String c){ p("comment "+k+" "+c); }
  }
  static Rec nohdr(){ Rec r = new Rec(2,true,false); r.noHdr = true; return r; }
  public static void main(String[] a) throws Exception {
    String mode = a[0]; String f = a[1];
    try {
      if (mode.equals("ns")) { System.out.print(Tiny2FileReader.getNamespaces(Files.newBufferedReader(Paths.get(f))) + "\n"); return; }
      Rec r = mode.equals("read") ? new Rec(1,false,false) : mode.equals("multi") ? new Rec(2,true,true) : mode.equals("nohdr") ? nohdr() : new Rec(2,false,false);
      try { Tiny2FileReader.read(Files.newBufferedReader(Paths.get(f)), r); }
      finally { System.out.print(r.sb); }
    } catch (Throwable t) { System.out.print("EXC " + t + "\n"); }
  }
}
