// Ported from jadx-cli/src/main/java/jadx/cli/commands/ICommand.java

use jadx_java::java::JStr;

use crate::cli::j_commander_wrapper::JCommanderWrapper;
use crate::ext::jcommander::{JCommander, JCommanderBuilder};

/// Java `interface ICommand`: a sub-command of the jadx CLI.
///
/// Implementors (`CommandPlugins`, ...) are open, so this is a trait (PORTING.md: interface with
/// open impls -> `trait`). Both members are abstract; the trait has no defaults.
pub trait ICommand {
    /// Java `String name()`.
    fn name(&self) -> JStr;

    /// Java `void process(JCommanderWrapper jcw, JCommander subCommander)`.
    ///
    /// `JCommander` (`com.beust.jcommander.JCommander`) is an external library type with no row in
    /// `TYPES.tsv` and no Rust mapping yet. A trait declaration has no body to hold a `todo!`, and
    /// inventing a placeholder type would be a guessed stub, so the name stays unresolved and the
    /// gap is recorded in guide_gaps. Gap marker (batch rule form):
    /// todo!("ICommand.java:9: needs a Rust type for com.beust.jcommander.JCommander (no TYPES.tsv row)")
    /// JAVA: com.beust.jcommander.JCommander — unresolved (see guide_gaps).
    fn process(&self, jcw: &JCommanderWrapper, sub_commander: &JCommander);
}
