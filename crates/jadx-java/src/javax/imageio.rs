//! `javax.imageio.ImageIO` for PNG: `read(InputStream)` and `write(image, "png", OutputStream)`.
//!
//! The reader follows the JDK's `PNGImageReader` as driven by `ImageIO.read`, including how far
//! it consumes the caller's stream (callers such as the 9-patch decoder keep reading the same
//! stream afterwards): the stream is read on demand through a memory cache, so seeks/skips do not
//! consume input, only reads do. Non-palette images skip metadata (reading only `tRNS`) and stop
//! at the end of the IDAT data the inflater needed (512-byte fills, before the last IDAT CRC);
//! palette images read all metadata up to the `IEND` chunk type. The resulting image types and
//! `getRGB` values match the JDK's (`TYPE_BYTE_GRAY`, `TYPE_USHORT_GRAY`, `TYPE_BYTE_BINARY`,
//! `TYPE_BYTE_INDEXED`, `TYPE_3BYTE_BGR`, `TYPE_4BYTE_ABGR`, `TYPE_CUSTOM`; `tRNS` conversions of
//! JDK 11+), checked against OpenJDK 25. Error messages are the JDK's.
//!
//! The writer reproduces `PNGImageWriter`'s output structure: IHDR, IDAT chunks of 32768 bytes,
//! IEND, the same color type/bit depth for ARGB/RGB/gray images and the same row filtering (type 0
//! for every row; checked against OpenJDK 25); the IDAT bytes come from `miniz_oxide` at level 4
//! instead of zlib.
//!
//! Divergences (DIVERGENCES.md): only PNG is decoded (`read` returns `None` for JPEG/GIF/BMP/
//! WBMP/TIFF input that the JDK would decode, after consuming 8 bytes); embedded ICC profiles
//! (`iCCP`) are not applied; ancillary chunks of palette images are skipped, not validated;
//! indexed/binary/custom images are written as 8-bit RGB(A) (the JDK keeps palette / 16-bit);
//! the compressed IDAT bytes differ from zlib's.

use crate::java::awt::image::{gray16_to_srgb8, gray8_to_srgb8, BufferedImage, Data};
use crate::java::exceptions::{
	JResult, JavaThrowable, ThrowableClass, EOF_EXCEPTION, ILLEGAL_ARGUMENT_EXCEPTION, INDEX_OUT_OF_BOUNDS_EXCEPTION,
	IO_EXCEPTION, OUT_OF_MEMORY_ERROR,
};
use crate::java::io::{InputStream, OutputStream};
use crate::java::jstr::JStr;
use crate::java::zip::{Inflater, CRC32, ZIP_EXCEPTION};

/// `javax.imageio.IIOException extends IOException`.
pub static IIO_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "javax.imageio.IIOException", parent: Some(&IO_EXCEPTION) };

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
const IHDR_TYPE: i32 = 0x4948_4452;
const PLTE_TYPE: i32 = 0x504c_5445;
const IDAT_TYPE: i32 = 0x4944_4154;
const IEND_TYPE: i32 = 0x4945_4e44;
const TRNS_TYPE: i32 = 0x7452_4e53;

const COLOR_GRAY: u8 = 0;
const COLOR_RGB: u8 = 2;
const COLOR_PALETTE: u8 = 3;
const COLOR_GRAY_ALPHA: u8 = 4;
const COLOR_RGB_ALPHA: u8 = 6;

fn iio(msg: impl Into<JStr>) -> JavaThrowable {
	JavaThrowable::new(&IIO_EXCEPTION, msg)
}

fn eof() -> JavaThrowable {
	JavaThrowable::without_message(&EOF_EXCEPTION)
}

// ---------------------------------------------------------------------------------------------
// MemoryCacheImageInputStream over the caller's stream
// ---------------------------------------------------------------------------------------------

struct Cache<'a> {
	src: &'a mut dyn InputStream,
	buf: Vec<u8>,
	pos: i64,
	src_eof: bool,
}

impl Cache<'_> {
	/// Reads from the source until `upto` bytes are cached or the source ends.
	fn load(&mut self, upto: i64) -> JResult<()> {
		while !self.src_eof && (self.buf.len() as i64) < upto {
			let need = (upto - self.buf.len() as i64).min(8192) as usize;
			let mut tmp = vec![0i8; need];
			let n = self.src.read_byte_arr_int_int(&mut tmp, 0, need as i32)?;
			if n < 0 {
				self.src_eof = true;
			} else {
				self.buf.extend(tmp[..n as usize].iter().map(|&b| b as u8));
			}
		}
		Ok(())
	}

	/// `read(byte[], 0, len)`: up to `len` bytes, `None` at end of stream.
	fn read_some(&mut self, len: usize) -> JResult<Option<Vec<u8>>> {
		// JAVA: ImageInputStreamImpl.seek(pos < flushedPos) throws an (unchecked)
		// IndexOutOfBoundsException, e.g. seek(imageStartPosition == -1) when no IDAT preceded IEND.
		if self.pos < 0 {
			return Err(JavaThrowable::new(&INDEX_OUT_OF_BOUNDS_EXCEPTION, "pos < flushedPos!"));
		}
		self.load(self.pos + len as i64)?;
		let start = self.pos as usize;
		if start >= self.buf.len() {
			return Ok(None);
		}
		let end = (start + len).min(self.buf.len());
		self.pos = end as i64;
		Ok(Some(self.buf[start..end].to_vec()))
	}

	fn read_fully(&mut self, len: usize) -> JResult<Vec<u8>> {
		let mut out = Vec::with_capacity(len);
		while out.len() < len {
			match self.read_some(len - out.len())? {
				Some(b) => out.extend_from_slice(&b),
				None => return Err(eof()),
			}
		}
		Ok(out)
	}

	fn read_int(&mut self) -> JResult<i32> {
		let b = self.read_fully(4)?;
		Ok(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
	}

	/// `skipBytes(n)`: a seek; consumes nothing from the source.
	fn skip(&mut self, n: i64) {
		self.pos += n;
	}
}

// ---------------------------------------------------------------------------------------------
// ImageIO.read
// ---------------------------------------------------------------------------------------------

struct Header {
	width: i32,
	height: i32,
	bit_depth: u8,
	color_type: u8,
	interlace: u8,
}

#[derive(Default)]
struct Meta {
	/// Palette (rounded up to 2/4/16/256 entries) as ARGB.
	palette: Option<Vec<u32>>,
	palette_entries: usize,
	trns_alpha: Option<Vec<u8>>,
	trns_gray: Option<u16>,
	trns_rgb: Option<(u16, u16, u16)>,
	image_start: i64,
}

/// `ImageIO.read(InputStream input)`: the decoded image, or `None` if the input is not a PNG.
/// Read errors are `IIOException`s with the JDK's messages and causes.
pub fn read(input: &mut dyn InputStream) -> JResult<Option<BufferedImage>> {
	let mut s = Cache { src: input, buf: Vec::new(), pos: 0, src_eof: false };
	// PNGImageReaderSpi.canDecodeInput: the 8-byte signature.
	s.load(8)?;
	if s.buf.len() < 8 || s.buf[..8] != PNG_SIGNATURE {
		return Ok(None);
	}
	let h = read_header(&mut s).map_err(|e| iio("I/O error reading PNG header!").with_cause(e))?;
	let meta = if h.color_type == COLOR_PALETTE {
		read_metadata_full(&mut s, &h).map_err(|e| iio("Error reading PNG metadata").with_cause(e))?
	} else {
		skip_metadata(&mut s, &h).map_err(|e| iio("Error skipping PNG metadata").with_cause(e))?
	};
	if h.width as i64 * h.height as i64 > i32::MAX as i64 - 2 {
		return Err(iio(format!("Can not read image of the size {} by {}", h.width, h.height)));
	}
	// JAVA: getDestination (raster creation) in decodeImage; its RuntimeExceptions are not wrapped.
	check_destination_size(&h, &meta)?;
	let image = read_image(&mut s, &h, &meta).map_err(|e| {
		// JAVA: catch (IOException e) { throw new IIOException("Error reading PNG image data", e); }
		if e.is_instance_of(&IO_EXCEPTION) {
			iio("Error reading PNG image data").with_cause(e)
		} else {
			e
		}
	})?;
	Ok(Some(image))
}

fn read_header(s: &mut Cache) -> JResult<Header> {
	let sig = s.read_fully(8)?;
	if sig != PNG_SIGNATURE {
		return Err(iio("Bad PNG signature!"));
	}
	if s.read_int()? != 13 {
		return Err(iio("Bad length for IHDR chunk!"));
	}
	if s.read_int()? != IHDR_TYPE {
		return Err(iio("Bad type for IHDR chunk!"));
	}
	let width = s.read_int()?;
	let height = s.read_int()?;
	let f = s.read_fully(5)?;
	let (bit_depth, color_type, compression, filter, interlace) = (f[0], f[1], f[2], f[3], f[4]);
	// Skip IHDR CRC
	s.skip(4);
	if width <= 0 {
		return Err(iio("Image width <= 0!"));
	}
	if height <= 0 {
		return Err(iio("Image height <= 0!"));
	}
	if !matches!(bit_depth, 1 | 2 | 4 | 8 | 16) {
		return Err(iio("Bit depth must be 1, 2, 4, 8, or 16!"));
	}
	if !matches!(color_type, 0 | 2 | 3 | 4 | 6) {
		return Err(iio("Color type must be 0, 2, 3, 4, or 6!"));
	}
	if (color_type == COLOR_PALETTE && bit_depth == 16)
		|| (matches!(color_type, COLOR_RGB | COLOR_RGB_ALPHA | COLOR_GRAY_ALPHA) && bit_depth != 8 && bit_depth != 16)
	{
		return Err(iio("Bad color type/bit depth combination!"));
	}
	if compression != 0 {
		return Err(iio("Unknown compression method (not 0)!"));
	}
	if filter != 0 {
		return Err(iio("Unknown filter method (not 0)!"));
	}
	if interlace > 1 {
		return Err(iio("Unknown interlace method (not 0 or 1)!"));
	}
	Ok(Header { width, height, bit_depth, color_type, interlace })
}

fn check_chunk_length(len: i32) -> JResult<()> {
	if len < 0 || len.checked_add(4).is_none() {
		return Err(iio(format!("Invalid chunk length {}", len)));
	}
	Ok(())
}

/// `parse_tRNS_chunk`. A wrong length for gray / RGB is skipped; tRNS before PLTE and tRNS on
/// gray+alpha / RGBA images return without consuming the chunk data, as in the JDK.
fn parse_trns(s: &mut Cache, h: &Header, meta: &mut Meta, len: i32) -> JResult<()> {
	match h.color_type {
		COLOR_GRAY if len == 2 => {
			let b = s.read_fully(2)?;
			meta.trns_gray = Some(u16::from_be_bytes([b[0], b[1]]));
		}
		COLOR_RGB if len == 6 => {
			let b = s.read_fully(6)?;
			meta.trns_rgb = Some((
				u16::from_be_bytes([b[0], b[1]]),
				u16::from_be_bytes([b[2], b[3]]),
				u16::from_be_bytes([b[4], b[5]]),
			));
		}
		// tRNS before PLTE is ignored; extra entries beyond the palette are dropped.
		COLOR_PALETTE if meta.palette.is_some() => {
			let n = (len as usize).min(meta.palette_entries);
			let alpha = s.read_fully(n)?;
			s.skip(len as i64 - n as i64);
			meta.trns_alpha = Some(alpha);
		}
		// JAVA: wrong length: processWarningOccurred(...); stream.skipBytes(chunkLength); return;
		COLOR_GRAY | COLOR_RGB => s.skip(len as i64),
		// JAVA: palette without PLTE, or gray+alpha / RGBA: warning and return, nothing consumed.
		_ => {}
	}
	Ok(())
}

/// Metadata in `ignoreMetadata` mode (non-palette images): only `tRNS` is parsed.
fn skip_metadata(s: &mut Cache, h: &Header) -> JResult<Meta> {
	let mut meta = Meta::default();
	loop {
		let len = s.read_int()?;
		check_chunk_length(len)?;
		let ty = s.read_int()?;
		if ty == IDAT_TYPE {
			s.skip(-8);
			meta.image_start = s.pos;
			return Ok(meta);
		} else if ty == TRNS_TYPE {
			parse_trns(s, h, &mut meta, len)?;
			s.skip(4);
		} else {
			s.skip(len as i64 + 4);
		}
	}
}

/// Full metadata (palette images): every chunk up to the `IEND` type.
fn read_metadata_full(s: &mut Cache, h: &Header) -> JResult<Meta> {
	let mut meta = Meta { image_start: -1, ..Meta::default() };
	loop {
		let len = s.read_int()?;
		let ty = s.read_int()?;
		// verify the chunk length
		if len < 0 {
			return Err(iio(format!("Invalid chunk length {}", len)));
		}
		let mut crc = -1;
		if ty != IEND_TYPE {
			// JAVA: stream.mark(); stream.seek(pos + chunkLength); chunkCRC = stream.readInt(); stream.reset();
			// The peek reads (caches) the source like the JDK's seek + readInt; reset only moves `pos`.
			let start = s.pos;
			s.skip(len as i64);
			crc = s.read_int().map_err(|_| iio(format!("Invalid chunk length {}", len)))?;
			s.pos = start;
		}
		match ty {
			IDAT_TYPE => {
				if meta.image_start == -1 {
					if meta.palette.is_none() {
						return Err(iio("Required PLTE chunk missing"));
					}
					meta.image_start = s.pos - 8;
				}
				s.skip(len as i64);
			}
			IEND_TYPE => break,
			PLTE_TYPE if meta.palette.is_none() => {
				let mut num_entries = len as usize / 3;
				num_entries = num_entries.min(1 << h.bit_depth).min(256);
				// Round array sizes up to 2^2^n
				let palette_entries = match num_entries {
					0..=2 => 2,
					3..=4 => 4,
					5..=16 => 16,
					_ => 256,
				};
				let rgb = s.read_fully(num_entries * 3)?;
				let mut pal = vec![0xff00_0000u32; palette_entries];
				for (i, p) in pal.iter_mut().take(num_entries).enumerate() {
					*p = 0xff00_0000 | (rgb[3 * i] as u32) << 16 | (rgb[3 * i + 1] as u32) << 8 | rgb[3 * i + 2] as u32;
				}
				s.skip(len as i64 - (num_entries * 3) as i64);
				meta.palette = Some(pal);
				meta.palette_entries = palette_entries;
			}
			// JAVA: a second PLTE: warning and return, nothing consumed.
			PLTE_TYPE => {}
			TRNS_TYPE => parse_trns(s, h, &mut meta, len)?,
			_ => s.skip(len as i64),
		}
		if crc != s.read_int()? {
			return Err(iio(format!("Failed to read a chunk of type {}", ty)));
		}
	}
	if meta.palette.is_none() {
		return Err(iio("Required PLTE chunk missing"));
	}
	Ok(meta)
}

/// The IDAT byte stream: `SequenceInputStream(PNGImageDataEnumeration)` under an
/// `InflaterInputStream` with a 512-byte buffer.
struct PixelStream<'c, 'a> {
	s: &'c mut Cache<'a>,
	chunk_remaining: i64,
	no_more_chunks: bool,
	inf: Inflater,
}

impl PixelStream<'_, '_> {
	/// `SequenceInputStream.read(buf, 0, 512)`.
	fn read_idat(&mut self) -> JResult<Option<Vec<u8>>> {
		loop {
			if self.no_more_chunks {
				return Ok(None);
			}
			if self.chunk_remaining > 0 {
				let n = self.chunk_remaining.min(512) as usize;
				match self.s.read_some(n)? {
					Some(b) => {
						self.chunk_remaining -= b.len() as i64;
						return Ok(Some(b));
					}
					None => self.chunk_remaining = 0,
				}
			}
			// PNGImageDataEnumeration.hasMoreElements: CRC, length, type.
			let next = (|| -> JResult<Option<i32>> {
				let _crc = self.s.read_int()?;
				let len = self.s.read_int()?;
				let ty = self.s.read_int()?;
				Ok(if ty == IDAT_TYPE { Some(len) } else { None })
			})();
			match next {
				Ok(Some(len)) => self.chunk_remaining = len as i64,
				_ => self.no_more_chunks = true,
			}
		}
	}

	/// `InflaterInputStream.read(b, off, len)` semantics, looped as `readFully`.
	fn read_fully(&mut self, out: &mut [u8]) -> JResult<()> {
		let mut filled = 0;
		while filled < out.len() {
			let len = out.len() - filled;
			let mut tmp = vec![0i8; len];
			let n = loop {
				let n = match self.inf.inflate_range(&mut tmp, 0, len as i32) {
					Ok(n) => n,
					Err(e) => {
						let msg = e.get_message().map(|m| m.to_string());
						return Err(JavaThrowable::new(
							&ZIP_EXCEPTION,
							msg.unwrap_or_else(|| "Invalid ZLIB data format".to_string()),
						));
					}
				};
				if n != 0 {
					break n;
				}
				if self.inf.finished() || self.inf.needs_dictionary() {
					// InflaterInputStream returns -1: readFully's EOFException.
					return Err(eof());
				}
				if self.inf.needs_input() {
					match self.read_idat()? {
						Some(b) => {
							let b: Vec<i8> = b.iter().map(|&x| x as i8).collect();
							self.inf.set_input(&b);
						}
						None => {
							return Err(JavaThrowable::new(&EOF_EXCEPTION, "Unexpected end of ZLIB input stream"))
						}
					}
				}
			};
			for (i, &b) in tmp[..n as usize].iter().enumerate() {
				out[filled + i] = b as u8;
			}
			filled += n as usize;
		}
		Ok(())
	}
}

fn samples_per_pixel(color_type: u8) -> usize {
	match color_type {
		COLOR_GRAY | COLOR_PALETTE => 1,
		COLOR_GRAY_ALPHA => 2,
		COLOR_RGB => 3,
		_ => 4,
	}
}

fn paeth(a: i32, b: i32, c: i32) -> i32 {
	let p = a + b - c;
	let pa = (p - a).abs();
	let pb = (p - b).abs();
	let pc = (p - c).abs();
	if pa <= pb && pa <= pc {
		a
	} else if pb <= pc {
		b
	} else {
		c
	}
}

/// A `Vec` with room for `n` elements; a failed allocation is Java's `OutOfMemoryError` instead of
/// aborting the process.
fn try_with_capacity<T>(n: usize) -> JResult<Vec<T>> {
	let mut v = Vec::new();
	v.try_reserve_exact(n).map_err(|_| JavaThrowable::new(&OUT_OF_MEMORY_ERROR, "Java heap space"))?;
	Ok(v)
}

/// Element count of the destination raster `getDestination` creates for this header (packed
/// bytes for 1/2/4-bit binary images, otherwise width * height * bands); a count beyond
/// `Integer.MAX_VALUE` fails raster creation with an `IllegalArgumentException`.
fn check_destination_size(h: &Header, meta: &Meta) -> JResult<()> {
	let (w, ht, bd) = (h.width as i64, h.height as i64, h.bit_depth as i64);
	let count = match h.color_type {
		// JDK 11+ tRNS expansion: gray+alpha / RGBA destinations (one element per band).
		COLOR_GRAY if meta.trns_gray.is_some() => w * ht * 2,
		COLOR_RGB if meta.trns_rgb.is_some() => w * ht * 4,
		COLOR_GRAY | COLOR_PALETTE if bd < 8 => ht * ((w * bd + 7) / 8),
		ct => w * ht * samples_per_pixel(ct) as i64,
	};
	if count > i32::MAX as i64 {
		return Err(JavaThrowable::new(
			&ILLEGAL_ARGUMENT_EXCEPTION,
			format!("Dimensions (width={} height={}) are too large", h.width, h.height),
		));
	}
	Ok(())
}

/// Decodes all passes into one sample per channel per pixel (`u16`, raw bit depth).
fn decode_samples(ps: &mut PixelStream, h: &Header) -> JResult<Vec<u16>> {
	let (w, ht) = (h.width as usize, h.height as usize);
	let spp = samples_per_pixel(h.color_type);
	let bits_pp = spp * h.bit_depth as usize;
	let bpp = bits_pp.div_ceil(8).max(1);
	let count = w
		.checked_mul(ht)
		.and_then(|v| v.checked_mul(spp))
		.ok_or_else(|| JavaThrowable::new(&OUT_OF_MEMORY_ERROR, "Java heap space"))?;
	let mut samples: Vec<u16> = try_with_capacity(count)?;
	samples.resize(count, 0);
	let passes: &[(usize, usize, usize, usize)] = if h.interlace == 1 {
		&[(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)]
	} else {
		&[(0, 0, 1, 1)]
	};
	for &(x0, y0, dx, dy) in passes {
		if x0 >= w || y0 >= ht {
			continue;
		}
		let pw = (w - x0).div_ceil(dx);
		let ph = (ht - y0).div_ceil(dy);
		let row_bytes = (pw * bits_pp).div_ceil(8);
		let mut prior = vec![0u8; row_bytes];
		let mut curr = vec![0u8; row_bytes];
		let mut filter = [0u8; 1];
		for r in 0..ph {
			ps.read_fully(&mut filter)?;
			ps.read_fully(&mut curr)?;
			match filter[0] {
				0 => {}
				1 => {
					for i in bpp..row_bytes {
						curr[i] = curr[i].wrapping_add(curr[i - bpp]);
					}
				}
				2 => {
					for i in 0..row_bytes {
						curr[i] = curr[i].wrapping_add(prior[i]);
					}
				}
				3 => {
					for i in 0..row_bytes {
						let left = if i >= bpp { curr[i - bpp] as u32 } else { 0 };
						curr[i] = curr[i].wrapping_add(((left + prior[i] as u32) / 2) as u8);
					}
				}
				4 => {
					for i in 0..row_bytes {
						let (a, c) = if i >= bpp { (curr[i - bpp] as i32, prior[i - bpp] as i32) } else { (0, 0) };
						curr[i] = curr[i].wrapping_add(paeth(a, prior[i] as i32, c) as u8);
					}
				}
				f => return Err(iio(format!("Unknown row filter type (= {})!", f))),
			}
			let y = y0 + r * dy;
			for c in 0..pw {
				let x = x0 + c * dx;
				let base = (y * w + x) * spp;
				for k in 0..spp {
					let idx = c * spp + k;
					samples[base + k] = match h.bit_depth {
						16 => u16::from_be_bytes([curr[2 * idx], curr[2 * idx + 1]]),
						8 => curr[idx] as u16,
						bd => {
							let bd = bd as usize;
							let bit = idx * bd;
							((curr[bit / 8] >> (8 - bd - bit % 8)) & ((1u8 << bd) - 1)) as u16
						}
					};
				}
			}
			std::mem::swap(&mut prior, &mut curr);
		}
	}
	Ok(samples)
}

/// `ComponentColorModel` (sRGB, 16-bit) → 8-bit: `(int) (v / 65535f * 255f + 0.5f)`.
fn scale16(v: u16) -> u32 {
	((v as f32 / 65535.0f32) * 255.0f32 + 0.5f32) as u32
}

fn argb(a: u32, r: u32, g: u32, b: u32) -> i32 {
	(a << 24 | r << 16 | g << 8 | b) as i32
}

fn read_image(s: &mut Cache, h: &Header, meta: &Meta) -> JResult<BufferedImage> {
	s.pos = meta.image_start;
	// PNGImageDataEnumeration(stream): length and type of the first IDAT chunk.
	let first_len = s.read_int()?;
	let _ty = s.read_int()?;
	let mut ps = PixelStream { s, chunk_remaining: first_len as i64, no_more_chunks: false, inf: Inflater::new(false) };
	let smp = decode_samples(&mut ps, h)?;
	let (w, ht) = (h.width, h.height);
	let n = w as usize * ht as usize;
	let bd = h.bit_depth;
	let px = |f: &dyn Fn(&[u16]) -> i32, spp: usize| -> JResult<Vec<i32>> {
		let mut v = try_with_capacity(n)?;
		v.extend(smp.chunks_exact(spp).map(f));
		Ok(v)
	};
	let image = match (h.color_type, bd) {
		(COLOR_GRAY, 1 | 2 | 4) => {
			let max = (1u32 << bd) - 1;
			match meta.trns_gray {
				// JDK 11+: expanded to an 8-bit gray+alpha ComponentColorModel; the tRNS value is
				// compared with the expanded sample.
				Some(t) => {
					let v = px(
						&|p| {
							let g = p[0] as u32 * 255 / max;
							let a = if g == t as u32 { 0 } else { 0xff };
							let c = gray8_to_srgb8(g as u8) as u32;
							argb(a, c, c, c)
						},
						1,
					)?;
					BufferedImage::from_data(w, ht, BufferedImage::TYPE_CUSTOM, Data::Argb { px: v, alpha: true })
				}
				None => {
					let v = px(
						&|p| {
							let g = p[0] as u32 * 255 / max;
							argb(0xff, g, g, g)
						},
						1,
					)?;
					BufferedImage::from_data(w, ht, BufferedImage::TYPE_BYTE_BINARY, Data::Argb { px: v, alpha: false })
				}
			}
		}
		(COLOR_GRAY, 8) => match meta.trns_gray {
			Some(t) => {
				let v = px(
					&|p| {
						let c = gray8_to_srgb8(p[0] as u8) as u32;
						argb(if p[0] == t { 0 } else { 0xff }, c, c, c)
					},
					1,
				)?;
				BufferedImage::from_data(w, ht, BufferedImage::TYPE_CUSTOM, Data::Argb { px: v, alpha: true })
			}
			None => BufferedImage::from_data(
				w,
				ht,
				BufferedImage::TYPE_BYTE_GRAY,
				Data::Gray8({
					let mut g = try_with_capacity(n)?;
					g.extend(smp.iter().map(|&v| v as u8));
					g
				}),
			),
		},
		(COLOR_GRAY, _) => match meta.trns_gray {
			Some(t) => {
				// JDK 11+: 16-bit gray with tRNS is expanded to a USHORT gray+alpha ComponentColorModel;
				// the full 16-bit sample goes through the gray->sRGB conversion.
				let v = px(
					&|p| {
						let c = gray16_to_srgb8(p[0]) as u32;
						argb(if p[0] == t { 0 } else { 0xff }, c, c, c)
					},
					1,
				)?;
				BufferedImage::from_data(w, ht, BufferedImage::TYPE_CUSTOM, Data::Argb { px: v, alpha: true })
			}
			None => BufferedImage::from_data(w, ht, BufferedImage::TYPE_USHORT_GRAY, Data::Gray16(smp)),
		},
		(COLOR_RGB, _) => match meta.trns_rgb {
			// JDK 11+: 16-bit RGB with tRNS is expanded to a USHORT RGBA ComponentColorModel
			// (TYPE_CUSTOM); the tRNS value is compared with the raw 16-bit samples.
			Some(t) if bd == 16 => {
				let v = px(
					&|p| {
						let a = if (p[0], p[1], p[2]) == t { 0 } else { 0xff };
						argb(a, scale16(p[0]), scale16(p[1]), scale16(p[2]))
					},
					3,
				)?;
				BufferedImage::from_data(w, ht, BufferedImage::TYPE_CUSTOM, Data::Argb { px: v, alpha: true })
			}
			Some(t) => {
				let v = px(
					&|p| {
						let a = if (p[0], p[1], p[2]) == t { 0 } else { 0xff };
						argb(a, p[0] as u32, p[1] as u32, p[2] as u32)
					},
					3,
				)?;
				BufferedImage::from_data(w, ht, BufferedImage::TYPE_4BYTE_ABGR, Data::Argb { px: v, alpha: true })
			}
			None if bd == 8 => {
				let v = px(&|p| argb(0xff, p[0] as u32, p[1] as u32, p[2] as u32), 3)?;
				BufferedImage::from_data(w, ht, BufferedImage::TYPE_3BYTE_BGR, Data::Argb { px: v, alpha: false })
			}
			None => {
				let v = px(&|p| argb(0xff, scale16(p[0]), scale16(p[1]), scale16(p[2])), 3)?;
				BufferedImage::from_data(w, ht, BufferedImage::TYPE_CUSTOM, Data::Argb { px: v, alpha: false })
			}
		},
		(COLOR_PALETTE, _) => {
			let pal = meta.palette.as_ref().expect("PLTE checked in metadata");
			let mut pal: Vec<u32> = pal.clone();
			// JAVA: the PLTE arrays are extended to 1 << bitDepth entries with the last (rounded)
			// entry; tRNS alpha is then padded with 255 (or truncated) to that length.
			let plength = 1usize << bd;
			if pal.len() < plength {
				let last = *pal.last().expect("palette has at least 2 entries");
				pal.resize(plength, last);
			}
			let has_alpha = meta.trns_alpha.is_some();
			if let Some(a) = &meta.trns_alpha {
				// Alpha from tRNS may have fewer entries than PLTE: padded with 255.
				for (p, &al) in pal.iter_mut().zip(a.iter()) {
					*p = (*p & 0x00ff_ffff) | (al as u32) << 24;
				}
			}
			let v = px(&|p| pal[p[0] as usize] as i32, 1)?;
			let ty = if bd == 8 { BufferedImage::TYPE_BYTE_INDEXED } else { BufferedImage::TYPE_BYTE_BINARY };
			BufferedImage::from_data(w, ht, ty, Data::Argb { px: v, alpha: has_alpha })
		}
		(COLOR_GRAY_ALPHA, 8) => {
			let v = px(
				&|p| {
					let c = gray8_to_srgb8(p[0] as u8) as u32;
					argb(p[1] as u32, c, c, c)
				},
				2,
			)?;
			BufferedImage::from_data(w, ht, BufferedImage::TYPE_CUSTOM, Data::Argb { px: v, alpha: true })
		}
		(COLOR_GRAY_ALPHA, _) => {
			let v = px(
				&|p| {
					let c = gray16_to_srgb8(p[0]) as u32;
					argb(scale16(p[1]), c, c, c)
				},
				2,
			)?;
			BufferedImage::from_data(w, ht, BufferedImage::TYPE_CUSTOM, Data::Argb { px: v, alpha: true })
		}
		(_, 8) => {
			let v = px(&|p| argb(p[3] as u32, p[0] as u32, p[1] as u32, p[2] as u32), 4)?;
			BufferedImage::from_data(w, ht, BufferedImage::TYPE_4BYTE_ABGR, Data::Argb { px: v, alpha: true })
		}
		_ => {
			let v = px(&|p| argb(scale16(p[3]), scale16(p[0]), scale16(p[1]), scale16(p[2])), 4)?;
			BufferedImage::from_data(w, ht, BufferedImage::TYPE_CUSTOM, Data::Argb { px: v, alpha: true })
		}
	};
	debug_assert_eq!(n, w as usize * ht as usize);
	Ok(image)
}

// ---------------------------------------------------------------------------------------------
// ImageIO.write
// ---------------------------------------------------------------------------------------------

/// `ImageIO.write(RenderedImage im, String formatName, OutputStream output)`: `true` after
/// writing a PNG for `"png"` or `"PNG"`; `false` (nothing written) for other formats.
pub fn write(im: &BufferedImage, format_name: &JStr, output: &mut dyn OutputStream) -> JResult<bool> {
	// JAVA: the PNG writer SPI's format names are exactly {"png", "PNG"} (ContainsFilter uses equals).
	let name = format_name.to_string();
	if name != "png" && name != "PNG" {
		return Ok(false);
	}
	write_png(im, output)
}

/// `ImageIO.write(im, "png", output)`.
pub fn write_png(im: &BufferedImage, output: &mut dyn OutputStream) -> JResult<bool> {
	let (w, h) = (im.get_width() as usize, im.get_height() as usize);
	// (color type, bit depth, bytes per pixel, raw rows)
	let (color_type, bit_depth, bpp): (u8, u8, usize) = match &im.data {
		Data::Gray8(_) => (COLOR_GRAY, 8, 1),
		Data::Gray16(_) => (COLOR_GRAY, 16, 2),
		Data::Argb { alpha: true, .. } => (COLOR_RGB_ALPHA, 8, 4),
		Data::Argb { alpha: false, .. } => (COLOR_RGB, 8, 3),
	};
	let row_bytes = w * bpp;
	// `ImageIO.write` uses the default write param: every row gets filter type 0 (None), as
	// OpenJDK 25's PNGImageWriter does.
	let mut raw = Vec::with_capacity((row_bytes + 1) * h);
	for y in 0..h {
		raw.push(0u8);
		for x in 0..w {
			let i = y * w + x;
			match &im.data {
				Data::Gray8(g) => raw.push(g[i]),
				Data::Gray16(g) => raw.extend_from_slice(&g[i].to_be_bytes()),
				Data::Argb { px, alpha } => {
					let p = px[i] as u32;
					raw.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8]);
					if *alpha {
						raw.push((p >> 24) as u8);
					}
				}
			}
		}
	}
	let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 4);

	let mut out: Vec<u8> = PNG_SIGNATURE.to_vec();
	let mut ihdr = Vec::with_capacity(13);
	ihdr.extend_from_slice(&(w as u32).to_be_bytes());
	ihdr.extend_from_slice(&(h as u32).to_be_bytes());
	ihdr.extend_from_slice(&[bit_depth, color_type, 0, 0, 0]);
	write_chunk(&mut out, IHDR_TYPE, &ihdr);
	for part in compressed.chunks(32768) {
		write_chunk(&mut out, IDAT_TYPE, part);
	}
	write_chunk(&mut out, IEND_TYPE, &[]);
	let bytes: Vec<i8> = out.iter().map(|&b| b as i8).collect();
	output.write_byte_arr(&bytes)?;
	output.flush()?;
	Ok(true)
}

fn write_chunk(out: &mut Vec<u8>, ty: i32, data: &[u8]) {
	out.extend_from_slice(&(data.len() as u32).to_be_bytes());
	let ty = ty.to_be_bytes();
	out.extend_from_slice(&ty);
	out.extend_from_slice(data);
	let mut crc = CRC32::new();
	let t: Vec<i8> = ty.iter().chain(data.iter()).map(|&b| b as i8).collect();
	crc.update_bytes(&t);
	out.extend_from_slice(&(crc.get_value() as u32).to_be_bytes());
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::java::io::{ByteArrayInputStream, ByteArrayOutputStream};

	fn unhex(s: &str) -> Vec<i8> {
		(0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap() as i8).collect()
	}

	/// (name, width, height, JDK image type, PNG written by OpenJDK 25 ImageIO, getRGB of every pixel).
	const JDK_VECTORS: &[(&str, i32, i32, i32, &str, &str)] = &[
		(
			"gray8",
			7,
			5,
			10,
			"89504e470d0a1a0a0000000d4948445200000007000000050800000000acf1a9040000003349444154785e012800d7ff00008b16a12cb742004bf9a75503b15f0096673809daab7c00e1d5c9bdb1a599002c435a71889fb63cc7113c285e56690000000049454e44ae426082",
			"ff000000ffc3c3c3ff535353ffd0d0d0ff737373ffdcdcdcff8b8b8bff949494fffcfcfcffd4d4d4ff9c9c9cff1c1c1cffd9d9d9ffa4a4a4ffcacacaffaaaaaaff818181ff353535ffeeeeeeffd6d6d6ffb9b9b9fff1f1f1ffecececffe6e6e6ffdfdfdfffd9d9d9ffd2d2d2ffcbcbcbff737373ff8c8c8cffa0a0a0ffb2b2b2ffc1c1c1ffcfcfcfffdcdcdc",
		),
		(
			"gray16",
			7,
			5,
			11,
			"89504e470d0a1a0a0000000d4948445200000007000000051000000000fc6175470000005649444154785e014b00b4ff000000788bf11669a1e22c5ab7d34200344b3ef949a754555f0369b1745f0068960567a2383f09dbda78ab157c009ce1cbd5fac929bd58b187a5b69900d12c9243535a1471d588969f57b6a92621c963d8a5750000000049454e44ae426082",
			"ff000000ffb7b7b7fff8f8f8ffacacacfff1f1f1ffa1a1a1ffeaeaeaff7d7d7dff888888ff929292ff9b9b9bffa4a4a4ffacacacffb4b4b4ffabababff282828ffd0d0d0ff888888ffeeeeeeffb7b7b7ff525252ffcdcdcdffe7e7e7fffdfdfdff707070ff9f9f9fffc0c0c0ffdcdcdcffe9e9e9ffc7c7c7ff9b9b9bff505050ffebebebffcacacaff9e9e9e",
		),
		(
			"indexed",
			7,
			5,
			13,
			"89504e470d0a1a0a0000000d4948445200000007000000050803000000be4406ea00000300504c54450000000000330000660000990000cc0000ff0033000033330033660033990033cc0033ff0066000066330066660066990066cc0066ff0099000099330099660099990099cc0099ff00cc0000cc3300cc6600cc9900cccc00ccff00ff0000ff3300ff6600ff9900ffcc00ffff3300003300333300663300993300cc3300ff3333003333333333663333993333cc3333ff3366003366333366663366993366cc3366ff3399003399333399663399993399cc3399ff33cc0033cc3333cc6633cc9933cccc33ccff33ff0033ff3333ff6633ff9933ffcc33ffff6600006600336600666600996600cc6600ff6633006633336633666633996633cc6633ff6666006666336666666666996666cc6666ff6699006699336699666699996699cc6699ff66cc0066cc3366cc6666cc9966cccc66ccff66ff0066ff3366ff6666ff9966ffcc66ffff9900009900339900669900999900cc9900ff9933009933339933669933999933cc9933ff9966009966339966669966999966cc9966ff9999009999339999669999999999cc9999ff99cc0099cc3399cc6699cc9999cccc99ccff99ff0099ff3399ff6699ff9999ffcc99ffffcc0000cc0033cc0066cc0099cc00cccc00ffcc3300cc3333cc3366cc3399cc33cccc33ffcc6600cc6633cc6666cc6699cc66cccc66ffcc9900cc9933cc9966cc9999cc99cccc99ffcccc00cccc33cccc66cccc99ccccccccccffccff00ccff33ccff66ccff99ccffccccffffff0000ff0033ff0066ff0099ff00ccff00ffff3300ff3333ff3366ff3399ff33ccff33ffff6600ff6633ff6666ff6699ff66ccff66ffff9900ff9933ff9966ff9999ff99ccff99ffffcc00ffcc33ffcc66ffcc99ffccccffccffffff00ffff33ffff66ffff99ffffccffffff1212121818181e1e1e2424242a2a2a3030303636363c3c3c4242424848484e4e4e5454545a5a5a6060606666666c6c6c7272727878787e7e7e8484848a8a8a9090909696969c9c9ca2a2a2a8a8a8aeaeaeb4b4b4bababac0c0c0c6c6c6ccccccd2d2d2d8d8d8dededee4e4e4eaeaeaf0f0f0f6f6f6fcfcfc202962c30000002849444154785e6366e8be38edcec2e72cde7932ebaeff92659c76110c58bcedbf7c01f175c4c100009d95126715d0741f0000000049454e44ae426082",
			"ff000000ff99ff33ff0099ccffcc66ffff333366ffff0099ff33ff00ff660099ffd8d8d8ffcc99ffff666633ff000099ffccff99ff6699ffffcc3300ff66ff33ff339966ff003399ff1e1e1effcccc99ff9966ccff484848ffffff99ffff9999ffff3399ffccff99ffcc9999ffcc3399ff333366ff33ff33ff669900ff9900ffff99ccccffcc6699ffff0066",
		),
		(
			"binary",
			7,
			5,
			12,
			"89504e470d0a1a0a0000000d4948445200000007000000050100000000a1e1cb750000000e49444154785e630861f8c700c6000ee202f9584a2c420000000049454e44ae426082",
			"ff000000ffffffffff000000ffffffffff000000ffffffffff000000ffffffffffffffffffffffffffffffffffffffffffffffffffffffffff000000ffffffffff000000ffffffffff000000ffffffffff000000ffffffffffffffffffffffffffffffffffffffffffffffffffffffffff000000ffffffffff000000ffffffffff000000ffffffffff000000",
		),
		(
			"pal2alpha",
			7,
			5,
			12,
			"89504e470d0a1a0a0000000d4948445200000007000000050203000000f4f41e4b0000000c504c544500ff0550c323a08741f04b5fd53aa6940000000374524e530055aa0bb927390000001849444154785e63b4fccfb2e43fcb95ffcc7f2f31f37f02003882078ef19a6b760000000049454e44ae426082",
			"0000ff05fff04b5faaa087415550c3230000ff05fff04b5faaa08741fff04b5f5550c323fff04b5f5550c323fff04b5f5550c323fff04b5faaa08741fff04b5f0000ff055550c323aaa08741fff04b5f0000ff055550c3235550c3235550c3235550c3235550c3235550c3235550c3230000ff05fff04b5faaa087415550c3230000ff05fff04b5faaa08741",
		),
		(
			"rgb8",
			7,
			5,
			5,
			"89504e470d0a1a0a0000000d494844520000000700000005080200000006f8618f0000007949444154785e016e0091ff0000152a8ba0b5162b40a1b6cb2c4156b7cce142576c004b6075f90e23a7bcd1556a7f03182db1c6db5f74890096abc0677c91384d62091e33daef04abc0d57c91a600e1f60bd5eaffc9def3bdd2e7b1c6dba5bacf99aec3002c415643586d5a6f8471869b889db29fb4c9b6cbe005fb384fca5e1ff80000000049454e44ae426082",
			"ff00152aff8ba0b5ff162b40ffa1b6cbff2c4156ffb7cce1ff42576cff4b6075fff90e23ffa7bcd1ff556a7fff03182dffb1c6dbff5f7489ff96abc0ff677c91ff384d62ff091e33ffdaef04ffabc0d5ff7c91a6ffe1f60bffd5eaffffc9def3ffbdd2e7ffb1c6dbffa5bacfff99aec3ff2c4156ff43586dff5a6f84ff71869bff889db2ff9fb4c9ffb6cbe0",
		),
		(
			"argb",
			7,
			5,
			6,
			"89504e470d0a1a0a0000000d4948445200000007000000050806000000899af6d80000009a49444154785e636010d5b2ef5eb0f59498b643e8c26da71fe83886656f3ff3f09b53784e2383774269d74f3e658be57b2e3e0bcdaa9fc22ca1ebb4f1d8ed0ff1259df318a6ad3e7035bd66e2320bdfa4724e39638f5bef59248142af8042bb191e7ee356b8faeabfc8c97b9f39f65e7afe07a46be9aef34f66ae3b7c8301648773446e53547ecbccc2b6d91b3ae66e3a3e7fcbc97b40ebbf020024054d27206e3cbb0000000049454e44ae426082",
			"3f00152aca8ba0b555162b40e0a1b6cb6b2c4156f6b7cce18142576c8a4b607538f90e23e6a7bcd194556a7f4203182df0b1c6db9e5f7489d596abc0a6677c9177384d6248091e3319daef04eaabc0d5bb7c91a620e1f60b14d5eaff08c9def3fcbdd2e7f0b1c6dbe4a5bacfd899aec36b2c41568243586d995a6f84b071869bc7889db2de9fb4c9f5b6cbe0",
		),
		(
			"argb_il",
			7,
			5,
			6,
			"89504e470d0a1a0a0000000d4948445200000007000000050806000001fe9dc64e0000009e49444154785e636010d5b267d0710ccb06131d73371d6710d37608750acf696488ca6f99b9edf483af0cd3561fb86ae19b547eeb3d8b64cdc465bb19ba176c3db51028b5fdccc36f0ce940214e39630fa0a2570cce11b94d856db337ccdf72f21e83774269d74f3e658be57b2e3e0bcdaa9fc22ca1ebb4f1d8ed0ff1259df3181e7ee356b8faeabfc8c97b9f39f65e7afe0724b174d7f92733d71dbe01000fd14d271c0f308a0000000049454e44ae426082",
			"3f00152aca8ba0b555162b40e0a1b6cb6b2c4156f6b7cce18142576c8a4b607538f90e23e6a7bcd194556a7f4203182df0b1c6db9e5f7489d596abc0a6677c9177384d6248091e3319daef04eaabc0d5bb7c91a620e1f60b14d5eaff08c9def3fcbdd2e7f0b1c6dbe4a5bacfd899aec36b2c41568243586d995a6f84b071869bc7889db2de9fb4c9f5b6cbe0",
		),
		(
			"rgba16",
			7,
			5,
			0,
			"89504e470d0a1a0a0000000d4948445200000007000000051006000000d90a2a9b0000012849444154785e011d01e2fe0000002115422a633f788b99a0bab5dbcaf116122b3340545569a18ab6abcbcce0e22c03412456456b5ab77bcc9ce1bdf6d342f457156c368100344b55607675978a3ef9600e8123a23849a76abc8bd1ace65455756a967fb7945f038018a12dc24269b18ac6abdbccf0745f9574b689d79e00689689abaac0cbd50567267c479168a6a238c34de46205773f09601e8133a248dbdafcef1e043f1978ab99c0bad5dbea157c369157a678bb009ce1bdf6df0b0020cbd5ecea0dff2f14fac91bde3cf35e0829bd4ad26be78cfc58b179c69adbbbf087a5a8bac9cfeae4b699d7aef8c319d800d12cf2411356346b9243b358d46df582535a746f9584b69914713586569b77b0d588f69d17b238c7969fb7b4d8c9f9de57b678cb99e0baf5a2579476cf4f987c0000000049454e44ae426082",
			"63002142db7899ba54f01233cc698aab45e10324bd5a7b9c36d2f31597345576a23f6081ac496a8bb7547596c25f80a1cc698aabd77495b6cb6889aa6805264705a2c3e3a23f60813fdbfc1edb7899ba78153657009cbdde2fcbec0e5efa1c3d8c2a4b6bbb58799aea87a8c91ab6d7f834d0f113f592b3d4b65374957714355639d5f618f996b7d8ba577899",
		),
		(
			"graya8",
			7,
			5,
			0,
			"89504e470d0a1a0a0000000d494844520000000700000005080400000023933e530000005649444154785e014b00b4ff0000158ba0162ba1b62c41b7cc4257004b60f90ea7bc556a0318b1c65f740096ab677c384d091edaefabc07c9100e1f6d5eac9debdd2b1c6a5ba99ae002c4143585a6f7186889d9fb4b6cbd54b2456757f232a0000000049454e44ae426082",
			"15000000a0c3c3c32b535353b6d0d0d041737373ccdcdcdc578b8b8b609494940efcfcfcbcd4d4d46a9c9c9c181c1c1cc6d9d9d974a4a4a4abcacaca7caaaaaa4d8181811e353535efeeeeeec0d6d6d691b9b9b9f6f1f1f1eaecececdee6e6e6d2dfdfdfc6d9d9d9bad2d2d2aecbcbcb41737373588c8c8c6fa0a0a086b2b2b29dc1c1c1b4cfcfcfcbdcdcdc",
		),
	];

	/// Raw (inflated) IDAT data PNGImageWriter produced for the "argb" vector image.
	const JDK_WRITER_RAW: &str = "0000152a3f8ba0b5ca162b4055a1b6cbe02c41566bb7cce1f642576c81004b60758af90e2338a7bcd1e6556a7f9403182d42b1c6dbf05f74899e0096abc0d5677c91a6384d6277091e3348daef0419abc0d5ea7c91a6bb00e1f60b20d5eaff14c9def308bdd2e7fcb1c6dbf0a5bacfe499aec3d8002c41566b43586d825a6f849971869bb0889db2c79fb4c9deb6cbe0f5";

	/// A 5x4 RGBA PNG with an npTc chunk after IHDR (as aapt writes 9-patches).
	const SMALL_9PNG: &str = "89504e470d0a1a0a0000000d49484452000000050000000408060000004633f540000000546e705463010202090000000000000000000000010000000200000001000000010000000000000001000000030000000100000002000000010000000100000001000000010000000100000001000000010000000100000001dfeab3da0000005f49444154785e015400abff0000000080070e15ff0e1c2aff152a3f801c3854ff000d1a27ff14283cff1b365180224466ff29527bff001a344eff21426380285078ff2f5e8dff366ca28000274e75802e5c8aff356a9fff3c78b4804386c9ff79eb2028165e23620000000049454e44ae426082";

	fn read_hex(hex: &str) -> (Option<BufferedImage>, i32) {
		let mut input = ByteArrayInputStream::new(unhex(hex));
		let im = read(&mut input).unwrap();
		let remaining = input.available().unwrap();
		(im, remaining)
	}

	fn rgb_hex(im: &BufferedImage) -> String {
		let mut s = String::new();
		for y in 0..im.get_height() {
			for x in 0..im.get_width() {
				s.push_str(&format!("{:08x}", im.get_rgb(x, y) as u32));
			}
		}
		s
	}

	#[test]
	fn decodes_like_jdk() {
		for &(name, w, h, ty, png, rgb) in JDK_VECTORS {
			let (im, _) = read_hex(png);
			let im = im.unwrap_or_else(|| panic!("{name}: not decoded"));
			assert_eq!((im.get_width(), im.get_height(), im.get_type()), (w, h, ty), "{name}");
			assert_eq!(rgb_hex(&im), rgb, "{name}");
		}
	}

	#[test]
	fn stream_position_like_jdk() {
		// OpenJDK 25 leaves 16 bytes (last IDAT CRC + IEND) of this file unread.
		let (im, remaining) = read_hex(SMALL_9PNG);
		assert_eq!(im.unwrap().get_width(), 5);
		assert_eq!(remaining, 16);
		// Palette images read all metadata up to the IEND type: only its CRC stays unread.
		let indexed = JDK_VECTORS.iter().find(|v| v.0 == "indexed").unwrap().4;
		assert_eq!(read_hex(indexed).1, 4);
	}

	#[test]
	fn not_png_and_errors() {
		let (im, remaining) = read_hex("010203040506070809");
		assert!(im.is_none());
		assert_eq!(remaining, 1);
		let argb = JDK_VECTORS.iter().find(|v| v.0 == "argb").unwrap().4;
		let mut truncated = ByteArrayInputStream::new(unhex(&argb[..200]));
		let e = read(&mut truncated).unwrap_err();
		assert_eq!(e.get_message().unwrap(), "Error reading PNG image data");
		assert_eq!(e.cause.as_ref().unwrap().get_message().unwrap(), "Unexpected end of ZLIB input stream");
		let mut bad = unhex(argb);
		bad[12] = b'X' as i8;
		let e = read(&mut ByteArrayInputStream::new(bad)).unwrap_err();
		assert_eq!(e.get_message().unwrap(), "I/O error reading PNG header!");
		assert_eq!(e.cause.as_ref().unwrap().get_message().unwrap(), "Bad type for IHDR chunk!");
		let e = read(&mut ByteArrayInputStream::new(unhex(&argb[..60]))).unwrap_err();
		assert_eq!(e.get_message().unwrap(), "Error skipping PNG metadata");
	}

	#[test]
	fn writer_matches_jdk_rows_and_round_trips() {
		let v = JDK_VECTORS.iter().find(|v| v.0 == "argb").unwrap();
		let im = read_hex(v.4).0.unwrap();
		let mut out = ByteArrayOutputStream::new();
		assert!(write(&im, &JStr::from("PNG"), &mut out).unwrap());
		assert!(!write(&im, &JStr::from("foo"), &mut ByteArrayOutputStream::new()).unwrap());
		let bytes: Vec<u8> = out.to_byte_array().iter().map(|&b| b as u8).collect();
		// Chunks: IHDR, IDAT..., IEND.
		let mut off = 8;
		let mut types = Vec::new();
		let mut idat = Vec::new();
		while off < bytes.len() {
			let len = u32::from_be_bytes(bytes[off..off + 4].try_into().unwrap()) as usize;
			let ty = String::from_utf8(bytes[off + 4..off + 8].to_vec()).unwrap();
			if ty == "IDAT" {
				idat.extend_from_slice(&bytes[off + 8..off + 8 + len]);
			}
			types.push(ty);
			off += 12 + len;
		}
		assert_eq!(types, ["IHDR", "IDAT", "IEND"]);
		assert_eq!(&v.4[..66], &bytes[..33].iter().map(|b| format!("{b:02x}")).collect::<String>());
		let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&idat).unwrap();
		let raw_hex: String = raw.iter().map(|b| format!("{b:02x}")).collect();
		assert_eq!(raw_hex, JDK_WRITER_RAW);
		let back = read(&mut ByteArrayInputStream::new(out.to_byte_array())).unwrap().unwrap();
		assert_eq!(rgb_hex(&back), v.5);
		// Gray images are written raw.
		let g = JDK_VECTORS.iter().find(|v| v.0 == "gray8").unwrap();
		let gi = read_hex(g.4).0.unwrap();
		let mut out = ByteArrayOutputStream::new();
		write_png(&gi, &mut out).unwrap();
		let back = read(&mut ByteArrayInputStream::new(out.to_byte_array())).unwrap().unwrap();
		assert_eq!(back, gi);
	}
}
