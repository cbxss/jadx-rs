#!/usr/bin/env python3
"""Compare Java jadx and jadx-rs decompiled sources modulo JVM-only exception text.

DIVERGENCES.md (`Utils.getStackTrace`, NPE stand-ins): Java prints the JVM stack trace of a
caught exception into JADX WARN/ERROR comments (`\tat jadx...(X.java:N)`, `\t... N more`) and the
JDK "helpful NPE" message (`java.lang.NullPointerException: Cannot invoke "..." because "..." is
null`). Neither exists for a Rust `JavaThrowable`: frames are JVM call stacks with Java line numbers
(and even vary per run: C2's OmitStackTraceInFastThrow drops frames and message of hot NPEs), and
helpful NPE text names Java locals. jadx-rs prints the `<fqcn>[: <message>]` lines exactly, frames
never.

Knock-on: `JadxCommentsAttr` keeps comments in a `Set<String>`. Java can hold two WARN comments
that differ only in their frames (e.g. the same "Failed to calculate best type for var" from
FixTypesVisitor and TypeInferenceVisitor); without frames they are one string in jadx-rs.

Normalization (applied to both sides, so it is symmetric):
  1. drop stack-frame lines (`<indent>\tat <frame>(...)`) and `<indent>\t... N more` lines;
  2. cut the helpful-NPE message after `java.lang.NullPointerException`;
  3. within a run of consecutive `/* JADX ...` comment blocks, drop a `JADX WARN` block whose
     normalized text equals an earlier WARN block of the same run while its raw text differs
     from it (i.e. only frames/NPE text told them apart). Byte-identical raw repeats are kept:
     Java never emits them (comments are a Set, JadxError.equals compares the message only), so
     they are real jadx-rs bugs. ERROR blocks are never collapsed (addErrors distinct() by
     message already makes them unique in Java).

One-way tolerance (compare_dirs only, after normalization; not symmetric): HotSpot's
OmitStackTraceInFastThrow replaces a hot implicit ArrayIndexOutOfBoundsException (an array index
the JIT compiled) with a preallocated instance without message, so Java prints the bare
`java.lang.ArrayIndexOutOfBoundsException` or `...: Index N out of bounds for length M` depending
on when C2 compiled the site in that JVM run (JAVA-NONDET, DIVERGENCES.md `DebugInfoParser`).
jadx-rs always prints the message and does not emulate the omission. A file that still differs
compares equal when every differing line pair, aligned position by position, is a bare AIOOBE
line in ref (optionally `Caused by: `-prefixed) against the same line plus the implicit-exception
message `: Index <i> out of bounds for length <n>` in rs. Fast-throw only drops the whole message,
so a ref line that carries a message must match exactly (other numbers, or an explicit message
such as System.arraycopy's, still differ), and the normalized line counts must be equal.

JSON output (`--output-format json`, files ending in `.json`): the same text normalization, applied
inside the decoded JSON. A string value (e.g. a class "declaration" holding WARN comments with
`\n\tat ...` frames) is normalized as a text; an array of `{"code": ...}` line objects (a method
body) is normalized as the lines of a text, dropping the whole line object of a frame line and of a
collapsed WARN repeat. The decoded JSON is used only when each raw file is exactly what jadx's
Gson writes for its decoded value (`gson_dumps`: pretty printing, 2-space indent, no HTML
escaping, no nulls) and has no duplicate keys, so the raw bytes are a function of the value and
equal normalized values mean the files differ only where the normalization applies. The
normalized value is then compared re-serialized the same way. Any other file (not valid JSON,
duplicate keys, or a byte difference in how it is written) is compared as text.

Usage:
  normalize.py FILE                 print FILE normalized
  normalize.py REF_DIR RS_DIR [-u]  list files that still differ after normalization
                                    (-u: print unified diffs of the normalized text)
"""
import difflib
import json
import os
import re
import sys

FRAME_RE = re.compile(r'^\s*\tat [\w$./<>-]+\(.*\)\s*$')
MORE_RE = re.compile(r'^\s*\t\.\.\. \d+ more\s*$')
# JDK 14+ helpful NullPointerException messages (JEP 358): "Cannot <action> ... because ..." or
# "Cannot <action> ..." alone (e.g. `Cannot throw exception`).
HELPFUL_NPE_RE = re.compile(r'(java\.lang\.NullPointerException): Cannot .*$')
# One-way AIOOBE tolerance: the whole line is an AIOOBE print (not code such as
# `catch (ArrayIndexOutOfBounds...`); ref bare, rs with the implicit-exception message.
AIOOBE_BARE_RE = re.compile(r'^\s*(?:Caused by: )?java\.lang\.ArrayIndexOutOfBoundsException$')
AIOOBE_IMPLICIT_MSG = re.compile(r': Index -?\d+ out of bounds for length \d+$')
COMMENT_START_RE = re.compile(r'^\s*/\*\s+JADX (WARN|ERROR|INFO|DEBUG)\b')
WARN_START_RE = re.compile(r'^\s*/\*\s+JADX WARN\b')


def _strip_lines(lines, start):
	"""(index, text) of the lines kept, `start` being the index of `lines[0]`."""
	out = []
	for k, line in enumerate(lines):
		body = line.rstrip('\n')
		if FRAME_RE.match(body) or MORE_RE.match(body):
			continue
		out.append((start + k, HELPFUL_NPE_RE.sub(r'\1', body)))
	return out


def _split_blocks(lines):  # raw lines: frame lines never end with */
	"""Yields ('comment', start, [lines]) for a /* JADX ... */ block, ('line', start, [line])
	otherwise; `start` is the index of the first line."""
	i = 0
	n = len(lines)
	while i < n:
		if COMMENT_START_RE.match(lines[i]):
			j = i
			while j < n and not lines[j].rstrip().endswith('*/'):
				j += 1
			j = min(j, n - 1)
			yield 'comment', i, lines[i:j + 1]
			i = j + 1
		else:
			yield 'line', i, [lines[i]]
			i += 1


def _normalize_lines(lines):
	"""Steps 1-3 of the module doc on a list of lines: (index, normalized text) of the lines kept."""
	out = []
	run = []  # (raw, normalized) WARN blocks of the current consecutive comment run
	for kind, start, raw in _split_blocks(lines):
		kept = _strip_lines(raw, start)
		block = [t for _i, t in kept]
		if kind == 'comment':
			if WARN_START_RE.match(raw[0]):
				# Collapse only when frame/NPE stripping is what made the blocks equal: a
				# byte-identical raw repeat cannot come from Java (Set<String>), so keep it visible.
				if any(nb == block and rb != raw for rb, nb in run) \
						and not any(rb == raw for rb, _nb in run):
					continue
				run.append((raw, block))
			out.extend(kept)
		else:
			run = []
			out.extend(kept)
	return out


def normalize_text(text):
	return '\n'.join(t for _i, t in _normalize_lines(text.split('\n')))


def _is_code_lines(value):
	return isinstance(value, list) and value and all(isinstance(e, dict) and 'code' in e for e in value)


def _normalize_json_value(value):
	if isinstance(value, str):
		return normalize_text(value)
	if _is_code_lines(value):
		codes = [e['code'] if isinstance(e['code'], str) else '' for e in value]
		out = []
		for i, text in _normalize_lines(codes):
			entry = dict(value[i])
			if isinstance(entry['code'], str):
				entry['code'] = text
			out.append(entry)
		return out
	if isinstance(value, list):
		return [_normalize_json_value(e) for e in value]
	if isinstance(value, dict):
		return {k: _normalize_json_value(v) for k, v in value.items()}
	return value


def _gson_string(s):
	out = ['"']
	for ch in s:
		if ch == '"':
			out.append('\\"')
		elif ch == '\\':
			out.append('\\\\')
		elif ch in _GSON_SHORT:
			out.append(_GSON_SHORT[ch])
		elif ord(ch) < 0x20 or ch in '\u2028\u2029':
			out.append('\\u%04x' % ord(ch))
		else:
			out.append(ch)
	out.append('"')
	return ''.join(out)


_GSON_SHORT = {'\t': '\\t', '\b': '\\b', '\n': '\\n', '\r': '\\r', '\f': '\\f'}


def gson_dumps(value, indent=''):
	"""Gson `setPrettyPrinting().disableHtmlEscaping()` text of a decoded value (JsonCodeGen /
	JsonMappingGen settings)."""
	if isinstance(value, dict):
		if not value:
			return '{}'
		inner = indent + '  '
		items = [inner + _gson_string(k) + ': ' + gson_dumps(v, inner) for k, v in value.items()]
		return '{\n' + ',\n'.join(items) + '\n' + indent + '}'
	if isinstance(value, list):
		if not value:
			return '[]'
		inner = indent + '  '
		return '[\n' + ',\n'.join(inner + gson_dumps(v, inner) for v in value) + '\n' + indent + ']'
	if isinstance(value, str):
		return _gson_string(value)
	if value is True:
		return 'true'
	if value is False:
		return 'false'
	if value is None:
		return 'null'
	return repr(value)


def _no_duplicate_keys(pairs):
	keys = [k for k, _v in pairs]
	if len(keys) != len(set(keys)):
		raise ValueError('duplicate key')
	return dict(pairs)


def _decode_gson(text):
	"""(value, tail) if `text` is exactly Gson's text of the decoded value followed by `tail`
	('' or the '\n' that the source-file writer appends), else None (module doc)."""
	try:
		value = json.loads(text, object_pairs_hook=_no_duplicate_keys)
	except ValueError:
		return None
	tail = '\n' if text.endswith('\n') else ''
	if gson_dumps(value) + tail != text:
		return None
	return value, tail


def normalize_json(text):
	"""JSON output (module doc); a file that is not exactly Gson's text of its value is
	normalized as text."""
	decoded = _decode_gson(text)
	if decoded is None:
		return normalize_text(text)
	value, tail = decoded
	return gson_dumps(_normalize_json_value(value)) + tail


def normalize_file_text(name, text):
	if name.endswith('.json'):
		return normalize_json(text)
	return normalize_text(text)


def _fast_throw_equal(ref_lines, rs_lines):
	"""One-way AIOOBE tolerance (module doc): the lists differ only where ref has a bare AIOOBE
	line and rs has that line plus the implicit-exception message."""
	if len(ref_lines) != len(rs_lines):
		return False
	for a, b in zip(ref_lines, rs_lines):
		if a == b:
			continue
		if not AIOOBE_BARE_RE.match(a) or not b.startswith(a):
			return False
		if not AIOOBE_IMPLICIT_MSG.fullmatch(b[len(a):]):
			return False
	return True


def _read(path):
	with open(path, encoding='utf-8', errors='surrogateescape') as f:
		return f.read()


def compare_dirs(ref_dir, rs_dir, unified=False):
	differing = 0
	for root, _dirs, files in os.walk(ref_dir):
		for name in sorted(files):
			ref_path = os.path.join(root, name)
			rel = os.path.relpath(ref_path, ref_dir)
			rs_path = os.path.join(rs_dir, rel)
			if not os.path.exists(rs_path):
				print(f'Only in ref: {rel}')
				differing += 1
				continue
			a = _read(ref_path)
			b = _read(rs_path)
			if a == b:
				continue
			na = normalize_file_text(name, a)
			nb = normalize_file_text(name, b)
			if na == nb or _fast_throw_equal(na.split('\n'), nb.split('\n')):
				continue
			differing += 1
			print(f'Differ: {rel}')
			if unified:
				sys.stdout.writelines(difflib.unified_diff(
					na.splitlines(True), nb.splitlines(True), 'ref/' + rel, 'rs/' + rel))
	for root, _dirs, files in os.walk(rs_dir):
		for name in sorted(files):
			rel = os.path.relpath(os.path.join(root, name), rs_dir)
			if not os.path.exists(os.path.join(ref_dir, rel)):
				print(f'Only in rs: {rel}')
				differing += 1
	return differing


def main(argv):
	args = [a for a in argv if a != '-u']
	if len(args) == 1:
		sys.stdout.write(normalize_file_text(args[0], _read(args[0])))
		return 0
	if len(args) == 2:
		return 1 if compare_dirs(args[0], args[1], '-u' in argv) else 0
	sys.stderr.write(__doc__)
	return 2


if __name__ == '__main__':
	sys.exit(main(sys.argv[1:]))
