//! Port of jadx jadx-cli (see PORTING.md).
#![allow(dead_code, unused_imports, unused_variables)]

// Java's `System.out` and `System.err` are `PrintStream`s: a write that fails (stdout closed
// by `jadx ... | head`, a full disk) is ignored, and jadx carries on. std's macros of these
// names panic instead, so in this crate `print!`, `println!` and `eprintln!` are the ones
// below (declared before the modules, which puts them in scope in all of them).
macro_rules! print {
	($($arg:tt)*) => {{
		use ::std::io::Write as _;
		let _ = ::std::write!(::std::io::stdout(), $($arg)*);
	}};
}

macro_rules! println {
	($($arg:tt)*) => {{
		use ::std::io::Write as _;
		let _ = ::std::writeln!(::std::io::stdout(), $($arg)*);
	}};
}

macro_rules! eprintln {
	($($arg:tt)*) => {{
		use ::std::io::Write as _;
		let _ = ::std::writeln!(::std::io::stderr(), $($arg)*);
	}};
}

pub mod cli;
pub mod ext;
