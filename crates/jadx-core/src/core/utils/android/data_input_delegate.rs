// Ported from jadx-core/src/main/java/jadx/core/utils/android/DataInputDelegate.java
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

// JAVA: `java.io.DataInput` has no counterpart in the frozen shared core yet; this file assumes
// `crate::java::io::DataInput` (a trait mirroring the JDK interface, methods returning `JResult`).
// Shared-core gap (reported): phase 4 must add `java::io::DataInput` to jadx-java with exactly the
// method names/signatures used below.
use crate::core::utils::android::ext_data_input::ExtDataInput;
use crate::java::io::DataInput;
use crate::java::{JResult, JStr};

/// Subclass kinds of the abstract `DataInputDelegate` (PORTING.md resolved question 2/5).
/// Abstract base: no `DataInputDelegate` variant.
pub enum DataInputDelegateKind {
	ExtDataInput,
}

/// @author Ryszard Wiśniewski "brut.alll@gmail.com"
pub struct DataInputDelegate {
	pub(crate) kind: DataInputDelegateKind,
	pub(crate) m_delegate: Box<dyn DataInput>, // JAVA: protected final
}

impl DataInputDelegate {
	/// Java `super(delegate)` from subclass constructors.
	pub(crate) fn new_kind(kind: DataInputDelegateKind, delegate: Box<dyn DataInput>) -> DataInputDelegate {
		DataInputDelegate { kind, m_delegate: delegate }
	}

	/// Virtual: `ExtDataInput` overrides it (`public final int skipBytes`), so dispatch on the kind
	/// (PORTING.md resolved question 5). A kind without an override would run the base body
	/// `self.m_delegate.skip_bytes(n)`.
	pub fn skip_bytes(&mut self, n: i32) -> JResult<i32> {
		match self.kind {
			DataInputDelegateKind::ExtDataInput => ExtDataInput::skip_bytes(self, n),
		}
	}

	// No subclass overrides the members below, so they are not dispatched on `kind`.

	pub fn read_unsigned_short(&mut self) -> JResult<i32> {
		self.m_delegate.read_unsigned_short()
	}

	pub fn read_unsigned_byte(&mut self) -> JResult<i32> {
		self.m_delegate.read_unsigned_byte()
	}

	pub fn read_utf(&mut self) -> JResult<JStr> {
		self.m_delegate.read_utf()
	}

	pub fn read_short(&mut self) -> JResult<i16> {
		self.m_delegate.read_short()
	}

	pub fn read_long(&mut self) -> JResult<i64> {
		self.m_delegate.read_long()
	}

	/// `DataInput.readLine()` returns null at end of input.
	pub fn read_line(&mut self) -> JResult<Option<JStr>> {
		self.m_delegate.read_line()
	}

	pub fn read_int(&mut self) -> JResult<i32> {
		self.m_delegate.read_int()
	}

	pub fn read_fully_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<()> {
		self.m_delegate.read_fully_byte_arr_int_int(b, off, len)
	}

	pub fn read_fully_byte_arr(&mut self, b: &mut [i8]) -> JResult<()> {
		self.m_delegate.read_fully_byte_arr(b)
	}

	pub fn read_float(&mut self) -> JResult<f32> {
		self.m_delegate.read_float()
	}

	pub fn read_double(&mut self) -> JResult<f64> {
		self.m_delegate.read_double()
	}

	pub fn read_char(&mut self) -> JResult<u16> {
		self.m_delegate.read_char()
	}

	pub fn read_byte(&mut self) -> JResult<i8> {
		self.m_delegate.read_byte()
	}

	pub fn read_boolean(&mut self) -> JResult<bool> {
		self.m_delegate.read_boolean()
	}
}

/// Java `implements DataInput`: every interface method delegates to the inherent method above.
impl DataInput for DataInputDelegate {
	fn skip_bytes(&mut self, n: i32) -> JResult<i32> {
		DataInputDelegate::skip_bytes(self, n)
	}

	fn read_unsigned_short(&mut self) -> JResult<i32> {
		DataInputDelegate::read_unsigned_short(self)
	}

	fn read_unsigned_byte(&mut self) -> JResult<i32> {
		DataInputDelegate::read_unsigned_byte(self)
	}

	fn read_utf(&mut self) -> JResult<JStr> {
		DataInputDelegate::read_utf(self)
	}

	fn read_short(&mut self) -> JResult<i16> {
		DataInputDelegate::read_short(self)
	}

	fn read_long(&mut self) -> JResult<i64> {
		DataInputDelegate::read_long(self)
	}

	fn read_line(&mut self) -> JResult<Option<JStr>> {
		DataInputDelegate::read_line(self)
	}

	fn read_int(&mut self) -> JResult<i32> {
		DataInputDelegate::read_int(self)
	}

	fn read_fully_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<()> {
		DataInputDelegate::read_fully_byte_arr_int_int(self, b, off, len)
	}

	fn read_fully_byte_arr(&mut self, b: &mut [i8]) -> JResult<()> {
		DataInputDelegate::read_fully_byte_arr(self, b)
	}

	fn read_float(&mut self) -> JResult<f32> {
		DataInputDelegate::read_float(self)
	}

	fn read_double(&mut self) -> JResult<f64> {
		DataInputDelegate::read_double(self)
	}

	fn read_char(&mut self) -> JResult<u16> {
		DataInputDelegate::read_char(self)
	}

	fn read_byte(&mut self) -> JResult<i8> {
		DataInputDelegate::read_byte(self)
	}

	fn read_boolean(&mut self) -> JResult<bool> {
		DataInputDelegate::read_boolean(self)
	}
}
