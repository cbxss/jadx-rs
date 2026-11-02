// Fixture generator for format/enigma/enigma_writer_base.rs (mapping-io 0.8.0).
// Run (CWD = this dir): jshell --class-path mapping-io-0.8.0.jar EnigmaWriterBaseDump.jsh
// Replays ops.txt against `new EnigmaFileWriter(new StringWriter())` and writes expected.txt
// (UTF-8 via String.getBytes, as Files.newBufferedWriter would encode it).
import net.fabricmc.mappingio.*;
import net.fabricmc.mappingio.format.enigma.*;
import java.io.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;

String unesc(String s) {
	if (s.equals("-")) return null;
	StringBuilder sb = new StringBuilder();
	for (int i = 0; i < s.length(); i++) {
		char c = s.charAt(i);
		if (c != '\\') { sb.append(c); continue; }
		char n = s.charAt(++i);
		switch (n) {
			case 'n': sb.append('\n'); break;
			case 't': sb.append('\t'); break;
			case 'r': sb.append('\r'); break;
			case '0': sb.append('\0'); break;
			case '\\': sb.append('\\'); break;
			case 'u': sb.append((char) Integer.parseInt(s.substring(i + 1, i + 5), 16)); i += 4; break;
			default: throw new RuntimeException("bad escape " + n);
		}
	}
	return sb.toString();
}

StringBuilder out = new StringBuilder();
StringWriter sw = null;
EnigmaFileWriter w = null;
List<String> rets = new ArrayList<>();

void finish() {
	if (w == null) return;
	out.append("returns: ").append(String.join(",", rets)).append('\n');
	out.append(sw.toString());
	out.append("--- end\n");
}

for (String line : Files.readAllLines(Paths.get("ops.txt"))) {
	if (line.startsWith("#") || line.isEmpty()) continue;
	if (line.startsWith("=== ")) {
		finish();
		out.append(line).append('\n');
		sw = new StringWriter();
		w = new EnigmaFileWriter(sw);
		rets = new ArrayList<>();
		continue;
	}
	String[] p = line.split("\t", -1);
	switch (p[0]) {
		case "H": rets.add("H" + w.visitHeader()); w.visitNamespaces("src", List.of("dst")); break;
		case "C": rets.add("C" + w.visitClass(unesc(p[1]))); break;
		case "F": rets.add("F" + w.visitField(unesc(p[1]), unesc(p[2]))); break;
		case "M": rets.add("M" + w.visitMethod(unesc(p[1]), unesc(p[2]))); break;
		case "A": rets.add("A" + w.visitMethodArg(Integer.parseInt(p[1]), Integer.parseInt(p[2]), unesc(p[3]))); break;
		case "V": rets.add("V" + w.visitMethodVar(Integer.parseInt(p[1]), Integer.parseInt(p[2]), Integer.parseInt(p[3]), Integer.parseInt(p[4]), unesc(p[5]))); break;
		case "D": w.visitDstName(MappedElementKind.valueOf(p[1]), Integer.parseInt(p[2]), unesc(p[3])); break;
		case "E": rets.add("E" + w.visitElementContent(MappedElementKind.valueOf(p[1]))); break;
		case "K": w.visitComment(MappedElementKind.valueOf(p[1]), unesc(p[2])); break;
		case "X": rets.add("X" + w.visitEnd()); break;
		default: throw new RuntimeException("bad op " + line);
	}
}
finish();
out.append("flags: ").append(w.getFlags()).append('\n');
Files.write(Paths.get("expected.txt"), out.toString().getBytes(StandardCharsets.UTF_8));
/exit
