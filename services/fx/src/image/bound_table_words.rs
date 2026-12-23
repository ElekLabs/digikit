//! The word map of the bound table of the effect pages.

/// Words of the table (byte offsets / 4); the value indices are bytes from byte 80. Words 0 to `IMAGE_WORDS` - 1 are made from the device facts (`DeviceFacts`: the indices and
/// the device numbers), the service's own constants and the parameter codes of the blocks of `rows_info`; the words 10, 11 and 49 to 60 held firmware addresses once and are 0:
/// the service names the firmware and the port file resolves it (`bind` puts the two stock list words of the hooks' builder into 10 and 11); the words that point at state (the
/// rows, the list, the counters) and the three computed words are this service's (`bind_table`): the state lives in this file's bss, next to the hooks that use it.
pub(crate) mod w {
    pub const MAGIC: usize = 0;
    pub const DEVICE: usize = 2;
    pub const ROWS: usize = 3;
    pub const ROW_SIZE: usize = 4;
    pub const FIRST: usize = 5;
    pub const PAGES: usize = 6;
    pub const LIST: usize = 7;
    pub const LIST_CAP: usize = 8;
    pub const COUNT: usize = 9;
    pub const STOCK: usize = 10;
    pub const STOCK_N: usize = 11;
    pub const P_FIRST: usize = 12;
    pub const KNOB_ROWS: usize = 13; // parameter rows for each effect row: 7 knobs and MIX
    pub const ARRAY_OFF: usize = 14;
    pub const VALUES_N: usize = 15;
    pub const TPL_PERCENT: usize = 16;
    pub const TPL_BIPOLAR: usize = 17;
    pub const TPL_MIX: usize = 18;
    pub const KIT_PTR: usize = 19;
    pub const INDICES: usize = 80; // bytes
    pub const IDS: usize = 28; // byte 112: address of the effect IDs of the rows (halfwords)
    pub const DEFS: usize = 29; // the default raw values (halfwords, one for each value index)
    pub const MARK_INDEX: usize = 37; // byte 148: the array index of the mark, and its value (word 38)
    pub const MARK_VALUE: usize = 38;
    pub const LAST_LOAD: usize = 30;
    pub const NLOAD: usize = 31;
    pub const NSAVE: usize = 32;
    pub const LAST_SAVE: usize = 33;
    pub const LOAD_SRC: usize = 34;
    pub const SAVE_DST: usize = 35;
    pub const NINIT: usize = 36;
    pub const SEND_CELLS: usize = 39;
    pub const SEND_ROW: usize = 40;
    pub const SEND_COUNT: usize = 41;
    pub const P_SEND: usize = 42; // the parameter code of send cell 0; cell c is + c
    pub const SEND_IDX: usize = 43; // the Sound array index of send cell 0 and 1
    pub const SEND_TEMPLATE: usize = 45;
    pub const SOUND_OFF: usize = 46;
    pub const SOUND_STRIDE: usize = 47;
    pub const NSOUND: usize = 48;
    // words 49 to 60 were the return addresses and the stock key list (version 3); 61 to 63 are three device numbers
    pub const TRACK_PAGE: usize = 61;
    pub const TAIL: usize = 62;
    pub const STORE_OFF: usize = 63;
    // computed by `bind_table`
    pub const ROWS_N: usize = 64; // effect rows with values in the kit (VALUES_N / 8)
    pub const ID_OFF: usize = 65; // byte offset of the first effect ID in the storage record (STORE_OFF + 2 * VALUES_N)
    pub const MARK_OFF: usize = 66; // byte offset of the mark in the array (2 * MARK_INDEX)
}
