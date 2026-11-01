// Ported from jadx-cli/src/main/java/jadx/cli/commands/ICommand.java

use jadx_java::java::JStr;

use crate::cli::j_commander_wrapper::JCommanderWrapper;
use crate::ext::jcommander::{JCommander, JCommanderObject};

/// Java `interface ICommand`: a sub-command of the jadx CLI.
///
/// Implementors (`CommandPlugins`, ...) are open, so this is a trait (PORTING.md: interface with
/// open impls -> `trait`). Both members are abstract; the trait has no defaults.
///
/// Supertrait `JCommanderObject`: a command object is handed to JCommander (`addCommand`), which
/// reads its `@Parameter` fields reflectively (PORTING.md "External libraries").
pub trait ICommand: JCommanderObject {
    /// Java `String name()`.
    fn name(&self) -> JStr;

    /// Java `void process(JCommanderWrapper jcw, JCommander subCommander)`.
    ///
    /// `JCommander` is `crate::ext::jcommander::JCommander` (PORTING.md "External libraries").
    fn process(&self, jcw: &JCommanderWrapper, sub_commander: &JCommander);
}
