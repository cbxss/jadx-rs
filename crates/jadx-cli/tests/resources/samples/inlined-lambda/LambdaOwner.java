import java.util.function.BiFunction;
import java.util.function.Function;
import java.util.function.Supplier;

// Depends on LambdaHelper so that it is generated (and unloaded) before LambdaUser.
class LambdaOwner {
	// compiled class has ACC_SYNTHETIC on accessor$* (as the Scala 3 compiler emits them)
	static Function<String, String> accessor$one(String prefix, int count) {
		return s -> {
			StringBuilder sb = new StringBuilder(prefix);
			for (int i = 0; i < count; i++) {
				sb.append(s);
			}
			return sb.toString();
		};
	}

	static BiFunction<String, String, Supplier<String>> accessor$nested(Object a, Object b) {
		return (x, y) -> {
			String joined = x + a + y;
			return () -> LambdaHelper.join(joined, b);
		};
	}
}
