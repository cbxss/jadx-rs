// Ported from jadx-core/src/main/java/jadx/core/utils/android/Res9patchStreamDecoder.java
//
// Copyright 2014 Ryszard Wiśniewski <brut.alll@gmail.com>
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use jadx_java::javax::imageio as image_io;

use crate::core::utils::android::data_input_delegate::DataInputDelegate;
use crate::core::utils::android::ext_data_input::ExtDataInput;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::java::awt::image::BufferedImage;
use crate::java::exceptions::{java_try, throw, EXCEPTION, IO_EXCEPTION, NULL_POINTER_EXCEPTION};
use crate::java::io::{InputStream, OutputStream};
use crate::java::{JResult, JStr, JavaThrowable};

/// @author Ryszard Wiśniewski "brut.alll@gmail.com"
pub struct Res9patchStreamDecoder;

impl Res9patchStreamDecoder {
	/// Java implicit default constructor.
	pub fn new() -> Res9patchStreamDecoder {
		Res9patchStreamDecoder
	}

	/// `in_` is owned: the only caller (`ResourcesLoader.decodeImage`) never uses the stream after
	/// this call. `ImageIO.read` borrows it (`&mut *in_`) and only then it moves into
	/// `get_nine_patch(in_)`, keeping Java's order and shared stream position.
	pub fn decode(&self, mut in_: Box<dyn InputStream>, out: &mut dyn OutputStream) -> bool {
		match java_try(|| -> JResult<bool> {
			let im: Option<BufferedImage> = image_io::read(&mut *in_)?;
			let np: Option<NinePatch> = self.get_nine_patch(in_)?;
			let Some(np) = np else {
				return Ok(false);
			};
			let Some(im) = im else {
				throw(JavaThrowable::new(
					&NULL_POINTER_EXCEPTION,
					"Cannot invoke \"java.awt.image.BufferedImage.getWidth()\" because \"im\" is null",
				))
			};
			let w: i32 = im.get_width();
			let h: i32 = im.get_height();

			let mut im2 = BufferedImage::new(w.wrapping_add(2), h.wrapping_add(2), BufferedImage::TYPE_INT_ARGB);
			im2.create_graphics().draw_image(&im, 1, 1, w, h);

			self.draw_h_line(&mut im2, h.wrapping_add(1), np.pad_left.wrapping_add(1), w.wrapping_sub(np.pad_right));
			self.draw_v_line(&mut im2, w.wrapping_add(1), np.pad_top.wrapping_add(1), h.wrapping_sub(np.pad_bottom));

			let x_divs: &[i32] = &np.x_divs;
			let mut i: i32 = 0;
			while i < x_divs.len() as i32 - 1 {
				self.draw_h_line(&mut im2, 0, x_divs[i as usize].wrapping_add(1), x_divs[i as usize + 1]);
				i += 2;
			}

			let y_divs: &[i32] = &np.y_divs;
			let mut i: i32 = 0;
			while i < y_divs.len() as i32 - 1 {
				self.draw_v_line(&mut im2, 0, y_divs[i as usize].wrapping_add(1), y_divs[i as usize + 1]);
				i += 2;
			}

			image_io::write(&im2, &JStr::from("png"), out)?;
			Ok(true)
		}) {
			Ok(v) => v,
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, "9patch image decode error").with_cause(e))
			}
			Err(e) => match e.rethrow() {
				Ok(v) => v,
				// `catch (Exception)` does not catch `Error`s; a checked non-Exception throwable
				// cannot reach here (the body only throws `Exception`s or unwinds).
				Err(e) => throw(e),
			},
		}
	}

	fn get_nine_patch(&self, in_: Box<dyn InputStream>) -> JResult<Option<NinePatch>> {
		let mut di: DataInputDelegate = ExtDataInput::new_input_stream(in_);
		if !self.find9patch_chunk(&mut di)? {
			return Ok(None);
		}
		Ok(Some(NinePatch::decode(&mut di)?))
	}

	/// Java parameter type is `DataInput`; the only caller passes an `ExtDataInput`, so the
	/// virtual `di.skipBytes` reaches its final override: `DataInputDelegate::skip_bytes` matches
	/// on `kind` and forwards to `ExtDataInput::skip_bytes` (PORTING.md resolved question 5).
	fn find9patch_chunk(&self, di: &mut DataInputDelegate) -> JResult<bool> {
		di.skip_bytes(8)?;
		loop {
			let size: i32;
			match java_try(|| di.read_int()) {
				Ok(v) => size = v,
				Err(ex) if ex.is_instance_of(&IO_EXCEPTION) => return Ok(false),
				Err(ex) => return ex.rethrow(),
			}
			if di.read_int()? == NP_CHUNK_TYPE {
				return Ok(true);
			}
			di.skip_bytes(size.wrapping_add(4))?;
		}
	}

	fn draw_h_line(&self, im: &mut BufferedImage, y: i32, x1: i32, x2: i32) {
		let mut x = x1;
		while x <= x2 {
			im.set_rgb(x, y, NP_COLOR);
			x += 1;
		}
	}

	fn draw_v_line(&self, im: &mut BufferedImage, x: i32, y1: i32, y2: i32) {
		let mut y = y1;
		while y <= y2 {
			im.set_rgb(x, y, NP_COLOR);
			y += 1;
		}
	}
}

const NP_CHUNK_TYPE: i32 = 0x6e705463; // npTc
const NP_COLOR: i32 = 0xff000000_u32 as i32;

struct NinePatch {
	pub pad_left: i32,
	pub pad_right: i32,
	pub pad_top: i32,
	pub pad_bottom: i32,
	pub x_divs: Box<[i32]>,
	pub y_divs: Box<[i32]>,
}

impl NinePatch {
	pub fn new(
		pad_left: i32,
		pad_right: i32,
		pad_top: i32,
		pad_bottom: i32,
		x_divs: Box<[i32]>,
		y_divs: Box<[i32]>,
	) -> NinePatch {
		NinePatch { pad_left, pad_right, pad_top, pad_bottom, x_divs, y_divs }
	}

	pub fn decode(di: &mut DataInputDelegate) -> JResult<NinePatch> {
		ExtDataInput::skip_bytes(di, 1)?;
		let num_x_divs: i8 = di.read_byte()?;
		let num_y_divs: i8 = di.read_byte()?;
		ExtDataInput::skip_bytes(di, 1)?;
		ExtDataInput::skip_bytes(di, 8)?;
		let pad_left: i32 = di.read_int()?;
		let pad_right: i32 = di.read_int()?;
		let pad_top: i32 = di.read_int()?;
		let pad_bottom: i32 = di.read_int()?;
		ExtDataInput::skip_bytes(di, 4)?;
		let x_divs: Box<[i32]> = ExtDataInput::read_int_array(di, num_x_divs as i32)?.into_boxed_slice();
		let y_divs: Box<[i32]> = ExtDataInput::read_int_array(di, num_y_divs as i32)?.into_boxed_slice();

		Ok(NinePatch::new(pad_left, pad_right, pad_top, pad_bottom, x_divs, y_divs))
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::java::io::{ByteArrayInputStream, ByteArrayOutputStream};

	fn unhex(s: &str) -> Vec<i8> {
		(0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap() as i8).collect()
	}

	/// 5x4 RGBA PNG with the npTc chunk after IHDR (aapt layout). OpenJDK 25 runs: `ImageIO.read`
	/// stops before the last IDAT CRC, so `getNinePatch` reads from there and finds no chunk.
	const SMALL_9PNG: &str = "89504e470d0a1a0a0000000d49484452000000050000000408060000004633f540000000546e705463010202090000000000000000000000010000000200000001000000010000000000000001000000030000000100000002000000010000000100000001000000010000000100000001000000010000000100000001dfeab3da0000005f49444154785e015400abff0000000080070e15ff0e1c2aff152a3f801c3854ff000d1a27ff14283cff1b365180224466ff29527bff001a344eff21426380285078ff2f5e8dff366ca28000274e75802e5c8aff356a9fff3c78b4804386c9ff79eb2028165e23620000000049454e44ae426082";

	/// 6x5 RGBA PNG whose npTc chunk sits where `find9patchChunk` looks after `ImageIO.read`
	/// (after the IDAT CRC and 4 more bytes): the JDK decodes it.
	const REACHABLE_9PNG: &str = "89504e470d0a1a0a0000000d494844520000000600000005080600000066589de60000008849444154785e017d0082ff0000000000250000284a0000506f000078940000a0b90000c800003300072533092f4a3312576f331b7f943324a7b9332dcf000066000e256612364a66245e6f663686946648aeb9665ad6000099001525991b3d4a9936656f99518d94996cb5b99987dd0000cc001c25cc24444acc486c6fcc6c9494cc90bcb9ccb4e4c402296e1a58715300000000000000006e7054630102040900000000000000000000000100000002000000000000000100000000000000010000000300000000000000010000000200000003000000000000000049454e44ae426082";

	/// `getRGB` of the 8x7 image OpenJDK 25 wrote for `REACHABLE_9PNG`.
	const REACHABLE_RGB: &str = "0000000000000000ff000000ff00000000000000000000000000000000000000ff000000000000002826000050490000786f0000a0940000c8b90000ff00000000000000070024002f26310b574932127f6e321aa7943225cfb9332eff000000ff0000000e006d00362668135e496723866e6735ae946748d6b9665bff0000000000000015009e003d269b1965499a358d6e9a51b5949a6cddb99987ff000000000000001c00c8004426cb266c49cb47946ecb6dbc94cb90e4b9ccb4000000000000000000000000ff000000ff000000ff000000000000000000000000000000";

	#[test]
	fn aapt_layout_is_not_decoded_like_jdk() {
		let mut out = ByteArrayOutputStream::new();
		let r = Res9patchStreamDecoder::new().decode(Box::new(ByteArrayInputStream::new(unhex(SMALL_9PNG))), &mut out);
		assert!(!r);
		assert_eq!(out.size(), 0);
	}

	#[test]
	fn reachable_chunk_decodes_like_jdk() {
		let mut out = ByteArrayOutputStream::new();
		let r =
			Res9patchStreamDecoder::new().decode(Box::new(ByteArrayInputStream::new(unhex(REACHABLE_9PNG))), &mut out);
		assert!(r);
		let im = image_io::read(&mut ByteArrayInputStream::new(out.to_byte_array())).unwrap().unwrap();
		assert_eq!((im.get_width(), im.get_height(), im.get_type()), (8, 7, BufferedImage::TYPE_4BYTE_ABGR));
		let mut rgb = String::new();
		for y in 0..im.get_height() {
			for x in 0..im.get_width() {
				rgb.push_str(&format!("{:08x}", im.get_rgb(x, y) as u32));
			}
		}
		assert_eq!(rgb, REACHABLE_RGB);
	}
}
