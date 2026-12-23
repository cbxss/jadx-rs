//! `JArc<T>`: `std::sync::Arc<T>` whose reference counts are updated without locked instructions
//! while the process runs its Java code on one thread. Not a Java type.
//!
//! The port copies and drops Java references (strings, types, attributes) all the time, and
//! decompiles on one thread, so nearly every atomic read-modify-write of an `Arc` count is
//! uncontended; together they took 17-19% of the CPU time of a run. Like libstdc++'s `shared_ptr`
//! (`__libc_single_threaded`), a `JArc` looks at a process-wide flag and uses a plain load and
//! store when no second thread can touch a count.
//!
//! - The flag is off by default (counts are ordinary `Arc` counts, as in tests and library use).
//!   Only the `jadx-rs` binary turns it on (`enter_single_threaded`), on its Java main thread.
//! - [`leave_single_threaded`] turns it off for good. `java.lang.Thread.start` calls it before it
//!   spawns, so Java threads always see atomic counts. The output writer thread
//!   (`jadx-core` `output_writer.rs`) is not a Java thread: it only gets plain owned data
//!   (`PathBuf`, `Vec<u8>`) and never touches a `JArc`, so it does not turn the flag off.
//! - A `JArc` is a real `Arc` (same allocation, same coercions, `Weak` works). The fast path finds
//!   the strong and weak counts in front of the value, where `Arc` keeps them (`ArcInner` is
//!   `repr(C)`: strong, weak, value). `std` does not promise that layout, so
//!   `enter_single_threaded` checks it on live `Arc`s first and leaves the flag off if it differs.

use std::alloc::Layout;
use std::fmt;
use std::mem::ManuallyDrop;
use std::ops::Deref;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Weak};

static SINGLE_THREADED: AtomicBool = AtomicBool::new(false);

/// Bytes of the two counts in front of the value (for a value alignment up to this).
const COUNTS: usize = 2 * std::mem::size_of::<usize>();

/// Whether counts (and `Shared` borrow flags) may be updated without locked instructions.
#[inline(always)]
pub(crate) fn single_threaded() -> bool {
	SINGLE_THREADED.load(Ordering::Relaxed)
}

/// Switches to unlocked counts, if this `std` lays out `Arc` as expected.
///
/// # Safety
/// Until [`leave_single_threaded`] is called, only the calling thread may clone, drop, upgrade or
/// borrow any `JArc` / `Shared` (including ones inside statics) of this process.
pub unsafe fn enter_single_threaded() {
	if arc_layout_as_expected() {
		SINGLE_THREADED.store(true, Ordering::Relaxed);
	}
}

/// Back to atomic counts for the rest of the process. Called by the thread that called
/// `enter_single_threaded`, before it starts a thread that may touch a `JArc`; starting the thread
/// orders the plain updates made so far before everything that thread does.
pub fn leave_single_threaded() {
	SINGLE_THREADED.store(false, Ordering::Relaxed);
}

/// Checks on live objects that the counts are where `counts` reads them.
fn arc_layout_as_expected() -> bool {
	fn check<T: ?Sized>(a: Arc<T>, value_size: usize) -> bool {
		if std::mem::size_of_val(&*a) != value_size {
			return false;
		}
		let clones = [a.clone(), a.clone()];
		let weak = [Arc::downgrade(&a), Arc::downgrade(&a), Arc::downgrade(&a), Arc::downgrade(&a)];
		// SAFETY: reads the two words in front of the value. Every `std` so far keeps its counts
		// there (`Arc::from_raw` needs them at a fixed place); this check is for their order.
		let ok = unsafe {
			let (strong, w) = counts(&a);
			strong.load(Ordering::Relaxed) == 3 && w.load(Ordering::Relaxed) == 5
		};
		drop((clones, weak));
		ok
	}
	check::<u64>(Arc::new(7), 8)
		&& check::<[u8]>(Arc::from(&[1u8, 2, 3][..]), 3)
		&& check::<dyn fmt::Debug>(Arc::new(5u32), 4)
}

/// The strong and weak counts of `a`.
///
/// # Safety
/// `Arc` must keep them in front of the value (`arc_layout_as_expected`), and the value's
/// alignment must be at most `COUNTS` (checked by the `JArc` constructors).
#[inline(always)]
unsafe fn counts<T: ?Sized>(a: &Arc<T>) -> (&AtomicUsize, &AtomicUsize) {
	let value = Arc::as_ptr(a).cast::<u8>();
	// SAFETY: per the contract; `Arc::as_ptr` keeps the provenance of the whole allocation.
	unsafe {
		let strong = value.sub(COUNTS).cast::<AtomicUsize>();
		(&*strong, &*strong.add(1))
	}
}

/// See the module docs.
#[repr(transparent)]
pub struct JArc<T: ?Sized>(ManuallyDrop<Arc<T>>);

impl<T> JArc<T> {
	const ALIGN_OK: () = assert!(std::mem::align_of::<T>() <= COUNTS, "JArc value alignment");

	#[inline]
	pub fn new(v: T) -> Self {
		let () = Self::ALIGN_OK;
		JArc(ManuallyDrop::new(Arc::new(v)))
	}

	pub fn new_cyclic(f: impl FnOnce(&Weak<T>) -> T) -> Self {
		let () = Self::ALIGN_OK;
		JArc(ManuallyDrop::new(Arc::new_cyclic(f)))
	}
}

impl JArc<[u8]> {
	/// A new `len`-byte slice that `init` fills in place.
	///
	/// # Safety
	/// `init` must initialize all `len` bytes at the pointer it gets. The pointer is aligned for
	/// `u64` (the value follows the two counts).
	#[inline]
	pub unsafe fn new_slice_with(len: usize, init: impl FnOnce(*mut u8)) -> Self {
		let a = Arc::<[u8]>::new_uninit_slice(len);
		// `Arc::get_mut` would do, but it takes a lock on the weak count; `a` is new, so unshared.
		init(Arc::as_ptr(&a).cast::<u8>().cast_mut());
		// SAFETY: `init` wrote every byte.
		JArc(ManuallyDrop::new(unsafe { a.assume_init() }))
	}
}

impl<T: ?Sized> JArc<T> {
	#[inline]
	pub fn into_arc(this: Self) -> Arc<T> {
		let mut this = ManuallyDrop::new(this);
		// SAFETY: `this` is never dropped or used again.
		unsafe { ManuallyDrop::take(&mut this.0) }
	}

	/// Takes over `a`. Only for an `Arc` from `into_arc` (possibly coerced), whose alignment a
	/// constructor checked, or one of alignment at most 16.
	#[inline]
	pub fn from_arc(a: Arc<T>) -> Self {
		assert!(std::mem::align_of_val(&*a) <= COUNTS, "JArc value alignment");
		JArc(ManuallyDrop::new(a))
	}

	#[inline]
	pub fn ptr_eq(a: &Self, b: &Self) -> bool {
		Arc::ptr_eq(&a.0, &b.0)
	}

	#[inline]
	pub fn as_ptr(this: &Self) -> *const T {
		Arc::as_ptr(&this.0)
	}

	#[inline]
	pub fn get_mut(this: &mut Self) -> Option<&mut T> {
		Arc::get_mut(&mut this.0)
	}

	#[inline]
	pub fn downgrade(this: &Self) -> Weak<T> {
		Arc::downgrade(&this.0)
	}

	#[cold]
	#[inline(never)]
	fn drop_last(&mut self) {
		// SAFETY: called once, from `drop`, with the flag on (so the layout was checked and no
		// other thread touches the counts) and the strong count at 1.
		unsafe {
			let (_, weak) = counts(&self.0);
			if weak.load(Ordering::Relaxed) != 1 {
				// `Weak` handles exist: `Arc` does the rest.
				ManuallyDrop::drop(&mut self.0);
				return;
			}
			let value = Arc::as_ptr(&self.0).cast_mut();
			let (strong, _) = counts(&self.0);
			strong.store(0, Ordering::Relaxed);
			let layout = Layout::new::<[usize; 2]>()
				.extend(Layout::for_value(&*value))
				.expect("layout of a live allocation")
				.0
				.pad_to_align();
			// Frees the allocation even when the value's `drop` unwinds, as `Arc` does.
			struct Free(*mut u8, Layout);
			impl Drop for Free {
				fn drop(&mut self) {
					// SAFETY: `Arc` allocated the counts and the value as one block of the global
					// allocator with this layout; nothing references it any more.
					unsafe { std::alloc::dealloc(self.0, self.1) };
				}
			}
			let _free = Free(value.cast::<u8>().sub(COUNTS), layout);
			std::ptr::drop_in_place(value);
		}
	}
}

impl<T: ?Sized> Clone for JArc<T> {
	#[inline]
	fn clone(&self) -> Self {
		if single_threaded() {
			// SAFETY: the flag is only on after the layout check, and then only this thread
			// touches the counts.
			let strong = unsafe { counts(&self.0).0 };
			let n = strong.load(Ordering::Relaxed);
			if n > isize::MAX as usize {
				// As `Arc::clone`: leaked clones must not overflow the count.
				std::process::abort();
			}
			strong.store(n + 1, Ordering::Relaxed);
			// SAFETY: the count was raised for this second handle.
			return JArc(unsafe { std::ptr::read(&self.0) });
		}
		JArc(ManuallyDrop::new(Arc::clone(&self.0)))
	}
}

impl<T: ?Sized> Drop for JArc<T> {
	#[inline]
	fn drop(&mut self) {
		if single_threaded() {
			// SAFETY: as in `clone`.
			let strong = unsafe { counts(&self.0).0 };
			let n = strong.load(Ordering::Relaxed);
			if n != 1 {
				strong.store(n - 1, Ordering::Relaxed);
			} else {
				self.drop_last();
			}
			return;
		}
		// SAFETY: dropped once, here.
		unsafe { ManuallyDrop::drop(&mut self.0) }
	}
}

impl<T: ?Sized> Deref for JArc<T> {
	type Target = T;
	#[inline(always)]
	fn deref(&self) -> &T {
		&self.0
	}
}

impl Default for JArc<[u8]> {
	#[inline]
	fn default() -> Self {
		JArc(ManuallyDrop::new(Arc::default()))
	}
}

/// As `Arc<T: Eq>`: the same allocation is equal without looking at the value.
impl<T: ?Sized + Eq> PartialEq for JArc<T> {
	#[inline]
	fn eq(&self, other: &Self) -> bool {
		JArc::ptr_eq(self, other) || **self == **other
	}
}

impl<T: ?Sized + Eq> Eq for JArc<T> {}

#[cfg(test)]
mod tests {
	use super::*;
	use std::cell::Cell;
	use std::sync::Mutex;

	/// The flag is process-wide and other tests of this binary run on other threads, so these
	/// tests never turn it on: they check the layout and the unlocked paths on local objects.
	static LOCK: Mutex<()> = Mutex::new(());

	#[test]
	fn std_arc_layout() {
		let _g = LOCK.lock();
		assert!(arc_layout_as_expected());
		assert_eq!(std::mem::size_of::<Option<JArc<[u8]>>>(), 16);
	}

	struct CountDrops<'a>(&'a Cell<u32>);
	impl Drop for CountDrops<'_> {
		fn drop(&mut self) {
			self.0.set(self.0.get() + 1);
		}
	}

	#[test]
	fn drop_last_drops_and_frees_once() {
		let drops = Cell::new(0);
		let mut a = ManuallyDrop::new(JArc::new(CountDrops(&drops)));
		a.drop_last();
		assert_eq!(drops.get(), 1);
		// with a `Weak` left, `Arc` keeps the allocation until it goes
		let mut b = ManuallyDrop::new(JArc::new(CountDrops(&drops)));
		let w = JArc::downgrade(&b);
		b.drop_last();
		assert_eq!(drops.get(), 2);
		assert!(w.upgrade().is_none());
	}

	#[test]
	fn drop_last_of_slice_and_dyn() {
		// SAFETY: every byte is written.
		let mut s = ManuallyDrop::new(unsafe { JArc::new_slice_with(5, |p| std::ptr::write_bytes(p, 7, 5)) });
		assert_eq!(&**s, &[7u8; 5]);
		s.drop_last();
		let drops = Cell::new(0);
		trait T {}
		impl T for CountDrops<'_> {}
		let d = JArc::into_arc(JArc::new(CountDrops(&drops)));
		let d: Arc<dyn T + '_> = d;
		let mut d = ManuallyDrop::new(JArc::from_arc(d));
		d.drop_last();
		assert_eq!(drops.get(), 1);
	}

	#[test]
	fn atomic_mode_is_plain_arc() {
		let drops = Cell::new(0);
		let a = JArc::new(CountDrops(&drops));
		let b = a.clone();
		assert!(JArc::ptr_eq(&a, &b));
		drop(a);
		assert_eq!(drops.get(), 0);
		drop(b);
		assert_eq!(drops.get(), 1);
	}
}
