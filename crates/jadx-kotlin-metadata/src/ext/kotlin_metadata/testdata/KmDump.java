// Reference dumper for the kotlin-metadata tests (run with the jars of jadx-java-ref/lib on the classpath):
//   java KmDump <apk> <out>             dump every @Metadata jadx loads (oreo_metadata.txt is a subset)
//   java KmDump cases <in> <out>        decode crafted cases (gen_cases.py) -> error_cases.txt
import java.io.*;
import java.util.*;
import jadx.api.*;
import jadx.core.dex.nodes.*;
import jadx.api.plugins.input.data.annotations.*;
import kotlin.metadata.*;
import kotlin.metadata.jvm.*;

public class KmDump {
	static String esc(String s) {
		if (s == null) return "\\N";
		StringBuilder sb = new StringBuilder();
		for (int i = 0; i < s.length(); i++) {
			char c = s.charAt(i);
			if (c >= 0x20 && c < 0x7f && c != '\\') sb.append(c);
			else sb.append(String.format("\\u%04x", (int) c));
		}
		return sb.toString();
	}

	static String exc(Throwable t) {
		String s = "error=" + t.getClass().getName() + ": " + t.getMessage();
		if (t.getCause() != null) s += "\ncause=" + t.getCause().getClass().getName() + ": " + t.getCause().getMessage();
		return s;
	}

	public static String dump(kotlin.Metadata m, boolean strict) {
		StringBuilder sb = new StringBuilder();
		try {
			KotlinClassMetadata km = strict ? KotlinClassMetadata.readStrict(m) : KotlinClassMetadata.readLenient(m);
			sb.append("kind=").append(km.getClass().getSimpleName()).append('\n');
			if (km instanceof KotlinClassMetadata.Class) {
				KmClass c = ((KotlinClassMetadata.Class) km).getKmClass();
				sb.append("name=").append(esc(c.getName())).append('\n');
				sb.append("flags=").append(c.getFlags$kotlin_metadata()).append('\n');
				sb.append("isData=").append(kotlin.metadata.Attributes.isData(c)).append('\n');
				sb.append("companion=").append(esc(c.getCompanionObject())).append('\n');
				for (KmFunction f : c.getFunctions()) {
					JvmMethodSignature sig = JvmExtensionsKt.getSignature(f);
					sb.append("fun ").append(esc(f.getName())).append(" flags=").append(f.getFlags$kotlin_metadata())
						.append(" sig=").append(sig == null ? "\\N" : esc(sig.toString())).append(" params=");
					for (KmValueParameter p : f.getValueParameters()) {
						sb.append(esc(p.getName())).append('/').append(p.getFlags$kotlin_metadata()).append(',');
					}
					sb.append('\n');
				}
				for (KmProperty p : c.getProperties()) {
					JvmFieldSignature fs = JvmExtensionsKt.getFieldSignature(p);
					sb.append("prop ").append(esc(p.getName())).append(" flags=").append(p.getFlags$kotlin_metadata())
						.append(" field=").append(fs == null ? "\\N" : esc(fs.toString())).append('\n');
				}
			}
		} catch (Throwable t) {
			sb.append(exc(t)).append('\n');
		}
		return sb.toString();
	}

	static List<EncodedValue> list(IAnnotation a, String n) {
		EncodedValue v = a.getValues().get(n);
		if (v == null || v.getType() != EncodedType.ENCODED_ARRAY) return null;
		return (List<EncodedValue>) v.getValue();
	}

	static String unesc(String s) {
		if (s.equals("\\N")) return null;
		StringBuilder sb = new StringBuilder();
		for (int i = 0; i < s.length(); i++) {
			char c = s.charAt(i);
			if (c == '\\') { sb.append((char) Integer.parseInt(s.substring(i + 2, i + 6), 16)); i += 5; }
			else sb.append(c);
		}
		return sb.toString();
	}

	static void cases(String in, String outF) throws Exception {
		List<String> lines = java.nio.file.Files.readAllLines(new File(in).toPath(), java.nio.charset.StandardCharsets.UTF_8);
		PrintStream out = new PrintStream(new FileOutputStream(outF), false, "UTF-8");
		Integer k = null, xi = null; int[] mv = null; String xs = null, pn = null;
		List<String> d1 = null, d2 = null;
		for (String line : lines) {
			if (line.startsWith("CASE ")) { k = null; xi = null; mv = null; xs = null; pn = null; d1 = null; d2 = null; out.println(line); continue; }
			if (line.equals("END")) {
				kotlin.Metadata m = JvmMetadataUtil.Metadata(k, mv, d1 == null ? null : d1.toArray(new String[0]), d2 == null ? null : d2.toArray(new String[0]), xs, pn, xi);
				out.println("LENIENT");
				out.print(dump(m, false));
				out.println("STRICT");
				out.print(dump(m, true));
				out.println("END");
				continue;
			}
			out.println(line);
			int sp = line.indexOf(' '); String key = sp < 0 ? line : line.substring(0, sp), val = sp < 0 ? "" : line.substring(sp + 1);
			switch (key) {
				case "k": k = val.equals("\\N") ? null : Integer.valueOf(val); break;
				case "xi": xi = val.equals("\\N") ? null : Integer.valueOf(val); break;
				case "xs": xs = unesc(val); break;
				case "pn": pn = unesc(val); break;
				case "mv":
					if (val.equals("\\N")) mv = null;
					else { String b = val.substring(1, val.length() - 1).trim(); mv = b.isEmpty() ? new int[0] : Arrays.stream(b.split(",")).mapToInt(x -> Integer.parseInt(x.trim())).toArray(); }
					break;
				case "d1": if (d1 == null) d1 = new ArrayList<>(); d1.add(unesc(val)); break;
				case "d2": if (d2 == null) d2 = new ArrayList<>(); d2.add(unesc(val)); break;
				case "d1empty": d1 = new ArrayList<>(); break;
				case "d2empty": d2 = new ArrayList<>(); break;
			}
		}
		out.close();
	}

	public static void main(String[] argv) throws Exception {
		if (argv[0].equals("cases")) { cases(argv[1], argv[2]); return; }
		JadxArgs args = new JadxArgs();
		args.setInputFile(new File(argv[0]));
		args.setDeobfuscationOn(false);
		try (JadxDecompiler jadx = new JadxDecompiler(args)) {
			jadx.load();
			PrintStream out = new PrintStream(new FileOutputStream(argv[1]), false, "UTF-8");
			for (ClassNode cls : jadx.getRoot().getClasses()) {
				IAnnotation a = cls.getAnnotation("Lkotlin/Metadata;");
				if (a == null) continue;
				out.println("CLASS " + esc(cls.getClassInfo().getRawName()));
				Integer k = null, xi = null; String xs = null, pn = null;
				EncodedValue v;
				if ((v = a.getValues().get("k")) != null) k = (Integer) v.getValue();
				if ((v = a.getValues().get("xi")) != null) xi = (Integer) v.getValue();
				if ((v = a.getValues().get("xs")) != null) xs = (String) v.getValue();
				if ((v = a.getValues().get("pn")) != null) pn = (String) v.getValue();
				List<EncodedValue> mvL = list(a, "mv"), d1L = list(a, "d1"), d2L = list(a, "d2");
				int[] mv = mvL == null ? null : mvL.stream().mapToInt(e -> (Integer) e.getValue()).toArray();
				String[] d1 = d1L == null ? null : d1L.stream().map(e -> (String) e.getValue()).toArray(String[]::new);
				String[] d2 = d2L == null ? null : d2L.stream().map(e -> (String) e.getValue()).toArray(String[]::new);
				out.println("k " + (k == null ? "\\N" : k));
				out.println("mv " + (mv == null ? "\\N" : Arrays.toString(mv)));
				out.println("xi " + (xi == null ? "\\N" : xi));
				out.println("xs " + esc(xs));
				out.println("pn " + esc(pn));
				if (d1 != null) for (String s : d1) out.println("d1 " + esc(s));
				if (d2 != null) for (String s : d2) out.println("d2 " + esc(s));
				kotlin.Metadata m = JvmMetadataUtil.Metadata(k, mv, d1, d2, xs, pn, xi);
				out.println("LENIENT");
				out.print(dump(m, false));
				out.println("STRICT");
				out.print(dump(m, true));
				out.println("END");
			}
			out.close();
		}
	}
}
