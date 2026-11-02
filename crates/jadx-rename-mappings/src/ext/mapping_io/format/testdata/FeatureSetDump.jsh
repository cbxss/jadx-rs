// Generates feature_set_dump.txt: jshell --class-path mapping-io-0.8.0.jar:annotations.jar -q FeatureSetDump.jsh
import net.fabricmc.mappingio.format.*;
import net.fabricmc.mappingio.format.FeatureSet.*;
String n(NameSupport s){return s.srcNames()+"/"+s.dstNames();}
String d(DescSupport s){return s.srcDescs()+"/"+s.dstDescs();}
String l(LocalSupport s){return "pos="+s.positions()+" lv="+s.lvIndices()+" lvt="+s.lvtRowIndices()+" start="+s.startOpIndices()+" end="+s.endOpIndices()+" names="+n(s)+" descs="+d(s);}
String dump(FeatureSet f){return "ns="+f.hasNamespaces()+" fileMeta="+f.fileMetadata()+" elemMeta="+f.elementMetadata()+"\n packages="+n(f.packages())+"\n classes="+n(f.classes())+" repack="+f.classes().hasRepackaging()+"\n fields="+n(f.fields())+" descs="+d(f.fields())+"\n methods="+n(f.methods())+" descs="+d(f.methods())+"\n args "+l(f.args())+"\n vars "+l(f.vars())+"\n elemComments="+f.elementComments()+" fileComments="+f.hasFileComments()+"\n supports pkg="+f.supportsPackages()+" cls="+f.supportsClasses()+" fld="+f.supportsFields()+" mth="+f.supportsMethods()+" arg="+f.supportsArgs()+" var="+f.supportsVars()+"\n";}
for (var m : MappingFormat.values()) System.out.print(m.name()+"\n "+dump(m.features())+" deprecated "+m.hasNamespaces+" "+m.hasFieldDescriptors+" "+m.supportsComments+" "+m.supportsArgs+" "+m.supportsLocals+"\n");
System.out.print("CREATE\n "+dump(FeatureSetBuilder.create().build()));
System.out.print("FULL\n "+dump(new FeatureSetBuilder(true).build()));
System.out.print("FROM_TINY2\n "+dump(FeatureSetBuilder.createFrom(MappingFormat.TINY_2_FILE.features()).build()));
for (var e : FeaturePresence.values()) System.out.print(e.ordinal()+" "+e+"\n");
for (var e : MetadataSupport.values()) System.out.print(e.ordinal()+" "+e+"\n");
for (var e : ElementCommentSupport.values()) System.out.print(e.ordinal()+" "+e+"\n");
/exit
