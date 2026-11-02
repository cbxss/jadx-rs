// Generates tsrg_writer_dump.txt (expected transcript of tsrg_file_writer.rs tests):
// jshell --class-path mapping-io-0.8.0.jar -q TsrgWriterDump.jsh > tsrg_writer_dump.txt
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
void scenario(boolean tsrg2) {
	log.append("=== tsrg2=").append(tsrg2).append('\n');
	StringWriter sw = new StringWriter();
	TsrgFileWriter w = new TsrgFileWriter(sw, tsrg2);
	step("flags", () -> w.getFlags());
	step("header", () -> w.visitHeader());
	step("namespaces", () -> { w.visitNamespaces("obf", List.of("srg", "mcp")); return null; });
	step("meta", () -> { w.visitMetadata("k", "v"); return null; });
	step("content", () -> w.visitContent());
	// class with dst names in both namespaces
	step("class a", () -> w.visitClass("a"));
	step("dst cls 0", () -> { w.visitDstName(CLS, 0, "net/A"); return null; });
	step("dst cls 1", () -> { w.visitDstName(CLS, 1, "pkg/A"); return null; });
	step("content cls a", () -> w.visitElementContent(CLS));
	step("comment", () -> { w.visitComment(CLS, "doc"); return null; });
	step("field b", () -> w.visitField("b", "I"));
	step("content fld nodst", () -> w.visitElementContent(FLD));
	step("field b2", () -> w.visitField("b", "I"));
	step("dst fld 1", () -> { w.visitDstName(FLD, 1, "count"); return null; });
	step("dstdesc fld 0", () -> { w.visitDstDesc(FLD, 0, "J"); return null; });
	step("content fld b", () -> w.visitElementContent(FLD));
	step("field c nodesc", () -> w.visitField("c", null));
	step("dst fld c 0", () -> { w.visitDstName(FLD, 0, "field_c"); return null; });
	step("content fld c", () -> w.visitElementContent(FLD));
	step("method d nodesc", () -> w.visitMethod("d", null));
	step("method d", () -> w.visitMethod("d", "(I)V"));
	step("dst mth 0", () -> { w.visitDstName(MTH, 0, "func_d"); return null; });
	step("dst mth 1", () -> { w.visitDstName(MTH, 1, "run"); return null; });
	step("content mth d", () -> w.visitElementContent(MTH));
	if (tsrg2) {
		step("arg 0", () -> w.visitMethodArg(0, 1, "p"));
		step("dst arg 1", () -> { w.visitDstName(ARG, 1, "value"); return null; });
		step("content arg", () -> w.visitElementContent(ARG));
		step("arg nodst", () -> w.visitMethodArg(1, 2, "q"));
		step("content arg nodst", () -> w.visitElementContent(ARG));
	}
	step("var", () -> w.visitMethodVar(0, 1, 2, 3, "v"));
	// method without own dst names, args with dst names -> pending method
	step("method e", () -> w.visitMethod("e", "(JLa;)La;"));
	step("content mth e nodst", () -> w.visitElementContent(MTH));
	if (tsrg2) {
		step("arg e", () -> w.visitMethodArg(0, 1, "x"));
		step("dst arg e 0", () -> { w.visitDstName(ARG, 0, "p_1"); return null; });
		step("content arg e", () -> w.visitElementContent(ARG));
		step("arg e2", () -> w.visitMethodArg(1, 3, "y"));
		step("dst arg e2 1", () -> { w.visitDstName(ARG, 1, "other"); return null; });
		step("content arg e2", () -> w.visitElementContent(ARG));
	}
	// class without dst names -> pending class, emitted by a member
	step("class f", () -> w.visitClass("f"));
	step("content cls f nodst", () -> w.visitElementContent(CLS));
	step("method g", () -> w.visitMethod("g", "()V"));
	step("content mth g nodst", () -> w.visitElementContent(MTH));
	if (tsrg2) {
		step("arg g", () -> w.visitMethodArg(0, 0, "z"));
		step("dst arg g 1", () -> { w.visitDstName(ARG, 1, "self"); return null; });
		step("content arg g", () -> w.visitElementContent(ARG));
	}
	step("field h", () -> w.visitField("h", "Lf;"));
	step("dst fld h 1", () -> { w.visitDstName(FLD, 1, "inst"); return null; });
	step("content fld h", () -> w.visitElementContent(FLD));
	// pending class flushed by a field
	step("class i", () -> w.visitClass("i"));
	step("content cls i nodst", () -> w.visitElementContent(CLS));
	step("field j", () -> w.visitField("j", "Z"));
	step("dst fld j 0", () -> { w.visitDstName(FLD, 0, "flag"); return null; });
	step("content fld j", () -> w.visitElementContent(FLD));
	// pending class, member without names -> nothing written
	step("class k", () -> w.visitClass("k"));
	step("content cls k nodst", () -> w.visitElementContent(CLS));
	step("field l", () -> w.visitField("l", "I"));
	step("content fld l", () -> w.visitElementContent(FLD));
	step("class m", () -> w.visitClass("mé😀"));
	step("dst cls m 1", () -> { w.visitDstName(CLS, 1, "中/M"); return null; });
	step("content cls m", () -> w.visitElementContent(CLS));
	step("dst oob", () -> { w.visitDstName(CLS, 2, "x"); return null; });
	step("dst neg", () -> { w.visitDstName(CLS, -1, "x"); return null; });
	step("end", () -> w.visitEnd());
	log.append("OUTPUT:\n").append(sw).append("END\n");
}
scenario(false);
scenario(true);
// --- tsrg2 header with no dst namespaces
log.append("=== nodst\n");
StringWriter sw2 = new StringWriter();
TsrgFileWriter w2 = new TsrgFileWriter(sw2, true);
step("namespaces", () -> { w2.visitNamespaces("src", List.of()); return null; });
step("class a", () -> w2.visitClass("a"));
step("dst cls 0", () -> { w2.visitDstName(CLS, 0, "b"); return null; });
step("content cls", () -> w2.visitElementContent(CLS));
step("close", () -> { w2.close(); return null; });
log.append("OUTPUT:\n").append(sw2).append("END\n");
// --- null paths through a BufferedWriter (Files.newBufferedWriter)
log.append("=== npe\n");
StringWriter sw3 = new StringWriter();
BufferedWriter bw = new BufferedWriter(sw3);
TsrgFileWriter w3 = new TsrgFileWriter(bw, true);
step("dst nons", () -> { w3.visitDstName(CLS, 0, "X"); return null; });
step("namespaces", () -> { w3.visitNamespaces("src", List.of("dst")); return null; });
step("dst cls noclass", () -> { w3.visitDstName(CLS, 0, "X"); return null; });
step("content cls noclass", () -> w3.visitElementContent(CLS));
step("class a", () -> w3.visitClass("a"));
step("dst cls a", () -> { w3.visitDstName(CLS, 0, "A"); return null; });
step("content cls a", () -> w3.visitElementContent(CLS));
step("method b", () -> w3.visitMethod("b", "()V"));
step("dst mth b", () -> { w3.visitDstName(MTH, 0, "B"); return null; });
step("content mth b", () -> w3.visitElementContent(MTH));
step("arg nullname", () -> w3.visitMethodArg(0, 1, null));
step("dst arg", () -> { w3.visitDstName(ARG, 0, "p"); return null; });
step("content arg", () -> w3.visitElementContent(ARG));
step("content var", () -> w3.visitElementContent(VAR));
step("close", () -> { w3.close(); return null; });
log.append("OUTPUT:\n").append(sw3).append("END\n");
// --- tsrg1: METHOD_ARG content without tsrg2 (assertions disabled), null arg name
log.append("=== tsrg1 arg\n");
StringWriter sw4 = new StringWriter();
TsrgFileWriter w4 = new TsrgFileWriter(new BufferedWriter(sw4), false);
step("namespaces", () -> { w4.visitNamespaces("src", List.of("dst")); return null; });
step("class a", () -> w4.visitClass("a"));
step("content cls nodst", () -> w4.visitElementContent(CLS));
step("method b", () -> w4.visitMethod("b", "()V"));
step("content mth nodst", () -> w4.visitElementContent(MTH));
step("dst arg 0", () -> { w4.visitDstName(ARG, 0, "p"); return null; });
step("content arg", () -> w4.visitElementContent(ARG));
step("close", () -> { w4.close(); return null; });
log.append("OUTPUT:\n").append(sw4).append("END\n");
System.out.print(log);
/exit
