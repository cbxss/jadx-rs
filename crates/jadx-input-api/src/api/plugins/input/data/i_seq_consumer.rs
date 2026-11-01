// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/ISeqConsumer.java

/// Java `public interface ISeqConsumer<T> extends Consumer<T>`.
///
/// "Sequence consumer" allows getting count of elements available.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity`; implementor `ListConsumer`
/// (`jadx.api.plugins.input.data.impl.ListConsumer`).
///
/// The supertrait `java.util.function.Consumer<T>` is a JDK type with no entry in TYPES.tsv or the
/// shared core, so its single abstract method `accept(T)` is declared here directly (inherited
/// members are part of this trait's surface). `Consumer.andThen` (a default JDK method, not
/// overridden here) is not carried over.
pub trait ISeqConsumer<T> {
	/// Java `void accept(T t)` (abstract, inherited from `Consumer<T>`).
	/// `&mut self`: implementors (e.g. `ListConsumer`) mutate their state.
	fn accept(&mut self, t: T);

	/// Java `default void init(int count)`: no-op implementation.
	#[allow(unused_variables)]
	fn init(&mut self, count: i32) {
		// no-op implementation
	}
}
