// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/sections/DexConsts.java

// Java class `DexConsts` has only static members: no struct, no instance state.
// Java `byte[]` maps to `[i8; N]` (OWNERSHIP.tsv: byte[] -> i8 elements).

pub const DEX_FILE_MAGIC: [i8; 4] = [0x64, 0x65, 0x78, 0x0a]; // 'dex\n'

pub const ZIP_FILE_MAGIC: [i8; 4] = [0x50, 0x4B, 0x03, 0x04];

pub const MAX_MAGIC_SIZE: i32 = 4;

pub const ENDIAN_CONSTANT: i32 = 0x12345678;

pub const NO_INDEX: i32 = -1;
