// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/MappingFormat.java

use std::sync::LazyLock;

use jadx_java::java::exceptions::{ILLEGAL_ARGUMENT_EXCEPTION, UNSUPPORTED_OPERATION_EXCEPTION};
use jadx_java::java::jstr::JStr;
use jadx_java::java::util::JavaEnum;
use jadx_java::jthrow;

use super::feature_set::{ElementCommentSupport, FeaturePresence, FeatureSet, FeatureSetBuilder, MetadataSupport};

/// Java `enum MappingFormat` (mapping-io 0.8.0). Equality is enum identity (`==`), i.e. variant
/// equality. The Java fields (`name`, `fileExt`, `hasWriter`, the deprecated booleans) are
/// exposed as functions; `features` is built once per constant, in declaration order (constants
/// built with `FeatureSetBuilder.createFrom(X.features)` read an earlier constant's set).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum MappingFormat {
	TinyFile,
	Tiny2File,
	EnigmaFile,
	EnigmaDir,
	ProguardFile,
	SrgFile,
	XsrgFile,
	JamFile,
	CsrgFile,
	TsrgFile,
	Tsrg2File,
	IntellijMigrationMapFile,
	RecafSimpleFile,
	JobfFile,
}

impl JavaEnum for MappingFormat {
	const VALUES: &'static [Self] = &[
		MappingFormat::TinyFile,
		MappingFormat::Tiny2File,
		MappingFormat::EnigmaFile,
		MappingFormat::EnigmaDir,
		MappingFormat::ProguardFile,
		MappingFormat::SrgFile,
		MappingFormat::XsrgFile,
		MappingFormat::JamFile,
		MappingFormat::CsrgFile,
		MappingFormat::TsrgFile,
		MappingFormat::Tsrg2File,
		MappingFormat::IntellijMigrationMapFile,
		MappingFormat::RecafSimpleFile,
		MappingFormat::JobfFile,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

/// `private final FeatureSet features` of every constant, indexed by ordinal. Built exactly as the
/// enum constructors' `featureBuilder.build()` calls, in declaration order.
static FEATURES: LazyLock<Vec<FeatureSet>> = LazyLock::new(|| {
	use FeaturePresence::{Absent, Optional, Required};
	let mut v: Vec<FeatureSet> = Vec::with_capacity(14);
	// TINY_FILE
	v.push(
		FeatureSetBuilder::create()
			.with_namespaces(true)
			.with_file_metadata(MetadataSupport::Fixed)
			.with_classes(|c| {
				c.with_src_names(Required).with_dst_names(Optional).with_repackaging(true);
			})
			.with_fields(|f| {
				f.with_src_names(Required).with_dst_names(Optional).with_src_descs(Required);
			})
			.with_methods(|m| {
				m.with_src_names(Required).with_dst_names(Optional).with_src_descs(Required);
			})
			.with_file_comments(true)
			.build(),
	);
	// TINY_2_FILE
	v.push(
		FeatureSetBuilder::create()
			.with_namespaces(true)
			.with_file_metadata(MetadataSupport::Arbitrary)
			.with_classes(|c| {
				c.with_src_names(Required).with_dst_names(Optional).with_repackaging(true);
			})
			.with_fields(|f| {
				f.with_src_names(Required).with_dst_names(Optional).with_src_descs(Required);
			})
			.with_methods(|m| {
				m.with_src_names(Required).with_dst_names(Optional).with_src_descs(Required);
			})
			.with_args(|a| {
				a.with_lv_indices(Required).with_src_names(Optional).with_dst_names(Optional);
			})
			.with_vars(|v| {
				v.with_lv_indices(Required)
					.with_lvt_row_indices(Optional)
					.with_start_op_indices(Required)
					.with_src_names(Optional)
					.with_dst_names(Optional);
			})
			.with_element_comments(ElementCommentSupport::Shared)
			.with_file_comments(true)
			.build(),
	);
	// ENIGMA_FILE
	v.push(
		FeatureSetBuilder::create()
			.with_element_metadata(MetadataSupport::Fixed)
			.with_classes(|c| {
				c.with_src_names(Required).with_dst_names(Optional).with_repackaging(true);
			})
			.with_fields(|f| {
				f.with_src_names(Required).with_dst_names(Optional).with_src_descs(Required);
			})
			.with_methods(|m| {
				m.with_src_names(Required).with_dst_names(Optional).with_src_descs(Required);
			})
			.with_args(|a| {
				a.with_lv_indices(Required).with_dst_names(Optional);
			})
			.with_element_comments(ElementCommentSupport::Shared)
			.with_file_comments(true)
			.build(),
	);
	// ENIGMA_DIR: createFrom(ENIGMA_FILE.features)
	let enigma_dir = FeatureSetBuilder::create_from(&v[MappingFormat::EnigmaFile as usize]).build();
	v.push(enigma_dir);
	// PROGUARD_FILE
	v.push(
		FeatureSetBuilder::create()
			.with_element_metadata(MetadataSupport::Fixed)
			.with_classes(|c| {
				c.with_src_names(Required).with_dst_names(Required).with_repackaging(true);
			})
			.with_fields(|f| {
				f.with_src_names(Required).with_dst_names(Required).with_src_descs(Required);
			})
			.with_methods(|m| {
				m.with_src_names(Required).with_dst_names(Required).with_src_descs(Required);
			})
			.with_file_comments(true)
			.build(),
	);
	// SRG_FILE
	v.push(
		FeatureSetBuilder::create()
			.with_packages(|p| {
				p.with_src_names(Required).with_dst_names(Required);
			})
			.with_classes(|c| {
				c.with_src_names(Required).with_dst_names(Required).with_repackaging(true);
			})
			.with_fields(|f| {
				f.with_src_names(Required).with_dst_names(Required);
			})
			.with_methods(|m| {
				m.with_src_names(Required).with_dst_names(Required).with_src_descs(Required).with_dst_descs(Required);
			})
			.with_file_comments(true)
			.build(),
	);
	// XSRG_FILE: createFrom(SRG_FILE.features)
	let xsrg = FeatureSetBuilder::create_from(&v[MappingFormat::SrgFile as usize])
		.with_fields(|f| {
			f.with_src_descs(Required).with_dst_descs(Required);
		})
		.build();
	v.push(xsrg);
	// JAM_FILE: createFrom(SRG_FILE.features)
	let jam = FeatureSetBuilder::create_from(&v[MappingFormat::SrgFile as usize])
		.with_packages(|p| {
			p.with_src_names(Absent).with_dst_names(Absent);
		})
		.with_fields(|f| {
			f.with_src_descs(Required);
		})
		.with_methods(|m| {
			m.with_dst_descs(Absent);
		})
		.with_args(|a| {
			a.with_positions(Required).with_src_descs(Optional).with_dst_names(Required);
		})
		.build();
	v.push(jam);
	// CSRG_FILE: createFrom(SRG_FILE.features)
	let csrg = FeatureSetBuilder::create_from(&v[MappingFormat::SrgFile as usize])
		.with_methods(|m| {
			m.with_dst_descs(Absent);
		})
		.build();
	v.push(csrg);
	// TSRG_FILE: createFrom(CSRG_FILE.features)
	let tsrg = FeatureSetBuilder::create_from(&v[MappingFormat::CsrgFile as usize]).build();
	v.push(tsrg);
	// TSRG_2_FILE: createFrom(TSRG_FILE.features)
	let tsrg2 = FeatureSetBuilder::create_from(&v[MappingFormat::TsrgFile as usize])
		.with_namespaces(true)
		.with_element_metadata(MetadataSupport::Fixed)
		.with_fields(|f| {
			f.with_src_descs(Optional);
		})
		.with_args(|a| {
			a.with_lv_indices(Required).with_src_names(Required).with_dst_names(Required);
		})
		.build();
	v.push(tsrg2);
	// INTELLIJ_MIGRATION_MAP_FILE
	v.push(
		FeatureSetBuilder::create()
			.with_file_metadata(MetadataSupport::Fixed)
			.with_packages(|p| {
				p.with_src_names(Required).with_dst_names(Required);
			})
			.with_classes(|c| {
				c.with_src_names(Required).with_dst_names(Required).with_repackaging(true);
			})
			.with_file_comments(true)
			.build(),
	);
	// RECAF_SIMPLE_FILE
	v.push(
		FeatureSetBuilder::create()
			.with_classes(|c| {
				c.with_src_names(Required).with_dst_names(Required).with_repackaging(true);
			})
			.with_fields(|f| {
				f.with_src_names(Required).with_src_descs(Optional).with_dst_names(Required);
			})
			.with_methods(|m| {
				m.with_src_names(Required).with_dst_names(Required).with_src_descs(Required);
			})
			.with_file_comments(true)
			.build(),
	);
	// JOBF_FILE
	v.push(
		FeatureSetBuilder::create()
			.with_packages(|p| {
				p.with_src_names(Required).with_dst_names(Required);
			})
			.with_classes(|c| {
				c.with_src_names(Required).with_dst_names(Required);
			})
			.with_fields(|f| {
				f.with_src_names(Required).with_dst_names(Required).with_src_descs(Required);
			})
			.with_methods(|m| {
				m.with_src_names(Required).with_dst_names(Required).with_src_descs(Required);
			})
			.with_file_comments(true)
			.build(),
	);
	debug_assert_eq!(v.len(), MappingFormat::VALUES.len());
	v
});

impl MappingFormat {
	/// Java compiler-generated `MappingFormat.values()`: declaration order.
	pub fn values() -> &'static [MappingFormat] {
		Self::VALUES
	}

	/// Java compiler-generated `MappingFormat.valueOf(String)` (`Enum.valueOf`): exact constant-name
	/// lookup; a miss unwinds `IllegalArgumentException` with the JDK message.
	pub fn value_of(name: JStr) -> MappingFormat {
		for &e in Self::VALUES {
			if name == e.name() {
				return e;
			}
		}
		jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "No enum constant net.fabricmc.mappingio.format.MappingFormat.{}", name);
	}

	/// Java `Enum.name()` (= `toString()`, not overridden): the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			MappingFormat::TinyFile => "TINY_FILE",
			MappingFormat::Tiny2File => "TINY_2_FILE",
			MappingFormat::EnigmaFile => "ENIGMA_FILE",
			MappingFormat::EnigmaDir => "ENIGMA_DIR",
			MappingFormat::ProguardFile => "PROGUARD_FILE",
			MappingFormat::SrgFile => "SRG_FILE",
			MappingFormat::XsrgFile => "XSRG_FILE",
			MappingFormat::JamFile => "JAM_FILE",
			MappingFormat::CsrgFile => "CSRG_FILE",
			MappingFormat::TsrgFile => "TSRG_FILE",
			MappingFormat::Tsrg2File => "TSRG_2_FILE",
			MappingFormat::IntellijMigrationMapFile => "INTELLIJ_MIGRATION_MAP_FILE",
			MappingFormat::RecafSimpleFile => "RECAF_SIMPLE_FILE",
			MappingFormat::JobfFile => "JOBF_FILE",
		}
	}

	/// Java `Enum.toString()` as a `JStr` (equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}

	/// Java `public final String name` (human-readable format name).
	pub fn name_field(self) -> &'static str {
		match self {
			MappingFormat::TinyFile => "Tiny file",
			MappingFormat::Tiny2File => "Tiny v2 file",
			MappingFormat::EnigmaFile => "Enigma file",
			MappingFormat::EnigmaDir => "Enigma directory",
			MappingFormat::ProguardFile => "ProGuard file",
			MappingFormat::SrgFile => "SRG file",
			MappingFormat::XsrgFile => "XSRG file",
			MappingFormat::JamFile => "JAM file",
			MappingFormat::CsrgFile => "CSRG file",
			MappingFormat::TsrgFile => "TSRG file",
			MappingFormat::Tsrg2File => "TSRG v2 file",
			MappingFormat::IntellijMigrationMapFile => "IntelliJ migration map file",
			MappingFormat::RecafSimpleFile => "Recaf Simple file",
			MappingFormat::JobfFile => "JOBF file",
		}
	}

	/// Java `@Nullable public final String fileExt`; `None` for the directory format.
	pub fn file_ext(self) -> Option<&'static str> {
		match self {
			MappingFormat::TinyFile => Some("tiny"),
			MappingFormat::Tiny2File => Some("tiny"),
			MappingFormat::EnigmaFile => Some("mapping"),
			MappingFormat::EnigmaDir => None,
			MappingFormat::ProguardFile => Some("txt"),
			MappingFormat::SrgFile => Some("srg"),
			MappingFormat::XsrgFile => Some("xsrg"),
			MappingFormat::JamFile => Some("jam"),
			MappingFormat::CsrgFile => Some("csrg"),
			MappingFormat::TsrgFile => Some("tsrg"),
			MappingFormat::Tsrg2File => Some("tsrg"),
			MappingFormat::IntellijMigrationMapFile => Some("xml"),
			MappingFormat::RecafSimpleFile => Some("txt"),
			MappingFormat::JobfFile => Some("jobf"),
		}
	}

	/// Java `public final boolean hasWriter`: `true` for every constant in 0.8.0.
	pub fn has_writer(self) -> bool {
		true
	}

	/// Java `public FeatureSet features()`.
	pub fn features(self) -> &'static FeatureSet {
		&FEATURES[self as usize]
	}

	/// Java `public boolean hasSingleFile()`: `fileExt != null`.
	pub fn has_single_file(self) -> bool {
		self.file_ext().is_some()
	}

	/// Java `public String getGlobPattern()`: `"*." + fileExt`; the directory format unwinds
	/// `UnsupportedOperationException("not applicable to dir based format")`.
	pub fn get_glob_pattern(self) -> JStr {
		match self.file_ext() {
			None => jthrow!(UNSUPPORTED_OPERATION_EXCEPTION, "not applicable to dir based format"),
			Some(ext) => JStr::from(format!("*.{}", ext).as_str()),
		}
	}

	/// `@Deprecated public final boolean hasNamespaces` = `features.hasNamespaces()`.
	pub fn has_namespaces(self) -> bool {
		self.features().has_namespaces()
	}

	/// `@Deprecated public final boolean hasFieldDescriptors` =
	/// `fields().srcDescs() != ABSENT || fields().dstDescs() != ABSENT`.
	pub fn has_field_descriptors(self) -> bool {
		let fields = self.features().fields();
		fields.src_descs() != FeaturePresence::Absent || fields.dst_descs() != FeaturePresence::Absent
	}

	/// `@Deprecated public final boolean supportsComments` = `elementComments() != NONE`.
	pub fn supports_comments(self) -> bool {
		self.features().element_comments() != ElementCommentSupport::None
	}

	/// `@Deprecated public final boolean supportsArgs` = `features.supportsArgs()`.
	pub fn supports_args(self) -> bool {
		self.features().supports_args()
	}

	/// `@Deprecated public final boolean supportsLocals` = `features.supportsVars()`.
	pub fn supports_locals(self) -> bool {
		self.features().supports_vars()
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use jadx_java::java::exceptions::java_try;

	/// Captured from the real mapping-io 0.8.0 jar with jshell
	/// (`jshell --class-path mapping-io-0.8.0.jar`):
	/// ```text
	/// for (MappingFormat f : MappingFormat.values()) { String g; try { g = f.getGlobPattern(); }
	///   catch (Exception e) { g = e.toString(); } FeatureSet s = f.features();
	///   System.out.println(f.ordinal()+"|"+f.name()+"|"+f.name+"|"+f.fileExt+"|"+f.hasWriter+"|"
	///   +f.hasSingleFile()+"|"+g+"|"+f.hasNamespaces+"|"+f.hasFieldDescriptors+"|"
	///   +f.supportsComments+"|"+f.supportsArgs+"|"+f.supportsLocals+"|"+s.fileMetadata()+"|"
	///   +s.elementMetadata()+"|"+s.elementComments()+"|"+s.hasFileComments()+"|"
	///   +s.fields().srcDescs()+"|"+s.fields().dstDescs()+"|"+s.methods().dstDescs()+"|"
	///   +s.packages().srcNames()+"|"+s.args().positions()+"|"+s.args().lvIndices()+"|"
	///   +s.supportsVars()); }
	/// ```
	const JSHELL_FIXTURE: &str = "\
0|TINY_FILE|Tiny file|tiny|true|true|*.tiny|true|true|false|false|false|FIXED|NONE|NONE|true|REQUIRED|ABSENT|ABSENT|ABSENT|ABSENT|ABSENT|false
1|TINY_2_FILE|Tiny v2 file|tiny|true|true|*.tiny|true|true|true|true|true|ARBITRARY|NONE|SHARED|true|REQUIRED|ABSENT|ABSENT|ABSENT|ABSENT|REQUIRED|true
2|ENIGMA_FILE|Enigma file|mapping|true|true|*.mapping|false|true|true|true|false|NONE|FIXED|SHARED|true|REQUIRED|ABSENT|ABSENT|ABSENT|ABSENT|REQUIRED|false
3|ENIGMA_DIR|Enigma directory|null|true|false|java.lang.UnsupportedOperationException: not applicable to dir based format|false|true|true|true|false|NONE|FIXED|SHARED|true|REQUIRED|ABSENT|ABSENT|ABSENT|ABSENT|REQUIRED|false
4|PROGUARD_FILE|ProGuard file|txt|true|true|*.txt|false|true|false|false|false|NONE|FIXED|NONE|true|REQUIRED|ABSENT|ABSENT|ABSENT|ABSENT|ABSENT|false
5|SRG_FILE|SRG file|srg|true|true|*.srg|false|false|false|false|false|NONE|NONE|NONE|true|ABSENT|ABSENT|REQUIRED|REQUIRED|ABSENT|ABSENT|false
6|XSRG_FILE|XSRG file|xsrg|true|true|*.xsrg|false|true|false|false|false|NONE|NONE|NONE|true|REQUIRED|REQUIRED|REQUIRED|REQUIRED|ABSENT|ABSENT|false
7|JAM_FILE|JAM file|jam|true|true|*.jam|false|true|false|true|false|NONE|NONE|NONE|true|REQUIRED|ABSENT|ABSENT|ABSENT|REQUIRED|ABSENT|false
8|CSRG_FILE|CSRG file|csrg|true|true|*.csrg|false|false|false|false|false|NONE|NONE|NONE|true|ABSENT|ABSENT|ABSENT|REQUIRED|ABSENT|ABSENT|false
9|TSRG_FILE|TSRG file|tsrg|true|true|*.tsrg|false|false|false|false|false|NONE|NONE|NONE|true|ABSENT|ABSENT|ABSENT|REQUIRED|ABSENT|ABSENT|false
10|TSRG_2_FILE|TSRG v2 file|tsrg|true|true|*.tsrg|true|true|false|true|false|NONE|FIXED|NONE|true|OPTIONAL|ABSENT|ABSENT|REQUIRED|ABSENT|REQUIRED|false
11|INTELLIJ_MIGRATION_MAP_FILE|IntelliJ migration map file|xml|true|true|*.xml|false|false|false|false|false|FIXED|NONE|NONE|true|ABSENT|ABSENT|ABSENT|REQUIRED|ABSENT|ABSENT|false
12|RECAF_SIMPLE_FILE|Recaf Simple file|txt|true|true|*.txt|false|true|false|false|false|NONE|NONE|NONE|true|OPTIONAL|ABSENT|ABSENT|ABSENT|ABSENT|ABSENT|false
13|JOBF_FILE|JOBF file|jobf|true|true|*.jobf|false|true|false|false|false|NONE|NONE|NONE|true|REQUIRED|ABSENT|ABSENT|REQUIRED|ABSENT|ABSENT|false
";

	/// Java enum constant spelling of a CamelCase Rust variant (`Required` → `REQUIRED`).
	fn jname<T: std::fmt::Debug>(v: T) -> String {
		format!("{:?}", v).to_uppercase()
	}

	fn glob_or_exception(f: MappingFormat) -> String {
		match java_try(move || Ok(f.get_glob_pattern())) {
			Ok(g) => g.to_string(),
			Err(t) => t.to_string(),
		}
	}

	#[test]
	fn matches_real_mapping_io_dump() {
		let lines: Vec<&str> = JSHELL_FIXTURE.lines().collect();
		assert_eq!(lines.len(), MappingFormat::values().len());
		for (line, &f) in lines.iter().zip(MappingFormat::values()) {
			let s = f.features();
			let row = [
				f.ordinal().to_string(),
				f.name().to_string(),
				f.name_field().to_string(),
				f.file_ext().unwrap_or("null").to_string(),
				f.has_writer().to_string(),
				f.has_single_file().to_string(),
				glob_or_exception(f),
				f.has_namespaces().to_string(),
				f.has_field_descriptors().to_string(),
				f.supports_comments().to_string(),
				f.supports_args().to_string(),
				f.supports_locals().to_string(),
				jname(s.file_metadata()),
				jname(s.element_metadata()),
				jname(s.element_comments()),
				s.has_file_comments().to_string(),
				jname(s.fields().src_descs()),
				jname(s.fields().dst_descs()),
				jname(s.methods().dst_descs()),
				jname(s.packages().src_names()),
				jname(s.args().positions()),
				jname(s.args().lv_indices()),
				s.supports_vars().to_string(),
			]
			.join("|");
			assert_eq!(&row, line, "format {}", f.name());
		}
	}

	#[test]
	fn values_order_and_names() {
		let names: Vec<&str> = MappingFormat::values().iter().map(|f| f.name()).collect();
		assert_eq!(
			names,
			[
				"TINY_FILE",
				"TINY_2_FILE",
				"ENIGMA_FILE",
				"ENIGMA_DIR",
				"PROGUARD_FILE",
				"SRG_FILE",
				"XSRG_FILE",
				"JAM_FILE",
				"CSRG_FILE",
				"TSRG_FILE",
				"TSRG_2_FILE",
				"INTELLIJ_MIGRATION_MAP_FILE",
				"RECAF_SIMPLE_FILE",
				"JOBF_FILE",
			]
		);
		for (i, &f) in MappingFormat::values().iter().enumerate() {
			assert_eq!(f.ordinal(), i);
			assert_eq!(MappingFormat::value_of(JStr::from(f.name())), f);
			assert_eq!(f.to_jstring(), f.name());
		}
	}

	#[test]
	fn value_of_miss_throws_iae() {
		// jshell: MappingFormat.valueOf("tiny_file")
		// -> java.lang.IllegalArgumentException: No enum constant net.fabricmc.mappingio.format.MappingFormat.tiny_file
		let err = java_try(|| Ok(MappingFormat::value_of(JStr::from("tiny_file")))).unwrap_err();
		assert_eq!(
			err.to_string(),
			"java.lang.IllegalArgumentException: No enum constant net.fabricmc.mappingio.format.MappingFormat.tiny_file"
		);
	}
}
