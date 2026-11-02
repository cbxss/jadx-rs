// Generates tiny1_writer_dump.txt (expected transcript of tiny1_file_writer.rs tests):
// jshell --class-path mapping-io-0.8.0.jar:annotations.jar -q Tiny1WriterDump.jsh > tiny1_writer_dump.txt
import java.io.*;
import java.util.*;
import net.fabricmc.mappingio.*;
import net.fabricmc.mappingio.format.tiny.*;
StringBuilder log = new StringBuilder();
interface Step { Object run() throws Exception; }
void step(String label, Step s) {
	try { Object r = s.run(); log.append(label).append(" -> ").append(r).append('\n'); }
	catch (Throwable t) { log.append(label).append(" !! ").append(t.getClass().getName()).append(": ").append(t.getMessage()).append('\n'); }
}
MappedElementKind CLS = MappedElementKind.CLASS, FLD = MappedElementKind.FIELD, MTH = MappedElementKind.METHOD;
// --- scenario 1: full visit pass
StringWriter sw = new StringWriter();
Tiny1FileWriter w = new Tiny1FileWriter(sw);
step("flags", () -> w.getFlags());
step("header", () -> w.visitHeader());
step("namespaces", () -> { w.visitNamespaces("official", List.of("intermediary", "named")); return null; });
step("meta class", () -> { w.visitMetadata("next-intermediary-class", "123"); return null; });
step("meta foo", () -> { w.visitMetadata("foo", "bar"); return null; });
step("meta field", () -> { w.visitMetadata("next-intermediary-field", "45"); return null; });
step("meta method", () -> { w.visitMetadata("next-intermediary-method", "6"); return null; });
step("content", () -> w.visitContent());
step("class a", () -> w.visitClass("a"));
step("dst cls 0", () -> { w.visitDstName(CLS, 0, "net/Foo"); return null; });
step("dst cls 1", () -> { w.visitDstName(CLS, 1, "pkg/Foo"); return null; });
step("dstdesc", () -> { w.visitDstDesc(CLS, 0, "Lx;"); return null; });
step("content cls", () -> w.visitElementContent(CLS));
step("comment", () -> { w.visitComment(CLS, "doc"); return null; });
step("field b", () -> w.visitField("b", "I"));
step("dst fld 1", () -> { w.visitDstName(FLD, 1, "named"); return null; });
step("content fld", () -> w.visitElementContent(FLD));
step("field c nodesc", () -> w.visitField("c", null));
step("method d", () -> w.visitMethod("d", "()V"));
step("dst mth 0", () -> { w.visitDstName(MTH, 0, "m0"); return null; });
step("content mth", () -> w.visitElementContent(MTH));
step("arg", () -> w.visitMethodArg(0, 1, "p"));
step("var", () -> w.visitMethodVar(0, 1, 2, 3, "v"));
step("method e nodst", () -> w.visitMethod("e", "(I)V"));
step("content mth nodst", () -> w.visitElementContent(MTH));
step("method f nodesc", () -> w.visitMethod("f", null));
step("class x", () -> w.visitClass("x"));
step("content cls nodst", () -> w.visitElementContent(CLS));
step("class y", () -> w.visitClass("yé😀"));
step("dst cls 1 y", () -> { w.visitDstName(CLS, 1, "中/Y"); return null; });
step("content cls y", () -> w.visitElementContent(CLS));
step("end", () -> w.visitEnd());
log.append("OUTPUT:\n").append(sw).append("END\n");
// --- scenario 2: error paths
StringWriter sw2 = new StringWriter();
Tiny1FileWriter w2 = new Tiny1FileWriter(sw2);
step("dst before namespaces", () -> { w2.visitDstName(CLS, 0, "x"); return null; });
step("namespaces 2", () -> { w2.visitNamespaces("src", List.of("dst")); return null; });
step("dst oob", () -> { w2.visitDstName(CLS, 1, "x"); return null; });
step("dst neg", () -> { w2.visitDstName(CLS, -1, "x"); return null; });
step("meta empty value", () -> { w2.visitMetadata("next-intermediary-class", ""); return null; });
step("class q", () -> w2.visitClass("q"));
step("dst arg", () -> { w2.visitDstName(MappedElementKind.METHOD_ARG, 0, "z"); return null; });
step("content arg", () -> w2.visitElementContent(MappedElementKind.METHOD_ARG));
step("content arg again", () -> w2.visitElementContent(MappedElementKind.METHOD_ARG));
step("dst var", () -> { w2.visitDstName(MappedElementKind.METHOD_VAR, 0, "z"); return null; });
step("content var", () -> w2.visitElementContent(MappedElementKind.METHOD_VAR));
step("dst cls after error", () -> { w2.visitDstName(CLS, 0, "Q"); return null; });
step("content cls after error", () -> w2.visitElementContent(CLS));
step("namespaces empty", () -> { w2.visitNamespaces("only", List.of()); return null; });
step("content cls empty ns", () -> w2.visitElementContent(CLS));
step("close", () -> { w2.close(); return null; });
log.append("OUTPUT:\n").append(sw2).append("END\n");
System.out.print(log);
/exit
