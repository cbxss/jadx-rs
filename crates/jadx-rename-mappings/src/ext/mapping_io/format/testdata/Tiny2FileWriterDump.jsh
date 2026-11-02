// Fixture generator for format/tiny/tiny2_file_writer.rs (mapping-io 0.8.0).
// Run: jshell --class-path mapping-io-0.8.0.jar Tiny2FileWriterDump.jsh
// Writes tiny2_file_writer_plain.tiny / tiny2_file_writer_escaped.tiny next to the CWD
// through MappingWriter.create(Path, TINY_2_FILE) (Files.newBufferedWriter, UTF-8).
import net.fabricmc.mappingio.*;
import net.fabricmc.mappingio.format.*;
import java.nio.file.*;
import java.util.*;

void drive(MappingWriter w, boolean escapedMeta) throws Exception {
	if (w.visitHeader()) {
		w.visitNamespaces("official", List.of("intermediary", "named"));
		w.visitMetadata("migrationmap:order", "5");
		if (escapedMeta) w.visitMetadata("escaped-names", null);
		w.visitMetadata("some-key", "some\tvalue");
		w.visitMetadata("flag", null);
	}
	if (w.visitContent()) {
		if (w.visitClass("a")) {
			w.visitDstName(MappedElementKind.CLASS, 0, "net/C_1");
			w.visitDstName(MappedElementKind.CLASS, 1, "pkg/Fooé😀");
			if (w.visitElementContent(MappedElementKind.CLASS)) {
				w.visitComment(MappedElementKind.CLASS, "line1\nline2\t\\x\r\0end");
				if (w.visitField("b", "I")) {
					w.visitDstName(MappedElementKind.FIELD, 1, "count\tx");
					if (w.visitElementContent(MappedElementKind.FIELD)) {
						w.visitComment(MappedElementKind.FIELD, "field comment");
					}
				}
				System.out.println("field no desc: " + w.visitField("nodesc", null));
				if (w.visitMethod("c", "(ILjava/lang/String;)V")) {
					w.visitDstName(MappedElementKind.METHOD, 0, "method_1");
					w.visitDstName(MappedElementKind.METHOD, 1, "run");
					if (w.visitElementContent(MappedElementKind.METHOD)) {
						w.visitComment(MappedElementKind.METHOD, "m");
						if (w.visitMethodArg(0, 1, "x")) {
							w.visitDstName(MappedElementKind.METHOD_ARG, 1, "first");
							if (w.visitElementContent(MappedElementKind.METHOD_ARG)) {
								w.visitComment(MappedElementKind.METHOD_ARG, "arg\\c");
							}
						}
						if (w.visitMethodArg(1, 2, null)) {
							if (w.visitElementContent(MappedElementKind.METHOD_ARG)) {}
						}
						if (w.visitMethodVar(-5, 3, 4, 10, null)) {
							w.visitDstName(MappedElementKind.METHOD_VAR, 0, "v\n");
							if (w.visitElementContent(MappedElementKind.METHOD_VAR)) {
								w.visitComment(MappedElementKind.METHOD_VAR, "var");
							}
						}
						if (w.visitMethodVar(7, 4, 0, -1, "local")) {
							if (w.visitElementContent(MappedElementKind.METHOD_VAR)) {}
						}
					}
				}
				System.out.println("method no desc: " + w.visitMethod("nodesc", null));
			}
		}
		if (w.visitClass("b\\c")) {
			if (w.visitElementContent(MappedElementKind.CLASS)) {}
		}
	}
	System.out.println("end: " + w.visitEnd());
}

drive(MappingWriter.create(Paths.get("tiny2_file_writer_plain.tiny"), MappingFormat.TINY_2_FILE), false);
drive(MappingWriter.create(Paths.get("tiny2_file_writer_escaped.tiny"), MappingFormat.TINY_2_FILE), true);

// lone surrogate through Files.newBufferedWriter (reported when the buffer is encoded)
MappingWriter lw = MappingWriter.create(Paths.get("lone.tiny"), MappingFormat.TINY_2_FILE);
lw.visitNamespaces("a\uD800", List.of("b"));
try { lw.visitEnd(); } catch (Exception e) { System.out.println(e); }
/exit
