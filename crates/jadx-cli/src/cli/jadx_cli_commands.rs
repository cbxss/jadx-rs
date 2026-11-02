// Ported from jadx-cli/src/main/java/jadx/cli/JadxCLICommands.java

use std::cell::RefCell;

use jadx_core::core::utils::exceptions::jadx_args_validate_exception::new_string;
use jadx_java::java::exceptions;
use jadx_java::java::util::LinkedHashMap;
use jadx_java::java::{JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::cli::commands::command_plugins::CommandPlugins;
use crate::cli::commands::i_command::ICommand;
use crate::cli::j_commander_wrapper::JCommanderWrapper;
use crate::ext::jcommander::{JCommander, JCommanderBuilder};

// JAVA: `JCommander` / `JCommander.Builder` (com.beust.jcommander) are `crate::ext::jcommander`
// (PORTING.md "External libraries").

// Java `public class JadxCLICommands` has only static members (implicit default constructor, never
// instantiated), so they are free functions in this module.

thread_local! {
	/// Java `private static final Map<String, ICommand> COMMANDS_MAP = new LinkedHashMap<>()`, filled
	/// by the static block (see `static_init`). `ICommand` is not `Sync` (open trait objects) and
	/// jadx runs single-threaded, so the map lives in a `thread_local!` (same as `i_code_info.rs`).
	/// Values are `Shared` handles: the same command object is handed to JCommander
	/// (`addCommand`), which writes the parsed options into it, and `process` holds a command
	/// without borrowing the map.
	static COMMANDS_MAP: RefCell<LinkedHashMap<JStr, Shared<dyn ICommand>>> = RefCell::new(static_init());
}

/// Java `static { JadxCLICommands.register(new CommandPlugins()); }`.
///
/// Runs on first use of the map, after the map itself exists (Java runs the field initializer
/// before the static block). `register_into` does not touch the thread-local, so no re-entrance.
fn static_init() -> LinkedHashMap<JStr, Shared<dyn ICommand>> {
	let mut commands_map = LinkedHashMap::default();
	register_into(&mut commands_map, CommandPlugins::default());
	commands_map
}

/// Java `public static void register(ICommand command)`:
/// `COMMANDS_MAP.put(command.name(), command)`.
pub fn register(command: impl ICommand + 'static) {
	COMMANDS_MAP.with(|commands_map| register_into(&mut commands_map.borrow_mut(), command));
}

/// `COMMANDS_MAP.put(command.name(), command)` on an explicit map (used by the static block).
fn register_into(commands_map: &mut LinkedHashMap<JStr, Shared<dyn ICommand>>, command: impl ICommand + 'static) {
	commands_map.insert(command.name(), Shared::new(command).upcast(|a| a as _));
}

/// Java `public static void append(JCommander.Builder builder)`:
/// `COMMANDS_MAP.forEach(builder::addCommand)`.
pub fn append(builder: &mut JCommanderBuilder) {
	COMMANDS_MAP.with(|commands_map| {
		for (name, command) in commands_map.borrow().iter() {
			builder.add_command(name, command.clone().upcast(|a| a as _));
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
			// JAVA: jc.getCommands().get(parsedCommand): always present (parsedCommand is the name
			// of one of jc's commands).
			let sub_commander: &JCommander = jc.get_command(parsed_command).expect("NPE: subCommander");
			command.get_ref().process(jcw, sub_commander);
			true
		}
	}
}
