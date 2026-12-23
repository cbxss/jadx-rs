class Names {
	static int sum(int[] values, int limit) {
		int total = 0;
		for (int value : values) {
			total += value;
		}
		return Math.min(total, limit);
	}
}
