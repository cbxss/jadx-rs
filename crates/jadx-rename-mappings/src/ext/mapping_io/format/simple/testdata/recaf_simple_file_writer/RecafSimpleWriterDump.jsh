// Generates expected.txt (expected transcript of recaf_simple_file_writer.rs tests):
// jshell --class-path mapping-io-0.8.0.jar -q RecafSimpleWriterDump.jsh > expected.txt
import java.io.*;
import java.util.*;
import net.fabricmc.mappingio.*;
import net.fabricmc.mappingio.format.simple.*;
StringBuilder log = new StringBuilder();
interface Step { Object run() throws Exception; }
void step(String label, Step s) {
	try { Object r = s.run(); log.append(label).append(" -> ").append(r).append('\n'); }
	catch (Throwable t) { log.append(label).append(" !! ").append(t.getClass().getName()).append(": ").append(t.getMessage()).append('\n'); }
}
MappedElementKind CLS = MappedElementKind.CLASS, FLD = MappedElementKind.FIELD, MTH = MappedElementKind.METHOD;
MappedElementKind ARG = MappedElementKind.METHOD_ARG, VAR = MappedElementKind.METHOD_VAR;
log.append("=== main\n");
StringWriter sw = new StringWriter();
BufferedWriter bw = new BufferedWriter(sw);
RecafSimpleFileWriter w = new RecafSimpleFileWriter(bw);
step("flags", () -> w.getFlags());
step("header", () -> w.visitHeader());
step("namespaces", () -> { w.visitNamespaces("official", List.of("named", "extra")); return null; });
step("meta", () -> { w.visitMetadata("k", "v"); return null; });
step("content", () -> w.visitContent());
step("class a", () -> w.visitClass("a"));
step("dst cls 1", () -> { w.visitDstName(CLS, 1, "ignored/A"); return null; });
step("content cls nodst", () -> w.visitElementContent(CLS));
step("comment", () -> { w.visitComment(CLS, "doc"); return null; });
step("dst cls 0", () -> { w.visitDstName(CLS, 0, "com/example/A"); return null; });
step("dstdesc cls 0", () -> { w.visitDstDesc(CLS, 0, "x"); return null; });
step("content cls", () -> w.visitElementContent(CLS));
step("field b", () -> w.visitField("b", "I"));
step("content fld nodst", () -> w.visitElementContent(FLD));
step("dst fld 0", () -> { w.visitDstName(FLD, 0, "counter"); return null; });
step("content fld", () -> w.visitElementContent(FLD));
step("field c nodesc", () -> w.visitField("c", null));
step("dst fld c", () -> { w.visitDstName(FLD, 0, "cc"); return null; });
step("content fld c", () -> w.visitElementContent(FLD));
step("method d", () -> w.visitMethod("d", "(I)V"));
step("dst mth 0", () -> { w.visitDstName(MTH, 0, "run"); return null; });
step("content mth", () -> w.visitElementContent(MTH));
step("arg", () -> w.visitMethodArg(0, 1, "p"));
step("var", () -> w.visitMethodVar(0, 1, 2, 3, "v"));
step("dst arg 0", () -> { w.visitDstName(ARG, 0, "z"); return null; });
step("content arg", () -> w.visitElementContent(ARG));
step("dst var 0", () -> { w.visitDstName(VAR, 0, "y"); return null; });
step("content var", () -> w.visitElementContent(VAR));
step("method e nodesc", () -> w.visitMethod("e", null));
step("dst mth e", () -> { w.visitDstName(MTH, 0, "stale"); return null; });
step("content mth e", () -> w.visitElementContent(MTH));
step("dst fld as mth", () -> { w.visitDstName(FLD, 0, "fm"); return null; });
step("content fld stale desc", () -> w.visitElementContent(FLD));
step("class b", () -> w.visitClass("b"));
step("dst mth stale", () -> { w.visitDstName(MTH, 0, "m2"); return null; });
step("content mth stale", () -> w.visitElementContent(MTH));
step("class y", () -> w.visitClass("yé😀"));
step("dst cls y", () -> { w.visitDstName(CLS, 0, "中/Y"); return null; });
step("content cls y", () -> w.visitElementContent(CLS));
step("dst cls 2", () -> { w.visitDstName(CLS, 2, "x"); return null; });
step("end", () -> w.visitEnd());
log.append("OUTPUT:\n").append(sw).append("END\n");
log.append("=== errors\n");
StringWriter sw3 = new StringWriter();
BufferedWriter bw3 = new BufferedWriter(sw3);
RecafSimpleFileWriter w3 = new RecafSimpleFileWriter(bw3);
step("dst cls noclass", () -> { w3.visitDstName(CLS, 0, "X"); return null; });
step("content cls noclass", () -> w3.visitElementContent(CLS));
step("content cls after npe", () -> w3.visitElementContent(CLS));
step("class q", () -> w3.visitClass("q"));
step("content fld nofield", () -> w3.visitElementContent(FLD));
step("content mth nomember", () -> w3.visitElementContent(MTH));
step("dst arg nomember", () -> { w3.visitDstName(ARG, 0, "Q"); return null; });
step("content arg nomember", () -> w3.visitElementContent(ARG));
step("field r", () -> w3.visitField("r", null));
step("content fld r", () -> w3.visitElementContent(FLD));
step("close", () -> { w3.close(); return null; });
log.append("OUTPUT:\n").append(sw3).append("END\n");
System.out.print(log);
/exit
