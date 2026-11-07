// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/utils/DataReader.java

use jadx_java::java::lang::aget;

/// Java `DataReader.readU4(byte[] data, int pos)`: static, no checked exceptions.
/// JAVA: `data[pos++]` / `data[pos]` (DataReader.java:6-9) index a `byte[]`, so an out-of-range
/// `pos` (either direction) throws ArrayIndexOutOfBoundsException.
pub fn read_u4(data: &[i8], pos: i32) -> i32 {
    let mut pos = pos;
    let b1 = *aget(data, pos);
    pos = pos.wrapping_add(1);
    let b2 = *aget(data, pos);
    pos = pos.wrapping_add(1);
    let b3 = *aget(data, pos);
    pos = pos.wrapping_add(1);
    let b4 = *aget(data, pos);
    ((b4 as i32) & 0xFF).wrapping_shl(24)
        | ((b3 as i32) & 0xFF).wrapping_shl(16)
        | ((b2 as i32) & 0xFF).wrapping_shl(8)
        | ((b1 as i32) & 0xFF)
}
