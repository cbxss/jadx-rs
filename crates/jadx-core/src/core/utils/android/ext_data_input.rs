// Ported from jadx-core/src/main/java/jadx/core/utils/android/ExtDataInput.java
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

//! Java `public class ExtDataInput extends DataInputDelegate`.
//!
//! PORTING.md resolved questions 2/5: the object is a `DataInputDelegate` whose `kind` is
//! `DataInputDelegateKind::ExtDataInput`; `ExtDataInput` is the namespace holding the subclass
//! constructors and member bodies as associated functions taking the base.
//!
//! JAVA: `java.io.{DataInput, DataInputStream, InputStream}` have no counterpart in the frozen
//! shared core yet (reported gap). Signatures name `crate::java::io::{DataInput, InputStream}` like
//! the rest of the port (`Box<dyn InputStream>`, `Box<dyn DataInput>`, see `data_input_delegate.rs`);
//! the `DataInputStream` constructor is not guessed and stays `todo!` until phase 4 adds it.

use crate::core::utils::android::data_input_delegate::{DataInputDelegate, DataInputDelegateKind};
use crate::java::exceptions::IO_EXCEPTION;
use crate::java::io::{DataInput, InputStream};
use crate::java::{JResult, JStr, JStrBuilder, JavaThrowable};

/// @author Ryszard Wiśniewski "brut.alll@gmail.com"
pub struct ExtDataInput;

impl ExtDataInput {
	/// Java `public ExtDataInput(InputStream in)` (OVERLOADS.tsv: `new_input_stream`).
	pub fn new_input_stream(in_: Box<dyn InputStream>) -> DataInputDelegate {
		// Java: `this((DataInput) new DataInputStream(in));`
		let _ = in_;
		todo!("needs crate::java::io::DataInputStream: ExtDataInput.java:28: `new DataInputStream(InputStream)` implementing `DataInput`")
	}

	/// Java `public ExtDataInput(DataInput delegate)` (OVERLOADS.tsv: `new_data_input`).
	pub fn new_data_input(delegate: Box<dyn DataInput>) -> DataInputDelegate {
		DataInputDelegate::new_kind(DataInputDelegateKind::ExtDataInput, delegate)
	}

	pub fn read_int_array(this: &mut DataInputDelegate, length: i32) -> JResult<Vec<i32>> {
		if length < 0 {
			// Java `new int[length]` throws unchecked `NegativeArraySizeException` (message: the length).
			todo!("needs crate::java::exceptions::NEGATIVE_ARRAY_SIZE_EXCEPTION: ExtDataInput.java:37: jthrow!(NEGATIVE_ARRAY_SIZE_EXCEPTION, \"{{}}\", length)");
		}
		let mut array: Vec<i32> = vec![0; length as usize];
		let mut i: i32 = 0;
		while i < length {
			array[i as usize] = this.read_int()?;
			i += 1;
		}
		Ok(array)
	}

	pub fn skip_int(this: &mut DataInputDelegate) -> JResult<()> {
		ExtDataInput::skip_bytes(this, 4)?;
		Ok(())
	}

	pub fn skip_check_int(this: &mut DataInputDelegate, expected: i32) -> JResult<()> {
		let got: i32 = this.read_int()?;
		if got != expected {
			// Java `String.format("0x%08x", int)`: two's complement of the 32-bit value.
			return Err(JavaThrowable::new(
				&IO_EXCEPTION,
				format!("Expected: 0x{:08x}, got: 0x{:08x}", expected as u32, got as u32),
			));
		}
		Ok(())
	}

	pub fn skip_check_short(this: &mut DataInputDelegate, expected: i16) -> JResult<()> {
		let got: i16 = this.read_short()?;
		if got != expected {
			// Java `%x` on a negative `Short` adds 2^16 (unsigned 16-bit value).
			return Err(JavaThrowable::new(
				&IO_EXCEPTION,
				format!("Expected: 0x{:08x}, got: 0x{:08x}", expected as u16, got as u16),
			));
		}
		Ok(())
	}

	pub fn skip_check_byte(this: &mut DataInputDelegate, expected: i8) -> JResult<()> {
		let got: i8 = this.read_byte()?;
		if got != expected {
			// Java `%x` on a negative `Byte` adds 2^8 (unsigned 8-bit value).
			return Err(JavaThrowable::new(
				&IO_EXCEPTION,
				format!("Expected: 0x{:08x}, got: 0x{:08x}", expected as u8, got as u8),
			));
		}
		Ok(())
	}

	pub fn skip_check_chunk_type_int(this: &mut DataInputDelegate, expected: i32, possible: i32) -> JResult<()> {
		let got: i32 = this.read_int()?;
		if got == possible {
			ExtDataInput::skip_check_chunk_type_int(this, expected, -1)?;
		} else if got != expected {
			return Err(JavaThrowable::new(
				&IO_EXCEPTION,
				format!("Expected: 0x{:08x}, got: 0x{:08x}", expected as u32, got as u32),
			));
		}
		Ok(())
	}

	/// The general contract of DataInput doesn't guarantee all the bytes requested will be skipped
	/// and failure can occur for many reasons. We override this to try harder to skip all the bytes
	/// requested (this is similar to DataInputStream's wrapper).
	///
	/// Java `@Override public final int skipBytes(int n)`; the base `DataInputDelegate::skip_bytes`
	/// dispatches here for the `ExtDataInput` kind.
	pub fn skip_bytes(this: &mut DataInputDelegate, n: i32) -> JResult<i32> {
		let mut total: i32 = 0;
		let mut cur: i32;

		loop {
			if !(total < n) {
				break;
			}
			// JAVA: `super.skipBytes(..)` — the base `DataInputDelegate.skipBytes` body
			// (`mDelegate.skipBytes(n)`), called directly so it does not re-dispatch to this override.
			cur = this.m_delegate.skip_bytes(n.wrapping_sub(total))?;
			if !(cur > 0) {
				break;
			}
			total = total.wrapping_add(cur);
		}
		Ok(total)
	}

	pub fn read_null_ended_string(this: &mut DataInputDelegate, mut length: i32, fixed: bool) -> JResult<JStr> {
		let mut string = JStrBuilder::new();
		loop {
			// Java `length-- != 0` (post-decrement).
			let old = length;
			length = length.wrapping_sub(1);
			if old == 0 {
				break;
			}
			let ch: i16 = this.read_short()?;
			if ch == 0 {
				break;
			}
			string.append_char(ch as u16);
		}
		if fixed {
			ExtDataInput::skip_bytes(this, length.wrapping_mul(2))?;
		}
		Ok(string.build())
	}
}
