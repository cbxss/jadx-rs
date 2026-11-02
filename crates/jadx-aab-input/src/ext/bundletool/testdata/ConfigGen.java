// Generates config_expected.txt (fixture of ../config.rs) from config_cases.txt:
//   javac -cp protobuf-java-3.25.3.jar:bundletool-1.18.3.jar -d out ConfigGen.java
//   java -cp out:<same jars> ConfigGen [stream] < config_cases.txt > config_expected.txt
// Case line: hex bytes (`-` = empty). Output: `<hex>\t<OK dump | ERR exception>`.
import com.android.bundle.Config.*;
import java.io.*;
import java.util.*;

public class ConfigGen {
  static byte[] hex(String h) {
    if (h.equals("-")) return new byte[0];
    String s = h.replaceAll("\\s", "");
    byte[] b = new byte[s.length() / 2];
    for (int i = 0; i < b.length; i++) b[i] = (byte) Integer.parseInt(s.substring(2 * i, 2 * i + 2), 16);
    return b;
  }
  static String q(String s) {
    return "\"" + s.replace("\\", "\\\\").replace("\"", "\\\"").replace("\n", "\\n").replace("\0", "\\0") + "\"";
  }
  static String strs(List<String> l) {
    List<String> o = new ArrayList<>();
    for (String s : l) o.add(q(s));
    return "[" + String.join(";", o) + "]";
  }
  static String dim(SplitDimension d) {
    return "(" + d.getValueValue() + "," + d.getValue() + "," + d.getNegate() + "," + d.hasSuffixStripping() + ","
        + d.getSuffixStripping().getEnabled() + "," + q(d.getSuffixStripping().getDefaultSuffix()) + ")";
  }
  static String dims(List<SplitDimension> l) {
    List<String> o = new ArrayList<>();
    for (SplitDimension d : l) o.add(dim(d));
    return "[" + String.join(";", o) + "]";
  }
  static String dump(BundleConfig b) {
    List<String> f = new ArrayList<>();
    f.add("" + b.hasBundletool()); f.add(q(b.getBundletool().getVersion()));
    f.add("" + b.hasOptimizations());
    Optimizations o = b.getOptimizations();
    f.add("" + o.hasSplitsConfig()); f.add(dims(o.getSplitsConfig().getSplitDimensionList()));
    f.add("" + o.hasUncompressNativeLibraries()); f.add("" + o.getUncompressNativeLibraries().getEnabled());
    f.add("" + o.getUncompressNativeLibraries().getAlignmentValue()); f.add("" + o.getUncompressNativeLibraries().getAlignment());
    f.add("" + o.hasUncompressDexFiles()); f.add("" + o.getUncompressDexFiles().getEnabled());
    f.add("" + o.getUncompressDexFiles().getUncompressedDexTargetSdkValue()); f.add("" + o.getUncompressDexFiles().getUncompressedDexTargetSdk());
    StandaloneConfig sc = o.getStandaloneConfig();
    f.add("" + o.hasStandaloneConfig()); f.add(dims(sc.getSplitDimensionList())); f.add("" + sc.getStrip64BitLibraries());
    f.add("" + sc.getDexMergingStrategyValue()); f.add("" + sc.getDexMergingStrategy());
    f.add("" + sc.getFeatureModulesModeValue()); f.add("" + sc.getFeatureModulesMode());
    ResourceOptimizations ro = o.getResourceOptimizations();
    f.add("" + o.hasResourceOptimizations()); f.add("" + ro.getSparseEncodingValue()); f.add("" + ro.getSparseEncoding());
    ResourceOptimizations.CollapsedResourceNames c = ro.getCollapsedResourceNames();
    f.add("" + ro.hasCollapsedResourceNames()); f.add("" + c.getCollapseResourceNames());
    List<String> rs = new ArrayList<>();
    for (ResourceOptimizations.ResourceTypeAndName r : c.getNoCollapseResourcesList()) rs.add("(" + q(r.getType()) + "," + q(r.getName()) + ")");
    f.add("[" + String.join(";", rs) + "]");
    f.add(strs(c.getNoCollapseResourceTypesList())); f.add("" + c.getDeduplicateResourceEntries());
    f.add("" + o.hasStoreArchive()); f.add("" + o.getStoreArchive().getEnabled());
    f.add("" + o.getInjectMinSdk()); f.add("" + o.getInjectMinSdkSettingValue()); f.add("" + o.getInjectMinSdkSetting());
    Compression cm = b.getCompression();
    f.add("" + b.hasCompression()); f.add(strs(cm.getUncompressedGlobList()));
    f.add("" + cm.getInstallTimeAssetModuleDefaultCompressionValue()); f.add("" + cm.getInstallTimeAssetModuleDefaultCompression());
    f.add("" + cm.getApkCompressionAlgorithmValue()); f.add("" + cm.getApkCompressionAlgorithm());
    f.add("" + b.hasMasterResources()); f.add("" + b.getMasterResources().getResourceIdsList().toString().replace(", ", ";"));
    f.add(strs(b.getMasterResources().getResourceNamesList()));
    ApexConfig ac = b.getApexConfig();
    f.add("" + b.hasApexConfig());
    List<String> es = new ArrayList<>();
    for (ApexEmbeddedApkConfig e : ac.getApexEmbeddedApkConfigList()) es.add("(" + q(e.getPackageName()) + "," + q(e.getPath()) + ")");
    f.add("[" + String.join(";", es) + "]");
    List<String> as = new ArrayList<>();
    for (SupportedAbiSet s : ac.getSupportedAbiSetList()) as.add(strs(s.getAbiList()));
    f.add("[" + String.join(";", as) + "]");
    List<String> us = new ArrayList<>();
    for (UnsignedEmbeddedApkConfig u : b.getUnsignedEmbeddedApkConfigList()) us.add(q(u.getPath()));
    f.add("[" + String.join(";", us) + "]");
    f.add("" + b.hasAssetModulesConfig()); f.add(b.getAssetModulesConfig().getAppVersionList().toString().replace(", ", ";"));
    f.add(q(b.getAssetModulesConfig().getAssetVersionTag()));
    f.add("" + b.getTypeValue()); f.add("" + b.getType());
    f.add("" + b.hasLocales()); f.add("" + b.getLocales().getInjectLocaleConfig());
    f.add("" + b.getSerializedSize()); f.add(q(b.toString()));
    return "OK " + String.join(",", f);
  }
  public static void main(String[] a) throws Exception {
    boolean stream = a.length > 0;
    BufferedReader br = new BufferedReader(new InputStreamReader(System.in, "UTF-8"));
    PrintStream out = new PrintStream(System.out, true, "UTF-8");
    String line;
    while ((line = br.readLine()) != null) {
      if (line.isEmpty() || line.startsWith("#")) continue;
      String r;
      try {
        byte[] d = hex(line);
        BundleConfig b = stream ? BundleConfig.parseFrom(new ByteArrayInputStream(d)) : BundleConfig.parseFrom(d);
        r = dump(b);
      } catch (Throwable e) {
        r = "ERR " + e;
      }
      out.println(line + "\t" + r);
    }
  }
}
