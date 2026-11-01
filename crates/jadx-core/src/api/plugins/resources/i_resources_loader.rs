// Ported from jadx-core/src/main/java/jadx/api/plugins/resources/IResourcesLoader.java

use crate::api::plugins::resources::i_res_container_factory::IResContainerFactory;
use crate::api::plugins::resources::i_res_table_parser_provider::IResTableParserProvider;
use crate::ir::Shared;

/// Java `public interface IResourcesLoader`.
///
/// Interface with an open implementor (`ResourcesLoader`, TYPES.tsv `implementors` column), so it
/// is a `trait` (PORTING.md: interface with open impls -> `trait`). TYPES.tsv: scope `value`,
/// equality `identity`, empty Rust column, so the parameters that the implementor stores are
/// `Shared<dyn ..>` handles (PORTING.md rule 9, same shape as `ICodeCache::add`).
///
/// The interface declares no default bodies, so both methods are required.
///
/// Mutation: both methods append to the implementor's lists, so they take `&mut self`. Callers reach
/// the object through `Shared::get()` (PORTING.md shared-core table).
pub trait IResourcesLoader {
	/// Java `void addResContainerFactory(IResContainerFactory resContainerFactory)`.
	/// The factory is stored by the implementor, so it is taken by value (owned handle).
	fn add_res_container_factory(&mut self, res_container_factory: Shared<dyn IResContainerFactory>);

	/// Java `void addResTableParserProvider(IResTableParserProvider resTableParserProvider)`.
	/// The provider is stored by the implementor, so it is taken by value (owned handle).
	fn add_res_table_parser_provider(
		&mut self,
		res_table_parser_provider: Shared<dyn IResTableParserProvider>,
	);
}
