// Generates migration_map_writer_dump.txt (expected transcript of migration_map_file_writer.rs tests):
// jshell --class-path mapping-io-0.8.0.jar -q MigrationMapWriterDump.jsh > migration_map_writer_dump.txt
// The sink is a BufferedWriter over a UTF-8 OutputStreamWriter (what Files.newBufferedWriter gives).
import java.io.*;
import java.nio.charset.StandardCharsets;
import java.util.*;
import net.fabricmc.mappingio.*;
import net.fabricmc.mappingio.format.intellij.*;
StringBuilder log = new StringBuilder();
interface Step { Object run() throws Exception; }
void step(String label, Step s) {
	try { Object r = s.run(); log.append(label).append(" -> ").append(r).append('\n'); }
	catch (Throwable t) {
		log.append(label).append(" !! ").append(t.getClass().getName()).append(": ").append(t.getMessage()).append('\n');
		for (Throwable c = t.getCause(); c != null; c = c.getCause())
			log.append("  caused by ").append(c.getClass().getName()).append(": ").append(c.getMessage()).append('\n');
	}
}
class Sink extends Writer {
	ByteArrayOutputStream bytes = new ByteArrayOutputStream();
	Writer w = new BufferedWriter(new OutputStreamWriter(bytes, StandardCharsets.UTF_8));
	boolean fail; int closes;
	public void write(char[] c, int off, int len) throws IOException { if (fail) throw new IOException("boom"); w.write(c, off, len); }
	public void flush() throws IOException { if (fail) throw new IOException("flush boom"); w.flush(); }
	public void close() throws IOException { closes++; w.flush(); }
	String text() throws IOException { w.flush(); return bytes.toString(StandardCharsets.UTF_8); }
}
void out(String label, Sink s) throws IOException { log.append(label).append(" closes=").append(s.closes).append(" OUTPUT:\n").append(s.text()).append("END\n"); }
MappedElementKind CLS = MappedElementKind.CLASS, FLD = MappedElementKind.FIELD, MTH = MappedElementKind.METHOD;
// --- scenario 1: full pass
Sink s1 = new Sink();
MigrationMapFileWriter w = new MigrationMapFileWriter(s1);
step("flags", () -> w.getFlags());
step("header", () -> w.visitHeader());
step("namespaces", () -> { w.visitNamespaces("source", List.of("target", "other")); return null; });
step("meta name", () -> { w.visitMetadata("name", "My <map> & \"co\" 'q'"); return null; });
step("meta foo", () -> { w.visitMetadata("foo", "bar\n\t\r\u0001x"); return null; });
step("meta nullval", () -> { w.visitMetadata("weird key&", null); return null; });
step("meta order", () -> { w.visitMetadata("migrationmap:order", "7"); return null; });
step("content", () -> w.visitContent());
step("class a", () -> w.visitClass("a/b/C"));
step("dst 1", () -> { w.visitDstName(CLS, 1, "ignored/X"); return null; });
step("dst 0", () -> { w.visitDstName(CLS, 0, "net/foo/Bar&<>\"$Inner"); return null; });
step("dstdesc", () -> { w.visitDstDesc(CLS, 0, "Lx;"); return null; });
step("content cls", () -> w.visitElementContent(CLS));
step("comment", () -> { w.visitComment(CLS, "doc"); return null; });
step("field", () -> w.visitField("f", "I"));
step("method", () -> w.visitMethod("m", "()V"));
step("arg", () -> w.visitMethodArg(0, 1, "p"));
step("var", () -> w.visitMethodVar(0, 1, 2, 3, "v"));
step("class nodst", () -> w.visitClass("x/Y"));
step("content cls nodst", () -> w.visitElementContent(CLS));
step("class uni", () -> w.visitClass("p/yé😀"));
step("dst uni", () -> { w.visitDstName(CLS, 0, "中/Z\uD800q"); return null; });
step("content cls uni", () -> w.visitElementContent(CLS));
step("class dst stale", () -> w.visitClass("s/T"));
step("content fld nodst", () -> w.visitElementContent(FLD));
step("dst fld", () -> { w.visitDstName(FLD, 0, "u/V"); return null; });
step("content fld", () -> w.visitElementContent(FLD));
step("meta late", () -> { w.visitMetadata("late", "1"); return null; });
log.append("before end closes=").append(s1.closes).append('\n');
step("end", () -> w.visitEnd());
out("s1", s1);
// --- scenario 2: defaults written at close, empty map
Sink s2 = new Sink();
MigrationMapFileWriter w2 = new MigrationMapFileWriter(s2);
step("2 header", () -> w2.visitHeader());
step("2 meta name null", () -> { w2.visitMetadata("name", null); return null; });
step("2 meta order null", () -> { w2.visitMetadata("migrationmap:order", null); return null; });
step("2 close", () -> { w2.close(); return null; });
out("s2", s2);
// --- scenario 3: only name given; then close twice, visitEnd after close, metadata after close
Sink s3 = new Sink();
MigrationMapFileWriter w3 = new MigrationMapFileWriter(s3);
step("3 header", () -> w3.visitHeader());
step("3 meta name", () -> { w3.visitMetadata("name", ""); return null; });
step("3 meta empty key", () -> { w3.visitMetadata("", "v"); return null; });
step("3 close", () -> { w3.close(); return null; });
step("3 close again", () -> { w3.close(); return null; });
step("3 end", () -> w3.visitEnd());
step("3 meta after close", () -> { w3.visitMetadata("k", "v"); return null; });
step("3 class after close", () -> w3.visitClass("a"));
step("3 dst after close", () -> { w3.visitDstName(CLS, 0, "b"); return null; });
step("3 content after close", () -> w3.visitElementContent(CLS));
out("s3", s3);
// --- scenario 4: only order given
Sink s4 = new Sink();
MigrationMapFileWriter w4 = new MigrationMapFileWriter(s4);
step("4 header", () -> w4.visitHeader());
step("4 meta order", () -> { w4.visitMetadata("migrationmap:order", "x&y"); return null; });
step("4 end", () -> w4.visitEnd());
out("s4", s4);
// --- scenario 5: no header
Sink s5 = new Sink();
MigrationMapFileWriter w5 = new MigrationMapFileWriter(s5);
step("5 meta name null", () -> { w5.visitMetadata("name", null); return null; });
step("5 meta", () -> { w5.visitMetadata("name", "n"); return null; });
step("5 meta foo null", () -> { w5.visitMetadata("foo", null); return null; });
step("5 content nodst", () -> w5.visitElementContent(CLS));
step("5 dst", () -> { w5.visitDstName(CLS, 0, "b"); return null; });
step("5 content", () -> w5.visitElementContent(CLS));
step("5 end", () -> w5.visitEnd());
step("5 close again", () -> { w5.close(); return null; });
out("s5", s5);
// --- scenario 6: dst before any class, double header
Sink s6 = new Sink();
MigrationMapFileWriter w6 = new MigrationMapFileWriter(s6);
step("6 header", () -> w6.visitHeader());
step("6 dst", () -> { w6.visitDstName(CLS, 0, "b"); return null; });
step("6 content nosrc", () -> w6.visitElementContent(CLS));
step("6 meta", () -> { w6.visitMetadata("k", "v"); return null; });
step("6 header again", () -> w6.visitHeader());
step("6 class", () -> w6.visitClass("a"));
step("6 dst2", () -> { w6.visitDstName(CLS, 0, "b"); return null; });
step("6 content", () -> w6.visitElementContent(CLS));
step("6 end", () -> w6.visitEnd());
out("s6", s6);
// --- scenario 7: failing writer
Sink s7 = new Sink();
MigrationMapFileWriter w7 = new MigrationMapFileWriter(s7);
s7.fail = true;
step("7 header fail", () -> w7.visitHeader());
s7.fail = false;
step("7 meta", () -> { w7.visitMetadata("k", "v"); return null; });
s7.fail = true;
step("7 meta fail", () -> { w7.visitMetadata("k2", "v2"); return null; });
step("7 class", () -> w7.visitClass("a"));
step("7 dst", () -> { w7.visitDstName(CLS, 0, "b"); return null; });
step("7 content fail", () -> w7.visitElementContent(CLS));
step("7 close fail", () -> { w7.close(); return null; });
s7.fail = false;
out("s7", s7);
// --- scenario 8: flush failure at close
Sink s8 = new Sink();
MigrationMapFileWriter w8 = new MigrationMapFileWriter(s8);
step("8 header", () -> w8.visitHeader());
step("8 meta name", () -> { w8.visitMetadata("name", "n"); return null; });
step("8 meta order", () -> { w8.visitMetadata("migrationmap:order", "1"); return null; });
s8.fail = true;
step("8 end fail", () -> w8.visitEnd());
s8.fail = false;
out("s8", s8);
System.out.print(log);
/exit
