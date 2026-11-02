// Generates expected.txt (expected transcript of jam_file_writer.rs tests):
// jshell --class-path mapping-io-0.8.0.jar -q JamWriterDump.jsh > expected.txt
import java.io.*;
import java.util.*;
import net.fabricmc.mappingio.*;
import net.fabricmc.mappingio.format.srg.*;
StringBuilder log = new StringBuilder();
interface Step { Object run() throws Exception; }
void step(String label, Step s) {
	try { Object r = s.run(); log.append(label).append(" -> ").append(r).append('\n'); }
	catch (Throwable t) { log.append(label).append(" !! ").append(t.getClass().getName()).append(": ").append(t.getMessage()).append('\n'); }
}
MappedElementKind CLS = MappedElementKind.CLASS, FLD = MappedElementKind.FIELD, MTH = MappedElementKind.METHOD;
MappedElementKind ARG = MappedElementKind.METHOD_ARG, VAR = MappedElementKind.METHOD_VAR;
void pass(JamFileWriter w, int n) {
	log.append("--- pass ").append(n).append('\n');
	step("header", () -> w.visitHeader());
	step("namespaces", () -> { w.visitNamespaces("official", List.of("named", "extra")); return null; });
	step("meta", () -> { w.visitMetadata("k", "v"); return null; });
	step("content", () -> w.visitContent());
	step("class a", () -> w.visitClass("a"));
	step("dst cls 1", () -> { w.visitDstName(CLS, 1, "ignored/A"); return null; });
	step("content cls nodst", () -> w.visitElementContent(CLS));
	step("comment", () -> { w.visitComment(CLS, "doc"); return null; });
	step("field b", () -> w.visitField("b", "I"));
	step("content fld nodst", () -> w.visitElementContent(FLD));
	step("dst fld 0", () -> { w.visitDstName(FLD, 0, "counter"); return null; });
	step("dstdesc fld 0", () -> { w.visitDstDesc(FLD, 0, "J"); return null; });
	step("content fld", () -> w.visitElementContent(FLD));
	step("field c nodesc", () -> w.visitField("c", null));
	step("method d", () -> w.visitMethod("d", "(I)V"));
	step("content mth nodst", () -> w.visitElementContent(MTH));
	step("arg nodst", () -> w.visitMethodArg(0, 1, "p"));
	step("content arg nodst", () -> w.visitElementContent(ARG));
	step("dst arg 1", () -> { w.visitDstName(ARG, 1, "q"); return null; });
	step("dst arg 0", () -> { w.visitDstName(ARG, 0, "q"); return null; });
	step("content arg", () -> w.visitElementContent(ARG));
	step("arg -1", () -> w.visitMethodArg(-1, 1, "p"));
	step("dst arg -1", () -> { w.visitDstName(ARG, 0, "r"); return null; });
	step("content arg -1", () -> w.visitElementContent(ARG));
	step("dst mth 0", () -> { w.visitDstName(MTH, 0, "run"); return null; });
	step("content mth", () -> w.visitElementContent(MTH));
	step("arg 3", () -> w.visitMethodArg(3, 4, null));
	step("dst arg 3", () -> { w.visitDstName(ARG, 0, "x"); return null; });
	step("content arg 3", () -> w.visitElementContent(ARG));
	step("var", () -> w.visitMethodVar(0, 1, 2, 3, "v"));
	step("dst var 0", () -> { w.visitDstName(VAR, 0, "z"); return null; });
	step("dst var 1", () -> { w.visitDstName(VAR, 1, "z"); return null; });
	step("content var", () -> w.visitElementContent(VAR));
	step("method e nodesc", () -> w.visitMethod("e", null));
	step("dst mth e", () -> { w.visitDstName(MTH, 0, "ee"); return null; });
	step("content mth e", () -> w.visitElementContent(MTH));
	step("arg e", () -> w.visitMethodArg(0, 0, "p"));
	step("dst arg e", () -> { w.visitDstName(ARG, 0, "pp"); return null; });
	step("content arg e", () -> w.visitElementContent(ARG));
	step("class b", () -> w.visitClass("b"));
	step("dst cls 0", () -> { w.visitDstName(CLS, 0, "pkg/B"); return null; });
	step("content cls", () -> w.visitElementContent(CLS));
	step("method f", () -> w.visitMethod("f", "()Lb;"));
	step("dst mth f", () -> { w.visitDstName(MTH, 0, "get"); return null; });
	step("content mth f", () -> w.visitElementContent(MTH));
	step("arg f stale", () -> w.visitElementContent(ARG));
	step("class y", () -> w.visitClass("yé😀"));
	step("dst cls y", () -> { w.visitDstName(CLS, 0, "中/Y"); return null; });
	step("content cls y", () -> w.visitElementContent(CLS));
	step("field y", () -> w.visitField("ü", "Lyé😀;"));
	step("dst fld y", () -> { w.visitDstName(FLD, 0, "ö"); return null; });
	step("content fld y", () -> w.visitElementContent(FLD));
	step("end", () -> w.visitEnd());
}
log.append("=== passes\n");
StringWriter sw = new StringWriter();
JamFileWriter w = new JamFileWriter(sw);
step("flags", () -> w.getFlags());
pass(w, 1);
pass(w, 2);
pass(w, 3);
log.append("OUTPUT:\n").append(sw).append("END\n");
// --- null paths through a BufferedWriter (Files.newBufferedWriter)
log.append("=== npe\n");
StringWriter sw3 = new StringWriter();
BufferedWriter bw = new BufferedWriter(sw3);
JamFileWriter w3 = new JamFileWriter(bw);
step("dst cls noclass", () -> { w3.visitDstName(CLS, 0, "X"); return null; });
step("content cls noclass", () -> w3.visitElementContent(CLS));
step("end 1", () -> w3.visitEnd());
step("content cls pass2", () -> w3.visitElementContent(CLS));
step("method nocls", () -> w3.visitMethod("m", "()V"));
step("dst mth", () -> { w3.visitDstName(MTH, 0, "n"); return null; });
step("content mth nocls", () -> w3.visitElementContent(MTH));
step("class k", () -> w3.visitClass("k"));
step("close", () -> { w3.close(); return null; });
log.append("OUTPUT:\n").append(sw3).append("END\n");
System.out.print(log);
/exit
