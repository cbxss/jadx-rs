//! `java.awt.image.BufferedImage` and the `Graphics2D.drawImage` copy the 9-patch decoder uses.
//!
//! Pixels are kept the way `getRGB` reports them (non-premultiplied sRGB ARGB), except the opaque
//! gray types, which keep their raw samples: in the JDK `getRGB` on `TYPE_BYTE_GRAY` /
//! `TYPE_USHORT_GRAY` converts linear gray to sRGB (the tables below were dumped from OpenJDK 25),
//! while `drawImage` copies the raw sample (`gray16 >> 8`). Both behaviours are reproduced.
//!
//! `drawImage` onto an ARGB/RGB image uses the JDK's SrcOver loop arithmetic (`mul8table` /
//! `div8table` of `AlphaMath.c`), so translucent pixels round exactly like Java; checked against
//! OpenJDK 25 for every (alpha, component) pair.
//!
//! Divergences (DIVERGENCES.md): premultiplied, 565/555, binary and indexed types cannot be
//! created with `new`; `setRGB` on images decoded as indexed/binary stores the color instead of
//! picking the nearest palette entry; `setRGB` on gray images and drawing into gray images are not
//! supported (panic); scaled `drawImage` uses nearest-neighbour sampling at pixel centres (not
//! checked against the JDK).

pub mod image {
	use crate::java::exceptions::{throw, JavaThrowable, ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION, ILLEGAL_ARGUMENT_EXCEPTION};

	#[derive(Clone, Debug, PartialEq, Eq)]
	pub(crate) enum Data {
		/// `getRGB` values; `alpha` = the color model has an alpha channel.
		Argb { px: Vec<i32>, alpha: bool },
		/// Raw linear-gray samples of `TYPE_BYTE_GRAY`.
		Gray8(Vec<u8>),
		/// Raw linear-gray samples of `TYPE_USHORT_GRAY`.
		Gray16(Vec<u16>),
	}

	/// `java.awt.image.BufferedImage`.
	#[derive(Clone, Debug, PartialEq, Eq)]
	pub struct BufferedImage {
		width: i32,
		height: i32,
		image_type: i32,
		pub(crate) data: Data,
	}

	impl BufferedImage {
		pub const TYPE_CUSTOM: i32 = 0;
		pub const TYPE_INT_RGB: i32 = 1;
		pub const TYPE_INT_ARGB: i32 = 2;
		pub const TYPE_INT_ARGB_PRE: i32 = 3;
		pub const TYPE_INT_BGR: i32 = 4;
		pub const TYPE_3BYTE_BGR: i32 = 5;
		pub const TYPE_4BYTE_ABGR: i32 = 6;
		pub const TYPE_4BYTE_ABGR_PRE: i32 = 7;
		pub const TYPE_USHORT_565_RGB: i32 = 8;
		pub const TYPE_USHORT_555_RGB: i32 = 9;
		pub const TYPE_BYTE_GRAY: i32 = 10;
		pub const TYPE_USHORT_GRAY: i32 = 11;
		pub const TYPE_BYTE_BINARY: i32 = 12;
		pub const TYPE_BYTE_INDEXED: i32 = 13;

		/// `new BufferedImage(int width, int height, int imageType)`: all pixels zero.
		/// `width/height <= 0` → IllegalArgumentException("Width (w) and height (h) cannot be <= 0");
		/// unknown type → IllegalArgumentException("Unknown image type t").
		pub fn new(width: i32, height: i32, image_type: i32) -> BufferedImage {
			if !(0..=13).contains(&image_type) || image_type == Self::TYPE_CUSTOM {
				throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, format!("Unknown image type {}", image_type)));
			}
			if width <= 0 || height <= 0 {
				throw(JavaThrowable::new(
					&ILLEGAL_ARGUMENT_EXCEPTION,
					format!("Width ({}) and height ({}) cannot be <= 0", width, height),
				));
			}
			let n = width as usize * height as usize;
			let data = match image_type {
				Self::TYPE_INT_ARGB | Self::TYPE_4BYTE_ABGR => Data::Argb { px: vec![0; n], alpha: true },
				Self::TYPE_INT_RGB | Self::TYPE_INT_BGR | Self::TYPE_3BYTE_BGR => {
					Data::Argb { px: vec![0xff00_0000_u32 as i32; n], alpha: false }
				}
				Self::TYPE_BYTE_GRAY => Data::Gray8(vec![0; n]),
				Self::TYPE_USHORT_GRAY => Data::Gray16(vec![0; n]),
				_ => panic!("BufferedImage shim: image type {} is not supported", image_type),
			};
			BufferedImage { width, height, image_type, data }
		}

		pub(crate) fn from_data(width: i32, height: i32, image_type: i32, data: Data) -> BufferedImage {
			BufferedImage { width, height, image_type, data }
		}

		/// `getWidth()`.
		pub fn get_width(&self) -> i32 {
			self.width
		}

		/// `getHeight()`.
		pub fn get_height(&self) -> i32 {
			self.height
		}

		/// `getType()`.
		pub fn get_type(&self) -> i32 {
			self.image_type
		}

		/// `getColorModel().hasAlpha()`.
		pub fn has_alpha(&self) -> bool {
			matches!(self.data, Data::Argb { alpha: true, .. })
		}

		fn index(&self, x: i32, y: i32) -> usize {
			if x < 0 || y < 0 || x >= self.width || y >= self.height {
				throw(JavaThrowable::new(&ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION, "Coordinate out of bounds!"));
			}
			y as usize * self.width as usize + x as usize
		}

		/// `getRGB(int x, int y)`: default-sRGB ARGB; out of bounds →
		/// ArrayIndexOutOfBoundsException("Coordinate out of bounds!").
		pub fn get_rgb(&self, x: i32, y: i32) -> i32 {
			let i = self.index(x, y);
			match &self.data {
				Data::Argb { px, .. } => px[i],
				Data::Gray8(g) => gray_rgb(GRAY8_TO_SRGB8[g[i] as usize]),
				Data::Gray16(g) => gray_rgb(gray16_to_srgb8(g[i])),
			}
		}

		/// `setRGB(int x, int y, int rgb)`.
		pub fn set_rgb(&mut self, x: i32, y: i32, rgb: i32) {
			let i = self.index(x, y);
			match &mut self.data {
				Data::Argb { px, alpha: true } => px[i] = rgb,
				Data::Argb { px, alpha: false } => px[i] = rgb | 0xff00_0000_u32 as i32,
				Data::Gray8(_) | Data::Gray16(_) => {
					panic!("BufferedImage shim: setRGB on gray images is not supported")
				}
			}
		}

		/// The ARGB value `drawImage` blends for pixel `i` (raw gray for the gray types).
		fn draw_source(&self, i: usize) -> i32 {
			match &self.data {
				Data::Argb { px, .. } => px[i],
				Data::Gray8(g) => gray_rgb(g[i]),
				Data::Gray16(g) => gray_rgb((g[i] >> 8) as u8),
			}
		}

		/// `createGraphics()`: a `Graphics2D` drawing into this image.
		pub fn create_graphics(&mut self) -> Graphics2D<'_> {
			Graphics2D { dst: self }
		}
	}

	fn gray_rgb(v: u8) -> i32 {
		(0xff00_0000_u32 | (v as u32) * 0x0001_0101) as i32
	}

	pub(crate) fn gray16_to_srgb8(v: u16) -> u8 {
		(GRAY16_TO_SRGB8_THRESHOLDS.partition_point(|&t| t <= v) - 1) as u8
	}

	pub(crate) fn gray8_to_srgb8(v: u8) -> u8 {
		GRAY8_TO_SRGB8[v as usize]
	}

	/// `java.awt.Graphics2D` (only `drawImage`), as returned by `BufferedImage.createGraphics()`.
	pub struct Graphics2D<'a> {
		dst: &'a mut BufferedImage,
	}

	impl Graphics2D<'_> {
		/// `drawImage(Image img, int x, int y, int width, int height, ImageObserver null)`: SrcOver
		/// composite of `img` scaled to `width x height` at `(x, y)`, clipped to the destination.
		/// Returns `true` (the image is fully loaded).
		pub fn draw_image(&mut self, img: &BufferedImage, x: i32, y: i32, width: i32, height: i32) -> bool {
			if width <= 0 || height <= 0 {
				return true;
			}
			let (dw, dh) = (self.dst.width, self.dst.height);
			let (sw, sh) = (img.width as i64, img.height as i64);
			let dst_alpha = match &self.dst.data {
				Data::Argb { alpha, .. } => *alpha,
				_ => panic!("BufferedImage shim: drawing into gray images is not supported"),
			};
			let src_alpha = img.has_alpha();
			for dy in 0..height {
				let ty = y as i64 + dy as i64;
				if ty < 0 || ty >= dh as i64 {
					continue;
				}
				let sy = if sh == height as i64 { dy as i64 } else { ((2 * dy as i64 + 1) * sh) / (2 * height as i64) };
				for dx in 0..width {
					let tx = x as i64 + dx as i64;
					if tx < 0 || tx >= dw as i64 {
						continue;
					}
					let sx = if sw == width as i64 { dx as i64 } else { ((2 * dx as i64 + 1) * sw) / (2 * width as i64) };
					let s = img.draw_source((sy * sw + sx) as usize);
					let di = ty as usize * dw as usize + tx as usize;
					let Data::Argb { px, .. } = &mut self.dst.data else { unreachable!() };
					let d = if dst_alpha { px[di] } else { px[di] | 0xff00_0000_u32 as i32 };
					let r = if src_alpha { src_over(s, d) } else { s | 0xff00_0000_u32 as i32 };
					px[di] = if dst_alpha { r } else { r | 0xff00_0000_u32 as i32 };
				}
			}
			true
		}
	}

	/// The JDK's IntArgb SrcOver blend (`AlphaMacros.h` with `extraA = 0xff`).
	fn src_over(src: i32, dst: i32) -> i32 {
		let t = tables();
		let mul = |a: u32, b: u32| t.mul8[a as usize][b as usize] as u32;
		let div = |v: u32, a: u32| t.div8[a as usize][v as usize] as u32;
		let s = src as u32;
		let src_a = mul(0xff, s >> 24);
		if src_a == 0 {
			return dst;
		}
		let (sr, sg, sb) = ((s >> 16) & 0xff, (s >> 8) & 0xff, s & 0xff);
		let (mut res_a, mut rr, mut rg, mut rb) =
			if src_a < 0xff { (src_a, mul(src_a, sr), mul(src_a, sg), mul(src_a, sb)) } else { (0xff, sr, sg, sb) };
		if res_a < 0xff {
			let d = dst as u32;
			let dst_f = mul(0xff - res_a, d >> 24);
			res_a += dst_f;
			if dst_f != 0 {
				let (mut tr, mut tg, mut tb) = ((d >> 16) & 0xff, (d >> 8) & 0xff, d & 0xff);
				if dst_f != 0xff {
					tr = mul(dst_f, tr);
					tg = mul(dst_f, tg);
					tb = mul(dst_f, tb);
				}
				rr += tr;
				rg += tg;
				rb += tb;
			}
		}
		if res_a != 0 && res_a < 0xff {
			rr = div(rr, res_a);
			rg = div(rg, res_a);
			rb = div(rb, res_a);
		}
		((res_a << 24) | (rr << 16) | (rg << 8) | rb) as i32
	}

	struct AlphaTables {
		mul8: Vec<[u8; 256]>,
		div8: Vec<[u8; 256]>,
	}

	/// `initAlphaTables()` of the JDK's `AlphaMath.c`.
	fn tables() -> &'static AlphaTables {
		use std::sync::OnceLock;
		static T: OnceLock<AlphaTables> = OnceLock::new();
		T.get_or_init(|| {
			let mut mul8 = vec![[0u8; 256]; 256];
			let mut div8 = vec![[0u8; 256]; 256];
			for i in 1..256u32 {
				let inc = (i << 16) + (i << 8) + i;
				let mut val = inc + (1 << 23);
				for j in 1..256usize {
					mul8[i as usize][j] = (val >> 24) as u8;
					val = val.wrapping_add(inc);
				}
			}
			for i in 1..256u32 {
				let inc = ((0xffu32 << 24) + i / 2) / i;
				let mut val = 1u32 << 23;
				for j in 0..i as usize {
					div8[i as usize][j] = (val >> 24) as u8;
					val = val.wrapping_add(inc);
				}
				for j in i as usize..256 {
					div8[i as usize][j] = 255;
				}
			}
			AlphaTables { mul8, div8 }
		})
	}

	// `getRGB` of linear gray (`CS_GRAY`) in the JDK: 8-bit sample → sRGB byte, and the smallest
	// 16-bit sample giving each sRGB byte. Dumped from OpenJDK 25 (`ComponentColorModel`).
	const GRAY8_TO_SRGB8: [u8; 256] = [
		0, 13, 22, 28, 34, 38, 42, 46, 50, 53, 56, 59, 61, 64, 66, 69, 71, 73, 75, 77, 79, 81, 83, 85, 86, 88, 90, 92, 93, 95, 96, 98,
		99, 101, 102, 104, 105, 106, 108, 109, 110, 112, 113, 114, 115, 117, 118, 119, 120, 121, 122, 124, 125, 126, 127, 128, 129, 130, 131, 132, 133, 134, 135, 136,
		137, 138, 139, 140, 141, 142, 143, 144, 145, 146, 147, 148, 148, 149, 150, 151, 152, 153, 154, 155, 155, 156, 157, 158, 159, 159, 160, 161, 162, 163, 163, 164,
		165, 166, 167, 167, 168, 169, 170, 170, 171, 172, 173, 173, 174, 175, 175, 176, 177, 178, 178, 179, 180, 180, 181, 182, 182, 183, 184, 185, 185, 186, 187, 187,
		188, 189, 189, 190, 190, 191, 192, 192, 193, 194, 194, 195, 196, 196, 197, 197, 198, 199, 199, 200, 200, 201, 202, 202, 203, 203, 204, 205, 205, 206, 206, 207,
		208, 208, 209, 209, 210, 210, 211, 212, 212, 213, 213, 214, 214, 215, 215, 216, 216, 217, 218, 218, 219, 219, 220, 220, 221, 221, 222, 222, 223, 223, 224, 224,
		225, 226, 226, 227, 227, 228, 228, 229, 229, 230, 230, 231, 231, 232, 232, 233, 233, 234, 234, 235, 235, 236, 236, 237, 237, 238, 238, 238, 239, 239, 240, 240,
		241, 241, 242, 242, 243, 243, 244, 244, 245, 245, 246, 246, 246, 247, 247, 248, 248, 249, 249, 250, 250, 251, 251, 251, 252, 252, 253, 253, 254, 254, 255, 255,
	];
	const GRAY16_TO_SRGB8_THRESHOLDS: [u16; 256] = [
		0, 10, 30, 50, 70, 90, 110, 130, 150, 170, 189, 209, 230, 253, 276, 301,
		327, 354, 382, 412, 443, 475, 509, 544, 580, 618, 657, 698, 740, 783, 828, 875,
		923, 972, 1023, 1075, 1129, 1185, 1242, 1300, 1360, 1422, 1486, 1551, 1617, 1685, 1755, 1827,
		1900, 1975, 2052, 2130, 2210, 2292, 2376, 2461, 2548, 2637, 2727, 2820, 2914, 3010, 3108, 3208,
		3309, 3412, 3518, 3625, 3734, 3844, 3957, 4072, 4188, 4307, 4427, 4550, 4674, 4800, 4928, 5059,
		5191, 5325, 5461, 5599, 5740, 5882, 6026, 6173, 6321, 6471, 6624, 6778, 6935, 7094, 7255, 7418,
		7583, 7750, 7919, 8091, 8265, 8440, 8618, 8798, 8981, 9165, 9352, 9541, 9732, 9925, 10121, 10318,
		10518, 10720, 10925, 11132, 11341, 11552, 11765, 11981, 12199, 12420, 12643, 12868, 13095, 13325, 13557, 13791,
		14028, 14267, 14508, 14752, 14998, 15247, 15498, 15751, 16007, 16265, 16525, 16788, 17054, 17321, 17592, 17864,
		18139, 18417, 18697, 18980, 19264, 19552, 19842, 20134, 20429, 20727, 21027, 21329, 21634, 21942, 22252, 22564,
		22880, 23197, 23518, 23840, 24166, 24494, 24824, 25158, 25493, 25832, 26173, 26516, 26862, 27211, 27563, 27917,
		28273, 28633, 28995, 29359, 29727, 30097, 30469, 30845, 31223, 31603, 31987, 32373, 32762, 33153, 33547, 33944,
		34344, 34747, 35152, 35560, 35970, 36384, 36800, 37219, 37640, 38065, 38492, 38922, 39355, 39790, 40229, 40670,
		41114, 41561, 42011, 42463, 42918, 43377, 43838, 44301, 44768, 45238, 45710, 46185, 46663, 47144, 47628, 48115,
		48605, 49097, 49593, 50091, 50592, 51096, 51604, 52114, 52627, 53142, 53661, 54183, 54708, 55235, 55766, 56300,
		56836, 57376, 57918, 58464, 59012, 59564, 60118, 60675, 61236, 61799, 62366, 62935, 63508, 64083, 64662, 65244,
	];

	#[cfg(test)]
	mod tests {
		use super::*;
		use crate::java::exceptions::java_try;

		#[test]
		fn tables_identity_rows() {
			let t = tables();
			for j in 0..256 {
				assert_eq!(t.mul8[255][j] as usize, j);
			}
		}

		#[test]
		fn src_over_matches_jdk_samples() {
			// From OpenJDK 25: drawImage of IntArgb pixels onto a transparent IntArgb image.
			assert_eq!(src_over(0x070a141e, 0) as u32, 0x07002424);
			assert_eq!(src_over(0x800d0d0d_u32 as i32, 0) as u32, 0x800e0e0e);
			assert_eq!(src_over(0x00ffffff, 0x12345678), 0x12345678);
			assert_eq!(src_over(0xff010203_u32 as i32, 0x12345678) as u32, 0xff010203);
		}

		#[test]
		fn gray_luts_and_draw() {
			let mut g = BufferedImage::new(2, 1, BufferedImage::TYPE_BYTE_GRAY);
			if let Data::Gray8(v) = &mut g.data {
				v[0] = 5;
				v[1] = 128;
			}
			assert_eq!(g.get_rgb(0, 0) as u32, 0xff262626);
			assert_eq!(g.get_rgb(1, 0) as u32, 0xffbcbcbc);
			let mut d = BufferedImage::new(4, 3, BufferedImage::TYPE_INT_ARGB);
			assert!(d.create_graphics().draw_image(&g, 1, 1, 2, 1));
			assert_eq!(d.get_rgb(1, 1) as u32, 0xff050505);
			assert_eq!(d.get_rgb(2, 1) as u32, 0xff808080);
			assert_eq!(d.get_rgb(0, 0), 0);
			assert_eq!(gray16_to_srgb8(0x0102), 13);
			assert_eq!(gray16_to_srgb8(9), 0);
			assert_eq!(gray16_to_srgb8(10), 1);
			assert_eq!(gray16_to_srgb8(65535), 255);
		}

		#[test]
		fn errors_match_jdk() {
			let m = |f: fn()| java_try(|| Ok(f())).unwrap_err().get_message().unwrap().to_string();
			assert_eq!(m(|| drop(BufferedImage::new(0, 5, 2))), "Width (0) and height (5) cannot be <= 0");
			assert_eq!(m(|| drop(BufferedImage::new(5, 5, 99))), "Unknown image type 99");
			assert_eq!(m(|| { let _ = BufferedImage::new(5, 5, 2).get_rgb(5, 0); }), "Coordinate out of bounds!");
			assert_eq!(m(|| BufferedImage::new(5, 5, 2).set_rgb(-1, 0, 0)), "Coordinate out of bounds!");
		}
	}
}
