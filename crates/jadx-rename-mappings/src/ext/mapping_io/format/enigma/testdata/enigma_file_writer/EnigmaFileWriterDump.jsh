// Fixture generator for format/enigma/enigma_file_writer.rs (mapping-io 0.8.0).
// Run (CWD = this dir): jshell --class-path mapping-io-0.8.0.jar EnigmaFileWriterDump.jsh
// Drives `new EnigmaFileWriter(new StringWriter())` with the same calls as the Rust test
// `visitor_sequence_matches_java` and writes the return values plus the text to expected.txt.
import net.fabricmc.mappingio.*;
import net.fabricmc.mappingio.format.enigma.*;
import java.io.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;

StringBuilder out = new StringBuilder();
StringWriter sw = new StringWriter();
boolean[] closed = {false};
Writer sink = new FilterWriter(sw) { public void close() throws IOException { closed[0] = true; super.close(); } };
EnigmaFileWriter w = new EnigmaFileWriter(sink);
MappedElementKind C = MappedElementKind.CLASS;

void cls(String src, String dst) throws IOException {
	out.append("class ").append(w.visitClass(src)).append('\n');
	if (dst != null) w.visitDstName(C, 0, dst);
	out.append("content ").append(w.visitElementContent(C)).append('\n');
}

out.append("flags ").append(w.getFlags()).append('\n');
out.append("header ").append(w.visitHeader()).append('\n');
w.visitNamespaces("a", List.of("b", "c"));
out.append("content ").append(w.visitContent()).append('\n');

out.append("class ").append(w.visitClass("a/B")).append('\n');
w.visitDstName(C, 0, "x/Foo");
w.visitDstName(C, 1, "ignored");
out.append("content ").append(w.visitElementContent(C)).append('\n');
w.visitComment(C, "line1\nli\\ne2\ttab\r\0end\n\nlast");

out.append("field ").append(w.visitField("f", "I")).append('\n');
w.visitDstName(MappedElementKind.FIELD, 0, "count");
out.append("content ").append(w.visitElementContent(MappedElementKind.FIELD)).append('\n');
w.visitComment(MappedElementKind.FIELD, "");
out.append("field ").append(w.visitField("g", null)).append('\n');
out.append("method ").append(w.visitMethod("m", null)).append('\n');

out.append("method ").append(w.visitMethod("m", "()V")).append('\n');
out.append("content ").append(w.visitElementContent(MappedElementKind.METHOD)).append('\n');
out.append("arg ").append(w.visitMethodArg(0, 1, null)).append('\n');
w.visitDstName(MappedElementKind.METHOD_ARG, 0, "p");
out.append("content ").append(w.visitElementContent(MappedElementKind.METHOD_ARG)).append('\n');
w.visitComment(MappedElementKind.METHOD_ARG, "arg c");
out.append("arg ").append(w.visitMethodArg(1, 2, "q")).append('\n');
out.append("content ").append(w.visitElementContent(MappedElementKind.METHOD_ARG)).append('\n');
out.append("var ").append(w.visitMethodVar(0, 3, 0, 5, "v")).append('\n');

cls("c/D$E$F", "y/Outer$Mid$Leaf");
cls("c/D$E$G", "zz/Other");
cls("c/D$H", "c/D$H");
cls("c/D$I", null);
cls("p/Q$R$S", "p/Q$T");
w.visitComment(C, "trailing\n");
cls("$Lead$", "A$B$");
cls("a/b$/c$d", "n/m$o");

out.append("closedBeforeEnd ").append(closed[0]).append('\n');
out.append("end ").append(w.visitEnd()).append('\n');
out.append("closedAfterEnd ").append(closed[0]).append('\n');
out.append("--- text\n").append(sw.toString()).append("<EOF>\n");

// close() without any visits
StringWriter sw2 = new StringWriter();
boolean[] closed2 = {false};
EnigmaFileWriter w2 = new EnigmaFileWriter(new FilterWriter(sw2) { public void close() throws IOException { closed2[0] = true; super.close(); } });
w2.close();
out.append("--- close\nclosed ").append(closed2[0]).append("\ntext [").append(sw2.toString()).append("]\n");

Files.write(Paths.get("expected.txt"), out.toString().getBytes(StandardCharsets.UTF_8));
/exit
