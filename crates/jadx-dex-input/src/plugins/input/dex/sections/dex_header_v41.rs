// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/sections/DexHeaderV41.java

use crate::plugins::input::dex::utils::data_reader::read_u4;
use jadx_java::java::JList;

// Java class `DexHeaderV41`: value type, identity equality (no equals/hashCode in Java).
// Fields are `private final int` (OWNERSHIP.tsv: i32, value).
pub struct DexHeaderV41 {
    file_size: i32,
    container_size: i32,
    header_offset: i32,
}

impl DexHeaderV41 {
    /// Java `public static @Nullable DexHeaderV41 readIfPresent(byte[] content)`.
    pub fn read_if_present(content: &[i8]) -> Option<DexHeaderV41> {
        let header_size = read_u4(content, 36);
        if header_size < 120 {
            return None;
        }
        let file_size = read_u4(content, 32);
        let container_size = read_u4(content, 112);
        let header_offset = read_u4(content, 116);
        Some(DexHeaderV41::new(file_size, container_size, header_offset))
    }

    /// Java `public static List<Integer> readSubDexOffsets(byte[] content, DexHeaderV41 header)`.
    pub fn read_sub_dex_offsets(content: &[i8], header: &DexHeaderV41) -> JList<i32> {
        let mut start: i32 = 0;
        let mut end: i32 = header.get_file_size();
        let limit: i32 = header.get_container_size().min(content.len() as i32);
        let mut list: JList<i32> = JList::new();
        loop {
            list.add(start);
            start = end;
            if start >= limit {
                break;
            }
            let next_file_size = read_u4(content, start.wrapping_add(32));
            end = start.wrapping_add(next_file_size);
        }
        list
    }

    /// Java `public DexHeaderV41(int fileSize, int containerSize, int headerOffset)`.
    pub fn new(file_size: i32, container_size: i32, header_offset: i32) -> DexHeaderV41 {
        DexHeaderV41 {
            file_size,
            container_size,
            header_offset,
        }
    }

    /// Java `public int getFileSize()`.
    pub fn get_file_size(&self) -> i32 {
        self.file_size
    }

    /// Java `public int getContainerSize()`.
    pub fn get_container_size(&self) -> i32 {
        self.container_size
    }

    /// Java `public int getHeaderOffset()`.
    pub fn get_header_offset(&self) -> i32 {
        self.header_offset
    }
}
