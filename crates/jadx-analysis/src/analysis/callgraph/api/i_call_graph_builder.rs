// Ported from jadx-commons/jadx-analysis/src/main/java/jadx/analysis/callgraph/api/ICallGraphBuilder.java

use jadx_core::java::JStr;

use crate::analysis::callgraph::api::i_call_graph::ICallGraph;

/// Java `public interface ICallGraphBuilder` (TYPES.tsv: implementor `CallGraphBuilder`).
/// The fluent setters return `this` (`&mut dyn ICallGraphBuilder`).
pub trait ICallGraphBuilder {
	/// Java `ICallGraphBuilder includePackages(String pkgFilter)`.
	fn include_packages(&mut self, pkg_filter: &JStr) -> &mut dyn ICallGraphBuilder;

	/// Java `ICallGraphBuilder resolvedOnly(boolean resolved)`.
	fn resolved_only(&mut self, resolved: bool) -> &mut dyn ICallGraphBuilder;

	/// Java `ICallGraph build()`.
	fn build(&self) -> Box<dyn ICallGraph>;
}
