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

//! JAVA: `java.io.{InputStream, OutputStream}` have no counterpart in the frozen shared core yet;
//! like `ext_data_input.rs`, this file assumes `crate::java::io::{InputStream, OutputStream}`
//! (`Box<dyn InputStream>`, `&mut dyn OutputStream`). `java.awt.image.BufferedImage` and
//! `javax.imageio.ImageIO` have no counterpart at all: the image work is `todo!`; this file
//! uses a private opaque `BufferedImage` stand-in for the `drawHLine`/`drawVLine` parameter.

use crate::core::utils::android::data_input_delegate::DataInputDelegate;
use crate::core::utils::android::ext_data_input::ExtDataInput;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::java::exceptions::{java_try, throw, EXCEPTION, IO_EXCEPTION};
use crate::java::io::{InputStream, OutputStream};
use crate::java::{JResult, JavaThrowable};

/// JAVA: `java.awt.image.BufferedImage` has no shim in the shared core (needs
/// `crate::java::awt::image::BufferedImage`); this opaque private stand-in keeps the
/// `drawHLine`/`drawVLine` signatures until the shim exists. Replace with the shim import then.
#[allow(dead_code)]
struct BufferedImage {
	_private: (),
}

/// @author Ryszard Wiśniewski "brut.alll@gmail.com"
pub struct Res9patchStreamDecoder;

impl Res9patchStreamDecoder {
	/// Java implicit default constructor.
	pub fn new() -> Res9patchStreamDecoder {
		Res9patchStreamDecoder
	}

	/// `in_` is owned: the only caller (`ResourcesLoader.decodeImage`) never uses the stream after
	/// this call. The image read must borrow it (`&mut *in_`) and only then move it into
	/// `get_nine_patch(in_)`, keeping Java's order and shared stream position.
	pub fn decode(&self, in_: Box<dyn InputStream>, out: &mut dyn OutputStream) -> bool {
		match java_try(|| -> JResult<bool> {
			// Java (lines 38-62), in order:
			//   BufferedImage im = ImageIO.read(in);
			//   NinePatch np = getNinePatch(in);          // same (already consumed) stream
			//   if (np == null) return false;
			//   int w = im.getWidth(); int h = im.getHeight();
			//   BufferedImage im2 = new BufferedImage(w + 2, h + 2, BufferedImage.TYPE_INT_ARGB);
			//   im2.createGraphics().drawImage(im, 1, 1, w, h, null);
			//   drawHLine(im2, h + 1, np.padLeft + 1, w - np.padRight);
			//   drawVLine(im2, w + 1, np.padTop + 1, h - np.padBottom);
			//   for (i = 0; i < xDivs.length - 1; i += 2) drawHLine(im2, 0, xDivs[i] + 1, xDivs[i + 1]);
			//   for (i = 0; i < yDivs.length - 1; i += 2) drawVLine(im2, 0, yDivs[i] + 1, yDivs[i + 1]);
			//   ImageIO.write(im2, "png", out);
			//   return true;
			// NOTE: this `todo!` runs inside `java_try`, so `from_panic` turns it into a
			// RUNTIME_EXCEPTION, the `catch (Exception)` arm wraps it, and ResourcesLoader falls back
			// to a raw file link: in phase 5 every .9.png fallback is this unported path, not
			// correct output.
			let _ = (&in_, &out);
			todo!(
				"Res9patchStreamDecoder.java:38: needs crate::java::awt::image::BufferedImage and \
				 javax.imageio.ImageIO (read/write PNG, createGraphics().drawImage, setRGB); \
				 getNinePatch(in) must share the stream ImageIO.read consumed"
			)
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

	#[allow(dead_code)]
	fn draw_h_line(&self, im: &mut BufferedImage, y: i32, x1: i32, x2: i32) {
		// Java: for (int x = x1; x <= x2; x++) { im.setRGB(x, y, NP_COLOR); }
		let _ = (im, y, x1, x2, NP_COLOR);
		todo!("Res9patchStreamDecoder.java:96: im.setRGB(x, y, NP_COLOR) needs crate::java::awt::image::BufferedImage")
	}

	#[allow(dead_code)]
	fn draw_v_line(&self, im: &mut BufferedImage, x: i32, y1: i32, y2: i32) {
		// Java: for (int y = y1; y <= y2; y++) { im.setRGB(x, y, NP_COLOR); }
		let _ = (im, x, y1, y2, NP_COLOR);
		todo!("Res9patchStreamDecoder.java:102: im.setRGB(x, y, NP_COLOR) needs crate::java::awt::image::BufferedImage")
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
