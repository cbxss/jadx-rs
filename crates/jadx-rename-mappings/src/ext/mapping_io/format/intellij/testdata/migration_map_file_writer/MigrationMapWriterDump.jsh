// Generates expected.txt (expected transcript of migration_map_file_writer.rs tests):
// jshell --class-path mapping-io-0.8.0.jar -q MigrationMapWriterDump.jsh > expected.txt
import java.io.*;
import java.util.*;
import net.fabricmc.mappingio.*;
import net.fabricmc.mappingio.format.intellij.*;
StringBuilder log = new StringBuilder();
interface Step { Object run() throws Exception; }
void step(String label, Step s) {
	try { Object r = s.run(); log.append(label).append(" -> ").append(r).append('\n'); }
	catch (Throwable t) { log.append(label).append(" !! ").append(t.getClass().getName()).append(": ").append(t.getMessage()).append('\n'); }
}
// Writer that records how many chars reach it before each step (XMLWriter buffering)
class LogWriter extends Writer {
	StringBuilder sb = new StringBuilder(); boolean closed; int failAfter = -1;
	public void write(char[] c, int off, int len) throws IOException {
		if (failAfter >= 0 && sb.length() + len > failAfter) throw new IOException("disk full");
		sb.append(c, off, len);
	}
	public void flush() {}
	public void close() { closed = true; }
}
MappedElementKind CLS = MappedElementKind.CLASS, FLD = MappedElementKind.FIELD, MTH = MappedElementKind.METHOD;
MappedElementKind ARG = MappedElementKind.METHOD_ARG, VAR = MappedElementKind.METHOD_VAR;
log.append("=== main\n");
LogWriter lw = new LogWriter();
MigrationMapFileWriter w = new MigrationMapFileWriter(lw);
step("flags", () -> w.getFlags());
step("header", () -> w.visitHeader());
step("reached", () -> lw.sb.length());
step("namespaces", () -> { w.visitNamespaces("official", List.of("named", "extra")); return null; });
step("meta k", () -> { w.visitMetadata("k", "v&<>\"'\t\n\r" + (char) 1 + (char) 0x2028 + (char) 0xe9 + new String(Character.toChars(0x1F600)) + "]]>x"); return null; });
step("meta nullval", () -> { w.visitMetadata("other", null); return null; });
step("meta name null", () -> { w.visitMetadata("name", null); return null; });
step("meta order null", () -> { w.visitMetadata("migrationmap:order", null); return null; });
step("meta order", () -> { w.visitMetadata("migrationmap:order", "5"); return null; });
step("meta weird key", () -> { w.visitMetadata("a b<&", "x"); return null; });
step("content", () -> w.visitContent());
step("class a", () -> w.visitClass("a/b$C"));
step("dst cls 1", () -> { w.visitDstName(CLS, 1, "ignored/A"); return null; });
step("content cls nodst", () -> w.visitElementContent(CLS));
step("dst cls 0", () -> { w.visitDstName(CLS, 0, "com/example/A&\"<>"); return null; });
step("dstdesc cls 0", () -> { w.visitDstDesc(CLS, 0, "x"); return null; });
step("comment", () -> { w.visitComment(CLS, "doc"); return null; });
step("content cls", () -> w.visitElementContent(CLS));
step("field", () -> w.visitField("b", "I"));
step("method", () -> w.visitMethod("b", "()V"));
step("arg", () -> w.visitMethodArg(0, 1, "p"));
step("var", () -> w.visitMethodVar(0, 1, 2, 3, "v"));
step("dst fld 0", () -> { w.visitDstName(FLD, 0, "counter"); return null; });
step("content fld", () -> w.visitElementContent(FLD));
step("content cls again", () -> w.visitElementContent(CLS));
step("class y", () -> w.visitClass("yé😀"));
step("content cls stale", () -> w.visitElementContent(CLS));
step("class z", () -> w.visitClass("z"));
step("dst cls z", () -> { w.visitDstName(CLS, 0, "中/Y"); return null; });
step("content cls z", () -> w.visitElementContent(CLS));
step("meta name late", () -> { w.visitMetadata("name", "My map"); return null; });
step("reached", () -> lw.sb.length());
step("closed before end", () -> lw.closed);
step("end", () -> w.visitEnd());
step("closed", () -> lw.closed);
log.append("OUTPUT:\n").append(lw.sb).append("END\n");

log.append("=== empty\n");
LogWriter lw2 = new LogWriter();
MigrationMapFileWriter w2 = new MigrationMapFileWriter(lw2);
step("header", () -> w2.visitHeader());
step("end", () -> w2.visitEnd());
step("meta after close", () -> { w2.visitMetadata("k", "v"); return null; });
step("class after close", () -> w2.visitClass("a"));
step("dst after close", () -> { w2.visitDstName(CLS, 0, "b"); return null; });
step("content after close", () -> w2.visitElementContent(CLS));
step("end again", () -> w2.visitEnd());
log.append("OUTPUT:\n").append(lw2.sb).append("END\n");

log.append("=== close without header\n");
LogWriter lw3 = new LogWriter();
MigrationMapFileWriter w3 = new MigrationMapFileWriter(lw3);
step("class", () -> w3.visitClass("a"));
step("dst", () -> { w3.visitDstName(CLS, 0, "b"); return null; });
step("content cls noheader", () -> w3.visitElementContent(CLS));
step("meta noheader", () -> { w3.visitMetadata("k", "v"); return null; });
step("meta name null noheader", () -> { w3.visitMetadata("name", null); return null; });
step("close", () -> { w3.close(); return null; });
step("closed", () -> lw3.closed);
log.append("OUTPUT:\n").append(lw3.sb).append("END\n");

log.append("=== header twice\n");
LogWriter lw4 = new LogWriter();
MigrationMapFileWriter w4 = new MigrationMapFileWriter(lw4);
step("header", () -> w4.visitHeader());
step("meta name", () -> { w4.visitMetadata("name", "N"); return null; });
step("header2", () -> w4.visitHeader());
step("end", () -> w4.visitEnd());
log.append("OUTPUT:\n").append(lw4.sb).append("END\n");

log.append("=== io error\n");
LogWriter lw5 = new LogWriter();
lw5.failAfter = 10;
MigrationMapFileWriter w5 = new MigrationMapFileWriter(lw5);
step("header", () -> w5.visitHeader());
step("class", () -> w5.visitClass("a"));
step("dst", () -> { w5.visitDstName(CLS, 0, "b"); return null; });
step("content", () -> w5.visitElementContent(CLS));
step("end", () -> w5.visitEnd());
step("closed", () -> lw5.closed);
log.append("OUTPUT:\n").append(lw5.sb).append("END\n");

log.append("=== pieces\n");
LogWriter lw7 = new LogWriter() {
	public void write(char[] c, int off, int len) throws IOException { if (sb.length() > 0) sb.append('|'); sb.append(c, off, len); }
};
MigrationMapFileWriter w7 = new MigrationMapFileWriter(lw7);
step("header", () -> w7.visitHeader());
step("meta", () -> { w7.visitMetadata("k", "a&b<c>d\"e"); return null; });
step("meta nullval", () -> { w7.visitMetadata("n", null); return null; });
step("class", () -> w7.visitClass("p/A"));
step("dst", () -> { w7.visitDstName(CLS, 0, "q/&B"); return null; });
step("content", () -> w7.visitElementContent(CLS));
step("end", () -> w7.visitEnd());
log.append("OUTPUT:\n").append(lw7.sb).append("\nEND\n");

log.append("=== big\n");
LogWriter lw6 = new LogWriter();
MigrationMapFileWriter w6 = new MigrationMapFileWriter(lw6);
step("header", () -> w6.visitHeader());
for (int i = 0; i < 200; i++) {
	int j = i;
	w6.visitClass("pkg/Cls" + j); w6.visitDstName(CLS, 0, "named/Cls" + j);
	step("content " + j + " reached", () -> { w6.visitElementContent(CLS); return lw6.sb.length(); });
}
step("end", () -> w6.visitEnd());
step("len", () -> lw6.sb.length());
System.out.print(log);
/exit
