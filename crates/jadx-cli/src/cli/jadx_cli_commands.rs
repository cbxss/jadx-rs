// Ported from jadx-cli/src/main/java/jadx/cli/JadxCLICommands.java

use std::cell::RefCell;
use std::rc::Rc;

use jadx_core::core::utils::exceptions::jadx_args_validate_exception::new_string;
use jadx_java::java::exceptions;
use jadx_java::java::util::LinkedHashMap;
use jadx_java::java::{JStr, JStrBuilder};

use crate::cli::commands::command_plugins::CommandPlugins;
use crate::cli::commands::i_command::ICommand;
use crate::cli::j_commander_wrapper::JCommanderWrapper;
use crate::ext::jcommander::{JCommander, JCommanderBuilder};

// JAVA: `JCommander` / `JCommander.Builder` (com.beust.jcommander) have no TYPES.tsv row; the names
// are left unresolved, like in `i_command.rs` and `command_plugins.rs` (see guide_gaps).

// Java `public class JadxCLICommands` has only static members (implicit default constructor, never
// instantiated), so they are free functions in this module.

thread_local! {
	/// Java `private static final Map<String, ICommand> COMMANDS_MAP = new LinkedHashMap<>()`, filled
	/// by the static block (see `static_init`). `ICommand` is not `Sync` (open trait objects) and
	/// jadx runs single-threaded, so the map lives in a `thread_local!` (same as `i_code_info.rs`).
	/// Values are `Rc` so `process` can hold a command without borrowing the map.
	static COMMANDS_MAP: RefCell<LinkedHashMap<JStr, Rc<dyn ICommand>>> = RefCell::new(static_init());
}

/// Java `static { JadxCLICommands.register(new CommandPlugins()); }`.
///
/// Runs on first use of the map, after the map itself exists (Java runs the field initializer
/// before the static block). `register_into` does not touch the thread-local, so no re-entrance.
fn static_init() -> LinkedHashMap<JStr, Rc<dyn ICommand>> {
	let mut commands_map = LinkedHashMap::new();
	register_into(&mut commands_map, CommandPlugins::default());
	commands_map
}

/// Java `public static void register(ICommand command)`:
/// `COMMANDS_MAP.put(command.name(), command)`.
pub fn register(command: impl ICommand + 'static) {
	COMMANDS_MAP.with(|commands_map| register_into(&mut commands_map.borrow_mut(), command));
}

/// `COMMANDS_MAP.put(command.name(), command)` on an explicit map (used by the static block).
fn register_into(commands_map: &mut LinkedHashMap<JStr, Rc<dyn ICommand>>, command: impl ICommand + 'static) {
	commands_map.insert(command.name(), Rc::new(command));
}

/// Java `public static void append(JCommander.Builder builder)`:
/// `COMMANDS_MAP.forEach(builder::addCommand)`.
pub fn append(builder: &mut JCommanderBuilder) {
	COMMANDS_MAP.with(|commands_map| {
		for (name, command) in commands_map.borrow().iter() {
			todo!("JadxCLICommands.java:24: needs JCommander.Builder.addCommand(String, Object) (com.beust.jcommander not in TYPES.tsv)")
		}
	});
}

/// Java `public static boolean process(JCommanderWrapper jcw, JCommander jc, String parsedCommand)`.
///
/// `parsedCommand` is never null here: the only caller (`JCommanderWrapper.processCommands`)
/// returns early on a null parsed command.
pub fn process(jcw: &JCommanderWrapper, jc: &JCommander, parsed_command: &JStr) -> bool {
	let command = COMMANDS_MAP.with(|commands_map| commands_map.borrow().get(parsed_command).cloned());
	match command {
		None => {
			// JAVA: "Unknown command: " + parsedCommand + ". Expected one of: " + COMMANDS_MAP.keySet()
			let mut message = JStrBuilder::new();
			message.append_str("Unknown command: ");
			message.append(parsed_command);
			message.append_str(". Expected one of: ");
			message.append_str("[");
			COMMANDS_MAP.with(|commands_map| {
				for (i, key) in commands_map.borrow().keys().enumerate() {
					if i > 0 {
						message.append_str(", ");
					}
					message.append(key);
				}
			});
			message.append_str("]");
			exceptions::throw(new_string(Some(message.build())));
		}
		Some(command) => {
			let sub_commander: &JCommander =
				todo!("JadxCLICommands.java:32: needs JCommander.getCommands().get(parsedCommand) (com.beust.jcommander not in TYPES.tsv)");
			command.process(jcw, sub_commander);
			true
		}
	}
}
