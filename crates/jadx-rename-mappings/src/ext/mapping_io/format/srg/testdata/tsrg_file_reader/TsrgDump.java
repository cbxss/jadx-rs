import java.io.*;
import java.util.*;
import net.fabricmc.mappingio.*;
import net.fabricmc.mappingio.format.srg.TsrgFileReader;

// javac -cp mapping-io-0.8.0.jar TsrgDump.java && java -cp mapping-io-0.8.0.jar:. TsrgDump < cases.txt > expected.txt
public class TsrgDump {
	static class Rec implements MappingVisitor {
		StringBuilder sb = new StringBuilder();
		Set<MappingFlag> flags; int passes;
		boolean headerRet = true, contentRet = true, classRet = true, elemRet = true, memberRet = true, argRet = true;
		Rec(Set<MappingFlag> f, int p) { flags = f; passes = p; }
		void l(String s) { sb.append(s).append('\n'); }
		public Set<MappingFlag> getFlags() { return flags; }
		public boolean visitHeader() { l("header"); return headerRet; }
		public void visitNamespaces(String s, List<String> d) { l("ns " + s + " " + d); }
		public void visitMetadata(String k, String v) { l("meta " + k + " " + v); }
		public boolean visitContent() { l("content"); return contentRet; }
		public boolean visitClass(String n) { l("class " + n); return classRet; }
		public boolean visitField(String n, String d) { l("field " + n + " " + d); return memberRet; }
		public boolean visitMethod(String n, String d) { l("method " + n + " " + d); return memberRet; }
		public boolean visitMethodArg(int a, int b, String n) { l("arg " + a + " " + b + " " + n); return argRet; }
		public boolean visitMethodVar(int a, int b, int c, int d, String n) { l("var"); return true; }
		public boolean visitEnd() { l("end"); return --passes <= 0; }
		public void visitDstName(MappedElementKind k, int ns, String n) { l("dst " + k + " " + ns + " " + n); }
		public void visitDstDesc(MappedElementKind k, int ns, String d) { l("dstdesc " + k + " " + ns + " " + d); }
		public boolean visitElementContent(MappedElementKind k) { l("elem " + k); return elemRet; }
		public void visitComment(MappedElementKind k, String c) { l("comment " + k + " " + c); }
	}

	static String run(String mode, String in) {
		Set<MappingFlag> flags = EnumSet.noneOf(MappingFlag.class); int passes = 1;
		if (mode.equals("multi")) { flags.add(MappingFlag.NEEDS_MULTIPLE_PASSES); passes = 2; }
		if (mode.equals("nomark")) passes = 2;
		Rec r = new Rec(flags, passes);
		if (mode.equals("noclass")) r.classRet = false;
		if (mode.equals("noelem")) r.elemRet = false;
		if (mode.equals("nocontent")) r.contentRet = false;
		if (mode.equals("noheader")) r.headerRet = false;
		if (mode.equals("nomember")) r.memberRet = false;
		if (mode.equals("noarg")) r.argRet = false;
		try {
			if (mode.equals("getns")) r.l("getns " + TsrgFileReader.getNamespaces(new StringReader(in)));
			else if (mode.equals("ns")) TsrgFileReader.read(new StringReader(in), "obf", "srg", r);
			else if (mode.equals("nssrcempty")) TsrgFileReader.read(new StringReader(in), "", "srg", r);
			else if (mode.equals("nsdstempty")) TsrgFileReader.read(new StringReader(in), "obf", "", r);
			else TsrgFileReader.read(new StringReader(in), r);
		} catch (Throwable t) { r.l("! " + t); }
		return r.sb.toString();
	}

	public static void main(String[] a) throws Exception {
		BufferedReader br = new BufferedReader(new InputStreamReader(System.in, "UTF-8"));
		// input: lines "mode<TAB>escaped-input" where \n \r \t are escaped as \\n etc
		String line;
		while ((line = br.readLine()) != null) {
			int t = line.indexOf('\t');
			String mode = line.substring(0, t);
			String in = line.substring(t + 1).replace("\\n", "\n").replace("\\r", "\r").replace("\\t", "\t");
			System.out.println("=== " + mode + " " + line.substring(t + 1));
			System.out.print(run(mode, in));
		}
	}
}
