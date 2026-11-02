// Generates pro_guard_writer_dump.txt (expected transcript of pro_guard_file_writer.rs tests):
// jshell --class-path mapping-io-0.8.0.jar:annotations.jar -q ProGuardWriterDump.jsh > pro_guard_writer_dump.txt
import java.io.*;
import java.util.*;
import net.fabricmc.mappingio.*;
import net.fabricmc.mappingio.format.proguard.*;
StringBuilder log = new StringBuilder();
interface Step { Object run() throws Exception; }
void step(String label, Step s) {
	try { Object r = s.run(); log.append(label).append(" -> ").append(r).append('\n'); }
	catch (Throwable t) { log.append(label).append(" !! ").append(t.getClass().getName()).append(": ").append(t.getMessage()).append('\n'); }
}
MappedElementKind CLS = MappedElementKind.CLASS, FLD = MappedElementKind.FIELD, MTH = MappedElementKind.METHOD;
// --- scenario 1: full visit pass, default namespace 0
StringWriter sw = new StringWriter();
ProGuardFileWriter w = new ProGuardFileWriter(sw);
step("flags", () -> w.getFlags());
step("header", () -> w.visitHeader());
step("namespaces", () -> { w.visitNamespaces("official", List.of("named", "other")); return null; });
step("meta", () -> { w.visitMetadata("k", "v"); return null; });
step("content", () -> w.visitContent());
step("class a", () -> w.visitClass("a"));
step("dst cls 1", () -> { w.visitDstName(CLS, 1, "ignored/Other"); return null; });
step("dst cls 0", () -> { w.visitDstName(CLS, 0, "net/example/Foo"); return null; });
step("dstdesc", () -> { w.visitDstDesc(CLS, 0, "Lx;"); return null; });
step("content cls", () -> w.visitElementContent(CLS));
step("comment", () -> { w.visitComment(CLS, "doc"); return null; });
step("field b", () -> w.visitField("b", "[[Ljava/lang/String;"));
step("dst fld 0", () -> { w.visitDstName(FLD, 0, "names"); return null; });
step("content fld", () -> w.visitElementContent(FLD));
step("field c nodesc", () -> w.visitField("c", null));
step("field d nodst", () -> w.visitField("d", "J"));
step("content fld nodst", () -> w.visitElementContent(FLD));
step("method e", () -> w.visitMethod("e", "(BSIJFDCZ[I[[La/b;Lx;)[J"));
step("dst mth 0", () -> { w.visitDstName(MTH, 0, "doIt"); return null; });
step("content mth", () -> w.visitElementContent(MTH));
step("arg", () -> w.visitMethodArg(0, 1, "p"));
step("var", () -> w.visitMethodVar(0, 1, 2, 3, "v"));
step("method f", () -> w.visitMethod("<init>", "()V"));
step("dst mth f", () -> { w.visitDstName(MTH, 0, "<init>"); return null; });
step("content mth f", () -> w.visitElementContent(MTH));
step("method g nodesc", () -> w.visitMethod("g", null));
step("class x nodst", () -> w.visitClass("x/Y$Z"));
step("content cls nodst", () -> w.visitElementContent(CLS));
step("field h", () -> w.visitField("h", "Z"));
step("dst fld h", () -> { w.visitDstName(FLD, 0, "flag"); return null; });
step("content fld h", () -> w.visitElementContent(FLD));
step("method i", () -> w.visitMethod("i", "(Ljava/util/List;)V"));
step("dst mth i", () -> { w.visitDstName(MTH, 0, "run"); return null; });
step("content mth i", () -> w.visitElementContent(MTH));
step("class q nodst", () -> w.visitClass("q"));
step("content cls q", () -> w.visitElementContent(CLS));
step("field r nodst", () -> w.visitField("r", "I"));
step("content fld r", () -> w.visitElementContent(FLD));
step("class s", () -> w.visitClass("s"));
step("dst cls s", () -> { w.visitDstName(CLS, 0, "pkg/S"); return null; });
step("content cls s", () -> w.visitElementContent(CLS));
step("field t", () -> w.visitField("t", "C"));
step("dst fld t", () -> { w.visitDstName(FLD, 0, "ch"); return null; });
step("content fld t", () -> w.visitElementContent(FLD));
step("class u", () -> w.visitClass("yé😀"));
step("dst cls u", () -> { w.visitDstName(CLS, 0, "中/Y"); return null; });
step("content cls u", () -> w.visitElementContent(CLS));
step("end", () -> w.visitEnd());
log.append("OUTPUT:\n").append(sw).append("END\n");
// --- scenario 2: constructors and namespaces
step("ctor neg", () -> new ProGuardFileWriter(new StringWriter(), -1));
step("ctor null writer", () -> new ProGuardFileWriter(null));
step("ctor null writer ns", () -> new ProGuardFileWriter(null, "named"));
step("ctor null ns", () -> new ProGuardFileWriter(new StringWriter(), (String) null));
StringWriter sw3 = new StringWriter();
ProGuardFileWriter w3 = new ProGuardFileWriter(sw3, "b");
step("ns string missing", () -> { w3.visitNamespaces("src", List.of("a", "c")); return null; });
step("ns string found", () -> { w3.visitNamespaces("src", List.of("a", "b")); return null; });
step("class m", () -> w3.visitClass("m"));
step("dst m 0", () -> { w3.visitDstName(CLS, 0, "A"); return null; });
step("dst m 1", () -> { w3.visitDstName(CLS, 1, "B"); return null; });
step("content m", () -> w3.visitElementContent(CLS));
step("close", () -> { w3.close(); return null; });
log.append("OUTPUT:\n").append(sw3).append("END\n");
StringWriter sw4 = new StringWriter();
ProGuardFileWriter w4 = new ProGuardFileWriter(sw4, 2);
step("ns int oob", () -> { w4.visitNamespaces("src", List.of("a", "b")); return null; });
step("ns int ok", () -> { w4.visitNamespaces("src", List.of("a", "b", "c")); return null; });
step("ns int empty", () -> { new ProGuardFileWriter(new StringWriter()).visitNamespaces("src", List.of()); return null; });
step("ns string empty", () -> { new ProGuardFileWriter(new StringWriter(), "x").visitNamespaces("src", List.of()); return null; });
// --- scenario 3: error paths
StringWriter sw2 = new StringWriter();
ProGuardFileWriter w2 = new ProGuardFileWriter(sw2);
step("cls before class", () -> { w2.visitDstName(CLS, 0, "X"); return w2.visitElementContent(CLS); });
step("fld before field", () -> { w2.visitDstName(FLD, 0, "X"); return w2.visitElementContent(FLD); });
step("mth before method", () -> { w2.visitDstName(MTH, 0, "X"); return w2.visitElementContent(MTH); });
step("class k", () -> w2.visitClass("k"));
step("fld bad char", () -> { w2.visitField("f", "Q"); w2.visitDstName(FLD, 0, "X"); return w2.visitElementContent(FLD); });
step("fld empty desc", () -> { w2.visitField("f", ""); w2.visitDstName(FLD, 0, "X"); return w2.visitElementContent(FLD); });
step("fld unterminated", () -> { w2.visitField("f", "La/b"); w2.visitDstName(FLD, 0, "X"); return w2.visitElementContent(FLD); });
step("fld L only", () -> { w2.visitField("f", "L"); w2.visitDstName(FLD, 0, "X"); return w2.visitElementContent(FLD); });
step("fld trailing", () -> { w2.visitField("f", "IJ"); w2.visitDstName(FLD, 0, "X"); return w2.visitElementContent(FLD); });
step("mth no paren", () -> { w2.visitMethod("m", "V"); w2.visitDstName(MTH, 0, "X"); return w2.visitElementContent(MTH); });
step("mth no close", () -> { w2.visitMethod("m", "(I"); w2.visitDstName(MTH, 0, "X"); return w2.visitElementContent(MTH); });
step("mth empty", () -> { w2.visitMethod("m", ""); w2.visitDstName(MTH, 0, "X"); return w2.visitElementContent(MTH); });
step("mth unterminated arg", () -> { w2.visitMethod("m", "(La/b)V"); w2.visitDstName(MTH, 0, "X"); return w2.visitElementContent(MTH); });
step("mth bad arg", () -> { w2.visitMethod("m", "(Q)V"); w2.visitDstName(MTH, 0, "X"); return w2.visitElementContent(MTH); });
step("mth bad ret", () -> { w2.visitMethod("m", "()Q"); w2.visitDstName(MTH, 0, "X"); return w2.visitElementContent(MTH); });
step("mth arr no elem", () -> { w2.visitMethod("m", "([)V"); w2.visitDstName(MTH, 0, "X"); return w2.visitElementContent(MTH); });
step("mth paren in ret", () -> { w2.visitMethod("m", "(I)(V"); w2.visitDstName(MTH, 0, "X"); return w2.visitElementContent(MTH); });
step("arg nodst", () -> w2.visitElementContent(MappedElementKind.METHOD_ARG));
step("arg dst", () -> { w2.visitDstName(MappedElementKind.METHOD_ARG, 0, "z"); return w2.visitElementContent(MappedElementKind.METHOD_ARG); });
step("var after arg", () -> w2.visitElementContent(MappedElementKind.METHOD_VAR));
step("cls after error", () -> w2.visitElementContent(CLS));
step("class n", () -> w2.visitClass("n"));
step("content n pending", () -> w2.visitElementContent(CLS));
step("arg dst pending", () -> { w2.visitDstName(MappedElementKind.METHOD_ARG, 0, "z"); return w2.visitElementContent(MappedElementKind.METHOD_ARG); });
step("end2", () -> w2.visitEnd());
log.append("OUTPUT:\n").append(sw2).append("END\n");
// --- scenario 4: null class name in pending replay
StringWriter sw5 = new StringWriter();
ProGuardFileWriter w5 = new ProGuardFileWriter(sw5);
step("cls nodst noclass", () -> w5.visitElementContent(CLS));
step("fld replay null cls", () -> { w5.visitField("f", "I"); w5.visitDstName(FLD, 0, "X"); return w5.visitElementContent(FLD); });
log.append("OUTPUT:\n").append(sw5).append("END\n");
System.out.print(log);
/exit
