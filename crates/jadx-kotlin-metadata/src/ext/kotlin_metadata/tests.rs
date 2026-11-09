//! Tests of the kotlin-metadata-jvm subset against the real library.
//!
//! `testdata/*.txt` were produced by a small Java program running kotlin-metadata-jvm 2.3.10
//! (`KotlinClassMetadata.readLenient` / `readStrict`) on the `@Metadata` annotations jadx loads from
//! `oreo-a11y.apk` (`oreo_metadata.txt`, a subset covering every kind, data classes, companions,
//! local classes and default signatures) and on crafted malformed metadata (`error_cases.txt`).
//! Each block holds the annotation values (`\uXXXX`-escaped UTF-16, `\N` = absent) and the dump of
//! what the library decoded (or the exception and its cause). Set `KOTLIN_METADATA_FIXTURE` to a
//! file in the same format (e.g. the dump of a whole APK) to check it too. The generators are
//! `testdata/KmDump.java` and `testdata/gen_cases.py`.

use std::sync::Once;

use jadx_java::java::exceptions::{install_panic_hook, java_try};
use jadx_java::java::{JStr, JavaThrowable};

use super::*;

fn esc(s: Option<&JStr>) -> String {
	let Some(s) = s else {
		return "\\N".to_string();
	};
	let mut out = String::new();
	for c in s.units().iter() {
		if (0x20..0x7f).contains(&c) && c != b'\\' as u16 {
			out.push(c as u8 as char);
		} else {
			out.push_str(&format!("\\u{:04x}", c));
		}
	}
	out
}

fn unesc(s: &str) -> Option<JStr> {
	if s == "\\N" {
		return None;
	}
	let b = s.as_bytes();
	let mut units = Vec::new();
	let mut i = 0;
	while i < b.len() {
		if b[i] == b'\\' {
			units.push(u16::from_str_radix(&s[i + 2..i + 6], 16).unwrap());
			i += 6;
		} else {
			units.push(b[i] as u16);
			i += 1;
		}
	}
	Some(JStr::from_utf16(&units))
}

fn throwable_line(prefix: &str, t: &JavaThrowable) -> String {
	let msg = t.message.as_ref().map(|m| m.to_string()).unwrap_or_else(|| "null".to_string());
	format!("{}={}: {}\n", prefix, t.class.name, msg)
}

/// Same format as the Java dumper.
fn dump(m: &Metadata, strict: bool) -> String {
	let m = m.clone();
	let r = java_try(|| Ok(if strict { KotlinClassMetadata::read_strict(m) } else { KotlinClassMetadata::read_lenient(m) }));
	let mut sb = String::new();
	match r {
		Err(e) => {
			sb.push_str(&throwable_line("error", &e));
			if let Some(c) = &e.cause {
				sb.push_str(&throwable_line("cause", c));
			}
		}
		Ok(km) => {
			let kind = match &km {
				KotlinClassMetadata::Class(_) => "Class",
				KotlinClassMetadata::FileFacade => "FileFacade",
				KotlinClassMetadata::SyntheticClass => "SyntheticClass",
				KotlinClassMetadata::MultiFileClassFacade => "MultiFileClassFacade",
				KotlinClassMetadata::MultiFileClassPart => "MultiFileClassPart",
				KotlinClassMetadata::Unknown => "Unknown",
			};
			sb.push_str(&format!("kind={}\n", kind));
			if let KotlinClassMetadata::Class(c) = &km {
				let c = c.get_km_class();
				sb.push_str(&format!("name={}\n", esc(Some(c.get_name()))));
				sb.push_str(&format!("flags={}\n", c.flags));
				sb.push_str(&format!("isData={}\n", c.is_data()));
				sb.push_str(&format!("companion={}\n", esc(c.get_companion_object())));
				for f in c.get_functions() {
					let sig = f.get_signature().map(|s| s.to_jstring());
					sb.push_str(&format!("fun {} flags={} sig={} params=", esc(Some(f.get_name())), f.flags, esc(sig.as_ref())));
					for p in f.get_value_parameters() {
						sb.push_str(&format!("{}/{},", esc(Some(p.get_name())), p.flags));
					}
					sb.push('\n');
				}
				for p in c.get_properties() {
					let fs = p.get_field_signature().map(|s| s.to_jstring());
					sb.push_str(&format!("prop {} flags={} field={}\n", esc(Some(p.get_name())), p.flags, esc(fs.as_ref())));
				}
			}
		}
	}
	sb
}

struct Case {
	title: String,
	metadata: Metadata,
	lenient: String,
	strict: String,
}

fn parse_fixture(text: &str) -> Vec<Case> {
	let mut cases = Vec::new();
	let mut lines = text.lines();
	while let Some(line) = lines.next() {
		if line.is_empty() {
			continue;
		}
		assert!(line.starts_with("CLASS ") || line.starts_with("CASE "), "bad fixture line {:?}", line);
		let title = line.to_string();
		let (mut k, mut mv, mut xi, mut xs, mut pn): (Option<i32>, Option<Vec<i32>>, Option<i32>, Option<JStr>, Option<JStr>) =
			(None, None, None, None, None);
		let (mut d1, mut d2): (Option<Vec<JStr>>, Option<Vec<JStr>>) = (None, None);
		let (mut lenient, mut strict) = (String::new(), String::new());
		let mut section = 0;
		for line in lines.by_ref() {
			match line {
				"LENIENT" => section = 1,
				"STRICT" => section = 2,
				"END" => break,
				_ if section == 1 => {
					lenient.push_str(line);
					lenient.push('\n');
				}
				_ if section == 2 => {
					strict.push_str(line);
					strict.push('\n');
				}
				_ => {
					let (key, val) = line.split_once(' ').unwrap_or((line, ""));
					let int = |v: &str| if v == "\\N" { None } else { Some(v.parse::<i32>().unwrap()) };
					match key {
						"k" => k = int(val),
						"xi" => xi = int(val),
						"xs" => xs = unesc(val),
						"pn" => pn = unesc(val),
						"mv" => {
							mv = if val == "\\N" {
								None
							} else {
								let inner = val.trim_start_matches('[').trim_end_matches(']').trim();
								Some(if inner.is_empty() { vec![] } else { inner.split(',').map(|x| x.trim().parse().unwrap()).collect() })
							}
						}
						"d1" => d1.get_or_insert_with(Vec::new).push(unesc(val).unwrap()),
						"d2" => d2.get_or_insert_with(Vec::new).push(unesc(val).unwrap()),
						"d1empty" => d1 = Some(Vec::new()),
						"d2empty" => d2 = Some(Vec::new()),
						_ => panic!("bad fixture key {:?}", key),
					}
				}
			}
		}
		cases.push(Case { title, metadata: Metadata::new(k, mv, d1, d2, xs, pn, xi), lenient, strict });
	}
	cases
}

fn check_fixture(text: &str) -> usize {
	static HOOK: Once = Once::new();
	HOOK.call_once(install_panic_hook);
	let cases = parse_fixture(text);
	let mut failures = Vec::new();
	for case in &cases {
		let lenient = dump(&case.metadata, false);
		if lenient != case.lenient {
			failures.push(format!("{} (lenient)\n--- expected\n{}--- actual\n{}", case.title, case.lenient, lenient));
		}
		let strict = dump(&case.metadata, true);
		if strict != case.strict {
			failures.push(format!("{} (strict)\n--- expected\n{}--- actual\n{}", case.title, case.strict, strict));
		}
	}
	assert!(
		failures.is_empty(),
		"{} of {} cases differ; first:\n{}",
		failures.len(),
		cases.len() * 2,
		failures.iter().take(3).cloned().collect::<Vec<_>>().join("\n")
	);
	cases.len()
}

#[test]
fn oreo_apk_metadata_matches_kotlin_metadata_jvm() {
	let n = check_fixture(include_str!("testdata/oreo_metadata.txt"));
	assert!(n > 0);
}

#[test]
fn malformed_metadata_fails_like_kotlin_metadata_jvm() {
	let n = check_fixture(include_str!("testdata/error_cases.txt"));
	assert!(n > 0);
}

#[test]
fn external_fixture() {
	if let Ok(path) = std::env::var("KOTLIN_METADATA_FIXTURE") {
		let text = std::fs::read_to_string(&path).unwrap();
		let n = check_fixture(&text);
		eprintln!("{}: {} cases match", path, n);
	}
}

#[test]
fn metadata_defaults_and_signatures() {
	let m = Metadata::new(None, None, None, None, None, None, None);
	assert_eq!((m.kind, m.metadata_version.len(), m.data1.len(), m.data2.len(), m.extra_int), (1, 0, 0, 0, 0));
	assert!(m.extra_string.is_empty() && m.package_name.is_empty());
	let ms = JvmMethodSignature::new(JStr::from("equals"), JStr::from("(Ljava/lang/Object;)Z"));
	assert_eq!(ms.to_jstring(), "equals(Ljava/lang/Object;)Z");
	let fs = JvmFieldSignature::new(JStr::from("x"), JStr::from("I"));
	assert_eq!(fs.to_jstring(), "x:I");
}
