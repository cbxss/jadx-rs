import java.util.function.BiFunction;
import java.util.function.Function;
import java.util.function.Supplier;

public class LambdaUser {
	public String repeat(String title, int times) {
		Function<String, String> f = LambdaOwner.accessor$one(title, times);
		return f.apply(title) + times;
	}

	public String same(Object value) {
		BiFunction<String, String, Supplier<String>> f = LambdaOwner.accessor$nested(value, value);
		return f.apply("a", "b").get() + value;
	}
}
