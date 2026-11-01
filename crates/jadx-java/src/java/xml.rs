//! `org.w3c.dom` + `javax.xml.parsers` subset (PORTING.md v2.3 "External libraries", "XML DOM"),
//! backed by roxmltree. Hand-written shared core.
//!
//! Semantics follow the JDK's built-in Xerces DOM as jadx uses it:
//! - Node names are the qualified names as written (`android:minSdkVersion`), recovered from the
//!   source text, for both namespace-aware and non-namespace-aware factories.
//! - Namespace declarations (`xmlns`, `xmlns:p`) are attributes, as in Xerces.
//! - `NamedNodeMap` holds attributes sorted by node name (`String.compareTo`), as Xerces'
//!   `NamedNodeMapImpl.findNamePoint` inserts them.
//! - Whitespace text nodes and comments are kept; entity references are expanded.
//! - A non-namespace-aware factory accepts unbound prefixes (Xerces does): the parser declares a
//!   synthetic namespace for each one and never exposes it.
//!
//! Known differences from Xerces (DIVERGENCES.md "XML parse errors"): error messages come from
//! roxmltree; CDATA sections are merged into text nodes (no `CDATA_SECTION_NODE`); no
//! `EntityReference` nodes (Xerces' default `create-entity-ref-nodes`); the `DocumentType` node
//! carries only its name; only UTF-8, UTF-16 (BOM or `<?` sniffing),
//! ISO-8859-1 and US-ASCII encodings; external entities are never fetched (an unknown entity is a
//! parse error).

pub mod dom {
	use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};

	use crate::java::exceptions::{JResult, JavaThrowable, ThrowableClass, EXCEPTION};
	use crate::java::io::InputStream;
	use crate::java::jstr::{JStr, JStrBuilder};

	/// `org.xml.sax.SAXException` (checked).
	pub static SAX_EXCEPTION: ThrowableClass = ThrowableClass { name: "org.xml.sax.SAXException", parent: Some(&EXCEPTION) };
	/// `org.xml.sax.SAXParseException` (checked): every parse / decoding error.
	pub static SAX_PARSE_EXCEPTION: ThrowableClass =
		ThrowableClass { name: "org.xml.sax.SAXParseException", parent: Some(&SAX_EXCEPTION) };
	/// `javax.xml.parsers.ParserConfigurationException` (checked).
	pub static PARSER_CONFIGURATION_EXCEPTION: ThrowableClass =
		ThrowableClass { name: "javax.xml.parsers.ParserConfigurationException", parent: Some(&EXCEPTION) };

	/// URI given to unbound prefixes in non-namespace-aware mode; never visible through the API.
	const UNBOUND_NS: &str = "urn:jadx-rs:unbound-prefix:";

	/// Features the JDK's Xerces `DocumentBuilderFactory` recognizes and jadx sets.
	const KNOWN_FEATURES: &[&str] = &[
		"http://javax.xml.XMLConstants/feature/secure-processing",
		"http://apache.org/xml/features/disallow-doctype-decl",
		"http://apache.org/xml/features/nonvalidating/load-external-dtd",
		"http://xml.org/sax/features/external-general-entities",
		"http://xml.org/sax/features/external-parameter-entities",
		"http://apache.org/xml/features/dom/create-entity-ref-nodes",
		"http://xml.org/sax/features/namespaces",
		"http://xml.org/sax/features/validation",
	];
	const DISALLOW_DOCTYPE_DECL: &str = "http://apache.org/xml/features/disallow-doctype-decl";

	// -----------------------------------------------------------------------------------------
	// DocumentBuilderFactory / DocumentBuilder
	// -----------------------------------------------------------------------------------------

	/// `javax.xml.parsers.DocumentBuilderFactory`. Flags are recorded; only
	/// `disallow-doctype-decl` and `namespaceAware` change parsing. The secure features
	/// (no external DTD / entities, no XInclude, no entity-ref nodes) are what this parser
	/// always does, so setting them keeps the behavior Java gets.
	#[derive(Debug, Clone, Default)]
	pub struct DocumentBuilderFactory {
		namespace_aware: bool,
		x_include_aware: bool,
		expand_entity_references: bool,
		features: Vec<(&'static str, bool)>,
	}

	impl DocumentBuilderFactory {
		/// `DocumentBuilderFactory.newInstance()`.
		pub fn new_instance() -> DocumentBuilderFactory {
			DocumentBuilderFactory { namespace_aware: false, x_include_aware: false, expand_entity_references: true, features: Vec::new() }
		}

		/// `setFeature(String name, boolean value) throws ParserConfigurationException`:
		/// an unrecognized feature fails as in Xerces.
		pub fn set_feature(&mut self, name: &str, value: bool) -> JResult<()> {
			let Some(known) = KNOWN_FEATURES.iter().find(|f| **f == name) else {
				return Err(JavaThrowable::new(
					&PARSER_CONFIGURATION_EXCEPTION,
					format!("Feature '{}' is not recognized.", name).as_str(),
				));
			};
			self.features.retain(|(f, _)| *f != *known);
			self.features.push((known, value));
			Ok(())
		}

		/// `getFeature(String name)`.
		pub fn get_feature(&self, name: &str) -> JResult<bool> {
			if !KNOWN_FEATURES.contains(&name) {
				return Err(JavaThrowable::new(
					&PARSER_CONFIGURATION_EXCEPTION,
					format!("Feature '{}' is not recognized.", name).as_str(),
				));
			}
			Ok(self.features.iter().find(|(f, _)| *f == name).is_some_and(|(_, v)| *v))
		}

		pub fn set_namespace_aware(&mut self, aware: bool) {
			self.namespace_aware = aware;
		}

		pub fn is_namespace_aware(&self) -> bool {
			self.namespace_aware
		}

		pub fn set_x_include_aware(&mut self, state: bool) {
			self.x_include_aware = state;
		}

		pub fn set_expand_entity_references(&mut self, expand: bool) {
			self.expand_entity_references = expand;
		}

		/// `newDocumentBuilder() throws ParserConfigurationException`.
		pub fn new_document_builder(&self) -> JResult<DocumentBuilder> {
			let disallow_doctype = self.features.iter().any(|(f, v)| *f == DISALLOW_DOCTYPE_DECL && *v);
			Ok(DocumentBuilder { namespace_aware: self.namespace_aware, allow_dtd: !disallow_doctype })
		}
	}

	/// `javax.xml.parsers.DocumentBuilder`.
	#[derive(Debug, Clone)]
	pub struct DocumentBuilder {
		namespace_aware: bool,
		allow_dtd: bool,
	}

	impl DocumentBuilder {
		/// `parse(InputStream is) throws SAXException, IOException`: reads the whole stream
		/// (an `IOException` from it propagates), sniffs the encoding and builds the DOM.
		pub fn parse(&self, is: &mut dyn InputStream) -> JResult<Document> {
			let bytes: Vec<u8> = is.read_all_bytes()?.into_iter().map(|b| b as u8).collect();
			let text = decode(&bytes).map_err(|m| JavaThrowable::new(&SAX_PARSE_EXCEPTION, m.as_str()))?;
			self.parse_str(text)
		}

		fn parse_str(&self, mut src: String) -> JResult<Document> {
			let opts = roxmltree::ParsingOptions { allow_dtd: self.allow_dtd, ..roxmltree::ParsingOptions::default() };
			loop {
				let err = match roxmltree::Document::parse_with_options(&src, opts) {
					Ok(doc) => return Ok(Document { node: Node { doc: Arc::new(RwLock::new(build(&doc))), id: 0 } }),
					Err(e) => e,
				};
				match err {
					roxmltree::Error::UnknownNamespace(prefix, pos) if !self.namespace_aware => {
						// Xerces without namespaces accepts `p:x` with `p` unbound: bind `p` to a
						// synthetic URI on the start tag that uses it and parse again.
						let off = byte_offset(&src, pos);
						let Some(tag_start) = src[..off].rfind('<') else {
							return Err(sax_error(&roxmltree::Error::UnknownNamespace(prefix, pos)));
						};
						let name_end = tag_start + 1 + scan_name(&src[tag_start + 1..]).len();
						src.insert_str(name_end, &format!(" xmlns:{}=\"{}{}\"", prefix, UNBOUND_NS, prefix));
					}
					e => return Err(sax_error(&e)),
				}
			}
		}
	}

	fn sax_error(e: &roxmltree::Error) -> JavaThrowable {
		JavaThrowable::new(&SAX_PARSE_EXCEPTION, e.to_string().as_str())
	}

	/// Byte offset of a roxmltree `TextPos` (1-based row; column in chars since the last `\n`).
	fn byte_offset(src: &str, pos: roxmltree::TextPos) -> usize {
		let mut line_start = 0usize;
		for _ in 1..pos.row {
			match src[line_start..].find('\n') {
				Some(i) => line_start += i + 1,
				None => break,
			}
		}
		let line = &src[line_start..];
		let col_off = line.char_indices().nth(pos.col.saturating_sub(1) as usize).map_or(line.len(), |(i, _)| i);
		line_start + col_off
	}

	/// Encoding detection as Xerces' `XMLEntityManager` does for the encodings supported here.
	fn decode(bytes: &[u8]) -> Result<String, String> {
		fn utf16(b: &[u8], be: bool) -> Result<String, String> {
			let units: Vec<u16> = b
				.chunks(2)
				.map(|c| {
					let (hi, lo) = if c.len() == 2 { if be { (c[0], c[1]) } else { (c[1], c[0]) } } else { (0, c[0]) };
					u16::from_be_bytes([hi, lo])
				})
				.collect();
			String::from_utf16(&units).map_err(|_| "Invalid UTF-16 sequence.".to_string())
		}
		fn utf8(b: &[u8]) -> Result<String, String> {
			String::from_utf8(b.to_vec()).map_err(|e| {
				let len = e.utf8_error().error_len().unwrap_or(1);
				format!("Invalid byte 1 of {}-byte UTF-8 sequence.", len)
			})
		}
		match bytes {
			[0xEF, 0xBB, 0xBF, rest @ ..] => return utf8(rest),
			[0xFE, 0xFF, rest @ ..] => return utf16(rest, true),
			[0xFF, 0xFE, rest @ ..] => return utf16(rest, false),
			[0x00, 0x3C, 0x00, 0x3F, ..] => return utf16(bytes, true),
			[0x3C, 0x00, 0x3F, 0x00, ..] => return utf16(bytes, false),
			_ => {}
		}
		let enc = declared_encoding(bytes).map(|e| e.to_ascii_uppercase());
		match enc.as_deref() {
			None | Some("UTF-8") | Some("UTF8") => utf8(bytes),
			Some("ISO-8859-1") | Some("ISO8859-1") | Some("ISO8859_1") | Some("LATIN1") | Some("ISO-LATIN-1") | Some("L1") => {
				Ok(bytes.iter().map(|&b| b as char).collect())
			}
			Some("US-ASCII") | Some("ASCII") => {
				if let Some(b) = bytes.iter().find(|b| **b >= 0x80) {
					return Err(format!("Invalid byte {:#x} of US-ASCII sequence.", b));
				}
				Ok(bytes.iter().map(|&b| b as char).collect())
			}
			Some(e) => Err(format!("Invalid encoding name \"{}\".", e)),
		}
	}

	/// `encoding="..."` of a leading `<?xml ...?>` declaration (ASCII-compatible input only).
	fn declared_encoding(bytes: &[u8]) -> Option<String> {
		if !bytes.starts_with(b"<?xml") {
			return None;
		}
		let end = bytes.windows(2).position(|w| w == b"?>")?;
		let decl = std::str::from_utf8(&bytes[..end]).ok()?;
		let i = decl.find("encoding")?;
		let rest = decl[i + "encoding".len()..].trim_start().strip_prefix('=')?.trim_start();
		let q = rest.chars().next()?;
		if q != '"' && q != '\'' {
			return None;
		}
		let rest = &rest[1..];
		Some(rest[..rest.find(q)?].to_string())
	}

	/// XML name starting at `s`: up to whitespace, `/`, `>` or `=`.
	fn scan_name(s: &str) -> &str {
		let end = s.find(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>' || c == '=').unwrap_or(s.len());
		&s[..end]
	}

	/// Attribute names of the start tag at `text[start..]` (`start` at `<`), in source order.
	fn start_tag_attr_names(text: &str, start: usize) -> Vec<&str> {
		let mut names = Vec::new();
		let b = text.as_bytes();
		let mut i = start + 1 + scan_name(&text[start + 1..]).len();
		loop {
			while i < b.len() && b[i].is_ascii_whitespace() {
				i += 1;
			}
			if i >= b.len() || b[i] == b'/' || b[i] == b'>' {
				return names;
			}
			let name = scan_name(&text[i..]);
			if name.is_empty() {
				return names;
			}
			names.push(name);
			i += name.len();
			while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b'=') {
				i += 1;
			}
			if i >= b.len() {
				return names;
			}
			let q = b[i];
			match text[i + 1..].find(q as char) {
				Some(j) => i = i + 1 + j + 1,
				None => return names,
			}
		}
	}

	fn qname_of_element(node: &roxmltree::Node<'_, '_>) -> String {
		let text = node.document().input_text();
		let r = node.range();
		if text.as_bytes().get(r.start) == Some(&b'<') {
			let n = scan_name(&text[r.start + 1..]);
			if !n.is_empty() {
				return n.to_string();
			}
		}
		let tag = node.tag_name();
		match tag.namespace().and_then(|ns| node.lookup_prefix(ns)) {
			Some(p) if !p.is_empty() => format!("{}:{}", p, tag.name()),
			_ => tag.name().to_string(),
		}
	}

	/// Position and name of a `<!DOCTYPE name ...>` in the prolog (before `root_start`), skipping
	/// comments and PIs.
	fn doctype_pos(text: &str, root_start: usize) -> Option<(usize, &str)> {
		let prolog = &text[..root_start];
		let mut i = 0;
		while let Some(j) = prolog[i..].find('<') {
			let at = i + j;
			let rest = &prolog[at..];
			if rest.starts_with("<!--") {
				i = at + 4 + rest[4..].find("-->")? + 3;
			} else if rest.starts_with("<?") {
				i = at + 2 + rest[2..].find("?>")? + 2;
			} else if let Some(d) = rest.strip_prefix("<!DOCTYPE") {
				let name = scan_name(d.trim_start());
				return Some((at, name.trim_end_matches('[')));
			} else {
				i = at + 1;
			}
		}
		None
	}

	// -----------------------------------------------------------------------------------------
	// Arena
	// -----------------------------------------------------------------------------------------

	#[derive(Debug)]
	struct NodeData {
		node_type: i16,
		name: JStr,
		value: Option<JStr>,
		parent: Option<usize>,
		children: Vec<usize>,
		attrs: Vec<usize>,
	}

	type Arena = Arc<RwLock<Vec<NodeData>>>;

	fn new_node(nodes: &mut Vec<NodeData>, node_type: i16, name: JStr, value: Option<JStr>, parent: Option<usize>) -> usize {
		nodes.push(NodeData { node_type, name, value, parent, children: Vec::new(), attrs: Vec::new() });
		nodes.len() - 1
	}

	fn build(doc: &roxmltree::Document<'_>) -> Vec<NodeData> {
		let mut nodes = Vec::new();
		new_node(&mut nodes, Node::DOCUMENT_NODE, JStr::from("#document"), None, None);
		let text = doc.input_text();
		// Xerces adds a DocumentType node (name = root name as declared) before the root element.
		let doctype = doctype_pos(text, doc.root_element().range().start);
		let mut stack: Vec<(roxmltree::Node<'_, '_>, usize)> = doc.root().children().rev().map(|c| (c, 0usize)).collect();
		let mut doctype = doctype;
		while let Some((n, parent)) = stack.pop() {
			if parent == 0 {
				if let Some((pos, name)) = doctype {
					if pos < n.range().start {
						let id = new_node(&mut nodes, Node::DOCUMENT_TYPE_NODE, JStr::from(name), None, Some(0));
						nodes[0].children.push(id);
						doctype = None;
					}
				}
			}
			let id = match n.node_type() {
				roxmltree::NodeType::Element => {
					let id = new_node(&mut nodes, Node::ELEMENT_NODE, JStr::from(qname_of_element(&n).as_str()), None, Some(parent));
					let mut attrs: Vec<(JStr, JStr)> = Vec::new();
					let r = n.range();
					if text.as_bytes().get(r.start) == Some(&b'<') {
						for qn in start_tag_attr_names(text, r.start) {
							let prefix = if qn == "xmlns" {
								None
							} else if let Some(p) = qn.strip_prefix("xmlns:") {
								Some(p)
							} else {
								continue;
							};
							let uri = n.lookup_namespace_uri(prefix).unwrap_or("");
							if uri.starts_with(UNBOUND_NS) {
								continue;
							}
							attrs.push((JStr::from(qn), JStr::from(uri)));
						}
					}
					for a in n.attributes() {
						let qn = text.get(a.range_qname()).map(str::to_string).unwrap_or_else(|| {
							match a.namespace().and_then(|ns| n.lookup_prefix(ns)) {
								Some(p) if !p.is_empty() => format!("{}:{}", p, a.name()),
								_ => a.name().to_string(),
							}
						});
						attrs.push((JStr::from(qn.as_str()), JStr::from(a.value())));
					}
					attrs.sort_by(|x, y| x.0.java_cmp(&y.0));
					for (name, value) in attrs {
						let aid = new_node(&mut nodes, Node::ATTRIBUTE_NODE, name, Some(value), None);
						nodes[id].attrs.push(aid);
					}
					stack.extend(n.children().rev().map(|c| (c, id)));
					id
				}
				roxmltree::NodeType::Text => {
					new_node(&mut nodes, Node::TEXT_NODE, JStr::from("#text"), Some(JStr::from(n.text().unwrap_or(""))), Some(parent))
				}
				roxmltree::NodeType::Comment => new_node(
					&mut nodes,
					Node::COMMENT_NODE,
					JStr::from("#comment"),
					Some(JStr::from(n.text().unwrap_or(""))),
					Some(parent),
				),
				roxmltree::NodeType::PI => {
					let pi = n.pi().expect("PI node");
					new_node(
						&mut nodes,
						Node::PROCESSING_INSTRUCTION_NODE,
						JStr::from(pi.target),
						Some(JStr::from(pi.value.unwrap_or(""))),
						Some(parent),
					)
				}
				roxmltree::NodeType::Root => continue,
			};
			nodes[parent].children.push(id);
		}
		nodes
	}

	// -----------------------------------------------------------------------------------------
	// Node / Element / Document
	// -----------------------------------------------------------------------------------------

	/// `org.w3c.dom.Node`: a handle (document arena + node index). `==` is Java `==` (same node).
	#[derive(Clone)]
	pub struct Node {
		doc: Arena,
		id: usize,
	}

	impl PartialEq for Node {
		fn eq(&self, other: &Node) -> bool {
			Arc::ptr_eq(&self.doc, &other.doc) && self.id == other.id
		}
	}
	impl Eq for Node {}

	impl std::fmt::Debug for Node {
		fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
			write!(f, "Node({}, {})", self.get_node_type(), self.get_node_name())
		}
	}

	impl Node {
		pub const ELEMENT_NODE: i16 = 1;
		pub const ATTRIBUTE_NODE: i16 = 2;
		pub const TEXT_NODE: i16 = 3;
		pub const CDATA_SECTION_NODE: i16 = 4;
		pub const ENTITY_REFERENCE_NODE: i16 = 5;
		pub const ENTITY_NODE: i16 = 6;
		pub const PROCESSING_INSTRUCTION_NODE: i16 = 7;
		pub const COMMENT_NODE: i16 = 8;
		pub const DOCUMENT_NODE: i16 = 9;
		pub const DOCUMENT_TYPE_NODE: i16 = 10;
		pub const DOCUMENT_FRAGMENT_NODE: i16 = 11;
		pub const NOTATION_NODE: i16 = 12;

		fn r(&self) -> RwLockReadGuard<'_, Vec<NodeData>> {
			self.doc.read().expect("DOM lock poisoned")
		}

		fn w(&self) -> RwLockWriteGuard<'_, Vec<NodeData>> {
			self.doc.write().expect("DOM lock poisoned")
		}

		fn at(&self, id: usize) -> Node {
			Node { doc: Arc::clone(&self.doc), id }
		}

		pub fn get_node_type(&self) -> i16 {
			self.r()[self.id].node_type
		}

		/// `getNodeName()`: qualified name for elements/attributes, `#text`, `#comment`,
		/// `#document`, PI target.
		pub fn get_node_name(&self) -> JStr {
			self.r()[self.id].name.clone()
		}

		/// `getNodeValue()`: `null` for elements and the document.
		pub fn get_node_value(&self) -> Option<JStr> {
			self.r()[self.id].value.clone()
		}

		/// `getTextContent()`: `null` for the document; for an element the concatenated text of
		/// its descendants without comments and PIs; else the node value.
		pub fn get_text_content(&self) -> Option<JStr> {
			let nodes = self.r();
			match nodes[self.id].node_type {
				Node::DOCUMENT_NODE | Node::DOCUMENT_TYPE_NODE | Node::NOTATION_NODE => None,
				Node::ELEMENT_NODE | Node::ENTITY_NODE | Node::ENTITY_REFERENCE_NODE | Node::DOCUMENT_FRAGMENT_NODE => {
					let mut sb = JStrBuilder::new();
					append_text_content(&nodes, self.id, &mut sb);
					Some(sb.build())
				}
				_ => nodes[self.id].value.clone(),
			}
		}

		pub fn has_child_nodes(&self) -> bool {
			!self.r()[self.id].children.is_empty()
		}

		/// `getChildNodes()`: live list.
		pub fn get_child_nodes(&self) -> NodeList {
			NodeList { doc: Arc::clone(&self.doc), src: ListSource::Children(self.id) }
		}

		pub fn get_parent_node(&self) -> Option<Node> {
			self.r()[self.id].parent.map(|p| self.at(p))
		}

		pub fn get_first_child(&self) -> Option<Node> {
			self.r()[self.id].children.first().map(|&c| self.at(c))
		}

		pub fn get_last_child(&self) -> Option<Node> {
			self.r()[self.id].children.last().map(|&c| self.at(c))
		}

		fn sibling(&self, delta: isize) -> Option<Node> {
			let nodes = self.r();
			let p = nodes[self.id].parent?;
			let siblings = &nodes[p].children;
			let i = siblings.iter().position(|&c| c == self.id)? as isize + delta;
			if i < 0 {
				return None;
			}
			siblings.get(i as usize).map(|&c| self.at(c))
		}

		pub fn get_next_sibling(&self) -> Option<Node> {
			self.sibling(1)
		}

		pub fn get_previous_sibling(&self) -> Option<Node> {
			self.sibling(-1)
		}

		pub fn has_attributes(&self) -> bool {
			!self.r()[self.id].attrs.is_empty()
		}

		/// `getAttributes()`: non-null (possibly empty) for elements, `null` otherwise.
		pub fn get_attributes(&self) -> Option<NamedNodeMap> {
			if self.get_node_type() == Node::ELEMENT_NODE {
				Some(NamedNodeMap { doc: Arc::clone(&self.doc), owner: self.id })
			} else {
				None
			}
		}

		/// `(Element) node`: `None` if this is not an element.
		pub fn into_element(self) -> Option<Element> {
			if self.get_node_type() == Node::ELEMENT_NODE { Some(Element { node: self }) } else { None }
		}

		/// `normalize()`: merges adjacent text nodes and removes empty ones, in the whole subtree.
		pub fn normalize(&self) {
			let mut nodes = self.w();
			normalize_rec(&mut nodes, self.id);
		}

		/// `isSameNode(Node other)`.
		pub fn is_same_node(&self, other: &Node) -> bool {
			self == other
		}
	}

	fn append_text_content(nodes: &[NodeData], id: usize, sb: &mut JStrBuilder) {
		for &c in &nodes[id].children {
			match nodes[c].node_type {
				Node::COMMENT_NODE | Node::PROCESSING_INSTRUCTION_NODE => {}
				Node::ELEMENT_NODE | Node::ENTITY_REFERENCE_NODE => append_text_content(nodes, c, sb),
				_ => {
					if let Some(v) = &nodes[c].value {
						sb.append(v);
					}
				}
			}
		}
	}

	/// Xerces `ParentNode.normalize` (text merge; empty text removed; recurse into elements).
	fn normalize_rec(nodes: &mut [NodeData], id: usize) {
		let mut i = 0;
		while i < nodes[id].children.len() {
			let kid = nodes[id].children[i];
			if nodes[kid].node_type == Node::TEXT_NODE {
				while i + 1 < nodes[id].children.len() {
					let next = nodes[id].children[i + 1];
					if nodes[next].node_type != Node::TEXT_NODE {
						break;
					}
					let data = nodes[next].value.clone().unwrap_or_default();
					let merged = nodes[kid].value.clone().unwrap_or_default().concat(&data);
					nodes[kid].value = Some(merged);
					nodes[id].children.remove(i + 1);
					nodes[next].parent = None;
				}
				if nodes[kid].value.as_ref().is_none_or(|v| v.is_empty()) {
					nodes[id].children.remove(i);
					nodes[kid].parent = None;
					continue;
				}
			} else if nodes[kid].node_type == Node::ELEMENT_NODE {
				normalize_rec(nodes, kid);
			}
			i += 1;
		}
	}

	fn descendant_elements_by_tag_name(nodes: &[NodeData], root: usize, name: &JStr, out: &mut Vec<usize>) {
		let all = name.as_utf16() == [b'*' as u16];
		// preorder, document order
		let mut stack: Vec<usize> = nodes[root].children.iter().rev().copied().collect();
		while let Some(n) = stack.pop() {
			if nodes[n].node_type == Node::ELEMENT_NODE {
				if all || nodes[n].name == *name {
					out.push(n);
				}
				stack.extend(nodes[n].children.iter().rev().copied());
			}
		}
	}

	/// `org.w3c.dom.Element`. Derefs to `Node`.
	#[derive(Clone, PartialEq, Eq, Debug)]
	pub struct Element {
		node: Node,
	}

	impl std::ops::Deref for Element {
		type Target = Node;
		fn deref(&self) -> &Node {
			&self.node
		}
	}

	impl Element {
		/// `getTagName()`.
		pub fn get_tag_name(&self) -> JStr {
			self.get_node_name()
		}

		/// `getAttribute(String name)`: `""` when absent.
		pub fn get_attribute(&self, name: &JStr) -> JStr {
			self.find_attr(name).and_then(|a| a.get_node_value()).unwrap_or_default()
		}

		pub fn has_attribute(&self, name: &JStr) -> bool {
			self.find_attr(name).is_some()
		}

		/// `getAttributeNode(String name)`.
		pub fn get_attribute_node(&self, name: &JStr) -> Option<Node> {
			self.find_attr(name)
		}

		fn find_attr(&self, name: &JStr) -> Option<Node> {
			let nodes = self.r();
			nodes[self.id].attrs.iter().find(|&&a| nodes[a].name == *name).map(|&a| self.at(a))
		}

		/// `getElementsByTagName(String name)`: descendants (not this element) in document
		/// order; `"*"` matches all.
		pub fn get_elements_by_tag_name(&self, name: &JStr) -> NodeList {
			let mut ids = Vec::new();
			descendant_elements_by_tag_name(&self.r(), self.id, name, &mut ids);
			NodeList { doc: Arc::clone(&self.doc), src: ListSource::Fixed(ids) }
		}

		pub fn into_node(self) -> Node {
			self.node
		}
	}

	/// `org.w3c.dom.Document`. Derefs to `Node`.
	#[derive(Clone, PartialEq, Eq, Debug)]
	pub struct Document {
		node: Node,
	}

	impl std::ops::Deref for Document {
		type Target = Node;
		fn deref(&self) -> &Node {
			&self.node
		}
	}

	impl Document {
		/// `getDocumentElement()` (a parsed document always has one).
		pub fn get_document_element(&self) -> Element {
			let nodes = self.r();
			let id = nodes[0].children.iter().copied().find(|&c| nodes[c].node_type == Node::ELEMENT_NODE).expect("document element");
			Element { node: self.at(id) }
		}

		/// `getElementsByTagName(String name)`: all elements in document order.
		pub fn get_elements_by_tag_name(&self, name: &JStr) -> NodeList {
			let mut ids = Vec::new();
			descendant_elements_by_tag_name(&self.r(), 0, name, &mut ids);
			NodeList { doc: Arc::clone(&self.doc), src: ListSource::Fixed(ids) }
		}

		pub fn into_node(self) -> Node {
			self.node
		}
	}

	// -----------------------------------------------------------------------------------------
	// NodeList / NamedNodeMap
	// -----------------------------------------------------------------------------------------

	#[derive(Clone, Debug)]
	enum ListSource {
		Children(usize),
		Fixed(Vec<usize>),
	}

	/// `org.w3c.dom.NodeList`. `getChildNodes()` lists are live; `getElementsByTagName` lists
	/// are snapshots (Xerces' are live, but jadx never mutates the tree while holding one).
	#[derive(Clone)]
	pub struct NodeList {
		doc: Arena,
		src: ListSource,
	}

	impl NodeList {
		pub fn get_length(&self) -> i32 {
			match &self.src {
				ListSource::Children(p) => self.doc.read().expect("DOM lock poisoned")[*p].children.len() as i32,
				ListSource::Fixed(ids) => ids.len() as i32,
			}
		}

		/// `item(int index)`: `null` when `index >= getLength()`. A negative index is `null` for
		/// child lists (`ParentNode.item`) and an `IndexOutOfBoundsException` for
		/// `getElementsByTagName` lists (`DeepNodeListImpl.item`), as in the JDK.
		pub fn item(&self, index: i32) -> Option<Node> {
			let id = match &self.src {
				ListSource::Children(p) => {
					if index < 0 {
						return None;
					}
					*self.doc.read().expect("DOM lock poisoned")[*p].children.get(index as usize)?
				}
				ListSource::Fixed(ids) => {
					if index < 0 {
						panic!("IndexOutOfBoundsException: Index {} out of bounds for length {}", index, ids.len());
					}
					*ids.get(index as usize)?
				}
			};
			Some(Node { doc: Arc::clone(&self.doc), id })
		}
	}

	/// `org.w3c.dom.NamedNodeMap` of an element's attributes, sorted by node name.
	#[derive(Clone)]
	pub struct NamedNodeMap {
		doc: Arena,
		owner: usize,
	}

	impl NamedNodeMap {
		pub fn get_length(&self) -> i32 {
			self.doc.read().expect("DOM lock poisoned")[self.owner].attrs.len() as i32
		}

		/// `item(int index)`: `null` when `index >= getLength()`; a negative index is an
		/// `IndexOutOfBoundsException` (`NamedNodeMapImpl.item` -> `ArrayList.get`), as in the JDK.
		pub fn item(&self, index: i32) -> Option<Node> {
			let nodes = self.doc.read().expect("DOM lock poisoned");
			let attrs = &nodes[self.owner].attrs;
			if index < 0 {
				panic!("IndexOutOfBoundsException: Index {} out of bounds for length {}", index, attrs.len());
			}
			let id = *attrs.get(index as usize)?;
			Some(Node { doc: Arc::clone(&self.doc), id })
		}

		/// `getNamedItem(String name)`: by node name, `null` when absent.
		pub fn get_named_item(&self, name: &JStr) -> Option<Node> {
			let nodes = self.doc.read().expect("DOM lock poisoned");
			let id = *nodes[self.owner].attrs.iter().find(|&&a| nodes[a].name == *name)?;
			Some(Node { doc: Arc::clone(&self.doc), id })
		}
	}

	#[cfg(test)]
	mod tests {
		use super::*;
		use crate::java::io::ByteArrayInputStream;

		fn parse_with(f: &DocumentBuilderFactory, s: &[u8]) -> JResult<Document> {
			let mut is = ByteArrayInputStream::new(s.iter().map(|&b| b as i8).collect());
			f.new_document_builder()?.parse(&mut is)
		}

		fn parse(s: &str) -> Document {
			parse_with(&DocumentBuilderFactory::new_instance(), s.as_bytes()).unwrap()
		}

		fn j(s: &str) -> JStr {
			JStr::from(s)
		}

		fn names(l: &NodeList) -> Vec<String> {
			(0..l.get_length()).map(|i| l.item(i).unwrap().get_node_name().to_string_lossy()).collect()
		}

		// Expectations checked against JDK 25 (built-in Xerces, DocumentBuilderFactory defaults).
		#[test]
		fn manifest_like() {
			let doc = parse(
				"<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!-- c -->\n<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\" package=\"a.b\" android:versionCode=\"3\">\n  <uses-sdk android:minSdkVersion=\"21\"/>\n  <application android:label=\"@string/app\"><activity android:name=\".Main\"><intent-filter><action android:name=\"android.intent.action.MAIN\"/></intent-filter></activity></application>\n</manifest>",
			);
			// Document children: comment + element (no text outside the root).
			assert_eq!(names(&doc.get_child_nodes()), vec!["#comment", "manifest"]);
			let m = doc.get_elements_by_tag_name(&j("manifest")).item(0).unwrap().into_element().unwrap();
			assert_eq!(m.get_attribute(&j("android:versionCode")).to_string_lossy(), "3");
			assert_eq!(m.get_attribute(&j("versionCode")).to_string_lossy(), "");
			assert!(!m.has_attribute(&j("missing")));
			// xmlns is an attribute; attributes sorted by name.
			let attrs = m.get_attributes().unwrap();
			let an: Vec<String> = (0..attrs.get_length()).map(|i| attrs.item(i).unwrap().get_node_name().to_string_lossy()).collect();
			assert_eq!(an, vec!["android:versionCode", "package", "xmlns:android"]);
			assert_eq!(
				attrs.get_named_item(&j("xmlns:android")).unwrap().get_node_value().unwrap().to_string_lossy(),
				"http://schemas.android.com/apk/res/android"
			);
			assert!(attrs.item(3).is_none());
			assert!(m.get_child_nodes().item(-1).is_none());
			let r = std::panic::catch_unwind(|| attrs.item(-1));
			assert!(r.is_err());
			// whitespace text nodes are children
			assert_eq!(names(&m.get_child_nodes()), vec!["#text", "uses-sdk", "#text", "application", "#text"]);
			assert_eq!(m.get_child_nodes().item(0).unwrap().get_node_type(), Node::TEXT_NODE);
			assert_eq!(m.get_node_value(), None);
			let act = m.get_elements_by_tag_name(&j("activity"));
			assert_eq!(act.get_length(), 1);
			let a = act.item(0).unwrap().into_element().unwrap();
			assert_eq!(names(&a.get_elements_by_tag_name(&j("action"))), vec!["action"]);
			assert_eq!(names(&doc.get_elements_by_tag_name(&j("*"))).len(), 6);
			assert!(doc.get_text_content().is_none());
			assert!(doc.get_attributes().is_none());
			assert_eq!(doc.get_node_name().to_string_lossy(), "#document");
			assert_eq!(doc.get_document_element(), m);
		}

		#[test]
		fn text_content_and_normalize() {
			let doc = parse("<resources><string name=\"app\">My &amp; <![CDATA[<App>]]><!--x--><b>!</b></string></resources>");
			let s = doc.get_elements_by_tag_name(&j("string")).item(0).unwrap();
			assert_eq!(s.get_text_content().unwrap().to_string_lossy(), "My & <App>!");
			assert_eq!(s.get_attributes().unwrap().get_named_item(&j("name")).unwrap().get_node_value().unwrap().to_string_lossy(), "app");
			doc.get_document_element().normalize();
			assert_eq!(s.get_text_content().unwrap().to_string_lossy(), "My & <App>!");
		}

		#[test]
		fn unbound_prefix_non_ns_aware() {
			let doc = parse("<a><b x:y=\"1\"/><x:c/></a>");
			let b = doc.get_elements_by_tag_name(&j("b")).item(0).unwrap().into_element().unwrap();
			assert_eq!(b.get_attribute(&j("x:y")).to_string_lossy(), "1");
			assert_eq!(b.get_attributes().unwrap().get_length(), 1);
			assert_eq!(doc.get_elements_by_tag_name(&j("x:c")).get_length(), 1);
			// namespace-aware: unbound prefix is a parse error
			let mut f = DocumentBuilderFactory::new_instance();
			f.set_namespace_aware(true);
			let e = parse_with(&f, b"<a><b x:y=\"1\"/></a>").unwrap_err();
			assert!(e.is_instance_of(&SAX_PARSE_EXCEPTION));
			assert!(e.is_instance_of(&SAX_EXCEPTION));
		}

		#[test]
		fn secure_factory_rejects_doctype() {
			let mut f = DocumentBuilderFactory::new_instance();
			f.set_feature("http://apache.org/xml/features/disallow-doctype-decl", true).unwrap();
			f.set_feature("http://apache.org/xml/features/nonvalidating/load-external-dtd", false).unwrap();
			f.set_feature("http://xml.org/sax/features/external-general-entities", false).unwrap();
			f.set_feature("http://xml.org/sax/features/external-parameter-entities", false).unwrap();
			f.set_feature("http://apache.org/xml/features/dom/create-entity-ref-nodes", false).unwrap();
			f.set_x_include_aware(false);
			f.set_expand_entity_references(false);
			let src = b"<!DOCTYPE svg [<!ENTITY e \"v\">]><svg>&e;</svg>";
			assert!(parse_with(&f, src).unwrap_err().is_instance_of(&SAX_PARSE_EXCEPTION));
			let doc = parse_with(&DocumentBuilderFactory::new_instance(), src).unwrap();
			assert_eq!(doc.get_document_element().get_node_name().to_string_lossy(), "svg");
			assert_eq!(doc.get_document_element().get_text_content().unwrap().to_string_lossy(), "v");
			assert_eq!(names(&doc.get_child_nodes()), vec!["svg", "svg"]);
			assert_eq!(doc.get_child_nodes().item(0).unwrap().get_node_type(), Node::DOCUMENT_TYPE_NODE);
			assert!(f.set_feature("http://example.com/unknown", true).unwrap_err().is_instance_of(&PARSER_CONFIGURATION_EXCEPTION));
			assert!(parse_with(&f, b"not xml").is_err());
		}

		#[test]
		fn encodings() {
			let f = DocumentBuilderFactory::new_instance();
			let mut utf16le = vec![0xFF, 0xFE];
			for u in "<p a=\"\u{e9}\"/>".encode_utf16() {
				utf16le.extend_from_slice(&u.to_le_bytes());
			}
			let d = parse_with(&f, &utf16le).unwrap();
			assert_eq!(d.get_document_element().get_attribute(&j("a")).to_string_lossy(), "\u{e9}");
			let d = parse_with(&f, b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><p a=\"\xe9\"/>").unwrap();
			assert_eq!(d.get_document_element().get_attribute(&j("a")).to_string_lossy(), "\u{e9}");
			assert!(parse_with(&f, b"<p a=\"\xe9\"/>").unwrap_err().is_instance_of(&SAX_PARSE_EXCEPTION));
			let d = parse_with(&f, b"\xEF\xBB\xBF<plist/>").unwrap();
			assert_eq!(d.get_document_element().get_tag_name().to_string_lossy(), "plist");
		}
	}
}

pub use dom::{DocumentBuilder, DocumentBuilderFactory};
