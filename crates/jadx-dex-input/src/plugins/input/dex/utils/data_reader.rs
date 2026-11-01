// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/utils/DataReader.java

/// Java `DataReader.readU4(byte[] data, int pos)`: static, no checked exceptions.
/// Out-of-range `pos` panics like Java's ArrayIndexOutOfBoundsException (slice indexing).
pub fn read_u4(data: &[i8], pos: i32) -> i32 {
    let mut pos = pos;
    let b1 = data[pos as usize];
    pos = pos.wrapping_add(1);
    let b2 = data[pos as usize];
    pos = pos.wrapping_add(1);
    let b3 = data[pos as usize];
    pos = pos.wrapping_add(1);
    let b4 = data[pos as usize];
    ((b4 as i32) & 0xFF).wrapping_shl(24)
        | ((b3 as i32) & 0xFF).wrapping_shl(16)
        | ((b2 as i32) & 0xFF).wrapping_shl(8)
        | ((b1 as i32) & 0xFF)
}
