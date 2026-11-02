// Generates srg_writer_dump.txt (expected transcript of srg_file_writer.rs tests):
// jshell --class-path mapping-io-0.8.0.jar -q SrgWriterDump.jsh > srg_writer_dump.txt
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
void scenario(boolean xsrg) {
	log.append("=== xsrg=").append(xsrg).append('\n');
	StringWriter sw = new StringWriter();
	SrgFileWriter w = new SrgFileWriter(sw, xsrg);
	step("flags", () -> w.getFlags());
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
	step("content fld nodesc", () -> w.visitElementContent(FLD));
	step("dstdesc fld 1", () -> { w.visitDstDesc(FLD, 1, "Z"); return null; });
	step("dstdesc fld 0", () -> { w.visitDstDesc(FLD, 0, "J"); return null; });
	step("content fld", () -> w.visitElementContent(FLD));
	step("field c nodesc", () -> w.visitField("c", null));
	step("dst fld c", () -> { w.visitDstName(FLD, 0, "cc"); return null; });
	step("dstdesc fld c", () -> { w.visitDstDesc(FLD, 0, "Ljava/lang/String;"); return null; });
	step("content fld c", () -> w.visitElementContent(FLD));
	step("method d", () -> w.visitMethod("d", "(I)V"));
	step("dst mth 0", () -> { w.visitDstName(MTH, 0, "run"); return null; });
	step("content mth nodesc", () -> w.visitElementContent(MTH));
	step("dstdesc mth 0", () -> { w.visitDstDesc(MTH, 0, "(I)V"); return null; });
	step("content mth", () -> w.visitElementContent(MTH));
	step("arg", () -> w.visitMethodArg(0, 1, "p"));
	step("var", () -> w.visitMethodVar(0, 1, 2, 3, "v"));
	step("method e nodesc", () -> w.visitMethod("e", null));
	step("dst arg 1", () -> { w.visitDstName(ARG, 1, "z"); return null; });
	step("dst arg 0", () -> { w.visitDstName(ARG, 0, "z"); return null; });
	step("dst var 0", () -> { w.visitDstName(VAR, 0, "z"); return null; });
	step("dstdesc cls 0", () -> { w.visitDstDesc(CLS, 0, "LQ;"); return null; });
	step("content arg", () -> w.visitElementContent(ARG));
	step("content var", () -> w.visitElementContent(VAR));
	step("class b", () -> w.visitClass("b"));
	step("dst cls 0", () -> { w.visitDstName(CLS, 0, "pkg/B"); return null; });
	step("content cls", () -> w.visitElementContent(CLS));
	step("method f", () -> w.visitMethod("f", "()Lb;"));
	step("dst mth f", () -> { w.visitDstName(MTH, 0, "get"); return null; });
	step("dstdesc mth f", () -> { w.visitDstDesc(MTH, 0, "()Lpkg/B;"); return null; });
	step("content mth f", () -> w.visitElementContent(MTH));
	step("field g", () -> w.visitField("g", "Lb;"));
	step("dst fld g", () -> { w.visitDstName(FLD, 0, "self"); return null; });
	step("dstdesc fld g", () -> { w.visitDstDesc(FLD, 0, "Lpkg/B;"); return null; });
	step("content fld g", () -> w.visitElementContent(FLD));
	step("class y", () -> w.visitClass("yé😀"));
	step("dst cls y", () -> { w.visitDstName(CLS, 0, "中/Y"); return null; });
	step("content cls y", () -> w.visitElementContent(CLS));
	step("end", () -> w.visitEnd());
	log.append("OUTPUT:\n").append(sw).append("END\n");
}
scenario(false);
scenario(true);
// --- null paths through a BufferedWriter (Files.newBufferedWriter)
log.append("=== npe\n");
StringWriter sw3 = new StringWriter();
BufferedWriter bw = new BufferedWriter(sw3);
SrgFileWriter w3 = new SrgFileWriter(bw, false);
step("dst cls noclass", () -> { w3.visitDstName(CLS, 0, "X"); return null; });
step("content cls noclass", () -> w3.visitElementContent(CLS));
step("method nocls", () -> w3.visitMethod("m", "()V"));
step("content mth nodst", () -> w3.visitElementContent(MTH));
step("close", () -> { w3.close(); return null; });
log.append("OUTPUT:\n").append(sw3).append("END\n");
System.out.print(log);
/exit
