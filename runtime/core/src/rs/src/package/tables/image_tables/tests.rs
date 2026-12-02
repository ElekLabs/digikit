//! The reading of the image's descriptors over a big-endian memory: a descriptor with its columns, platform functions and row-state reserve, and the descriptors the runtime refuses.
use super::*;
use crate::package::tables::BeMem;
use std::boxed::Box;
use std::vec::Vec;

const NAME: u32 = 0x1234_5678;
const COLUMN: (u32, u16, u16, u32) = (0x4700_0000, 4, 0x8000, 0xdead_beef);
const AT: u32 = 0x4800_0000;
const STATE: u32 = 0x4800_1000;

/// A flashed descriptor (`dk_table_desc`) at `AT` with its columns behind it: 4 rows from number 9, UI and task readers, shared, grace 3, both platform functions.
fn descriptor(state: u32, columns: &[(u32, u16, u16, u32)]) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&0x444b_5054u32.to_be_bytes());
    b.extend_from_slice(&NAME.to_be_bytes());
    b.extend_from_slice(&[0, 4, 0, 9, 2 | 1, columns.len() as u8, 1, 3]);
    b.extend_from_slice(&0x4000_1000u32.to_be_bytes());
    b.extend_from_slice(&0x4000_1010u32.to_be_bytes());
    b.extend_from_slice(&(AT + 32).to_be_bytes());
    b.extend_from_slice(&state.to_be_bytes());
    for (base, stride, row, word) in columns {
        b.extend_from_slice(&base.to_be_bytes());
        b.extend_from_slice(&stride.to_be_bytes());
        b.extend_from_slice(&row.to_be_bytes());
        b.extend_from_slice(&word.to_be_bytes());
    }
    b
}

fn rows(_: u32, n: usize) -> &'static mut [Row] {
    Box::leak(std::vec![Row::FREE; n].into_boxed_slice())
}

/// The memory with `bytes` at `AT`; the `tables` entry names it.
fn read_bytes(bytes: Vec<u8>) -> Result<Option<ImageTable>, TableError> {
    let mem = BeMem::new();
    mem.load(AT, &bytes);
    let entry = [1u32, AT];
    unsafe { read(&mem, entry.as_ptr(), rows).map(|t| t.into_iter().next().unwrap()) }
}

#[test]
fn a_descriptor_is_read_with_its_columns_functions_and_row_state_from_firmware_memory() {
    let t = read_bytes(descriptor(STATE, &[COLUMN, (0x4700_0100, 2, 0xffff, 0)]))
        .unwrap()
        .unwrap();
    assert_eq!(
        (
            t.desc.name(),
            t.desc.capacity(),
            t.desc.first(),
            t.desc.columns()
        ),
        (NAME, 4, 9, 2)
    );
    assert!(t.desc.shared() && t.desc.readers().has_task() && t.desc.grace() == 3);
    assert_eq!(t.rows.len(), 4, "a row of state for each row of the table");
    assert_eq!((t.fill, t.vacate), (0x4000_1000, 0x4000_1010));
    assert_eq!(t.columns[0].stride(), 4);
    assert_eq!(t.columns[0].vacant_at(), None, "0x8000 is no vacant row");
    assert_eq!(
        t.columns[1].vacant_at(),
        Some(0x4700_0100 - 2),
        "0xffff is the row before the table"
    );
}

#[test]
fn an_entry_with_no_descriptor_has_no_table_and_a_count_is_all_the_runtime_reads() {
    let mem = BeMem::new();
    let none = [0u32];
    let tables = unsafe { read(&mem, none.as_ptr(), rows).unwrap() };
    assert_eq!(tables.iter().flatten().count(), 0);
}

#[test]
fn a_descriptor_the_runtime_cannot_use_is_refused() {
    assert!(read_bytes(descriptor(STATE, &[COLUMN])).is_ok());
    let bad = |edit: &dyn Fn(&mut Vec<u8>)| {
        let mut d = descriptor(STATE, &[COLUMN]);
        edit(&mut d);
        read_bytes(d).err()
    };
    let refused = Some(TableError::BadDesc);
    assert_eq!(
        read_bytes(descriptor(0, &[COLUMN])).err(),
        refused,
        "no row-state reserve"
    );
    assert_eq!(
        read_bytes(descriptor(STATE + 2, &[COLUMN])).err(),
        refused,
        "a reserve that is not word aligned"
    );
    assert_eq!(bad(&|d| d[0] = 0), refused, "no magic");
    assert_eq!(bad(&|d| d[13] = 0), refused, "no column");
    assert_eq!(
        bad(&|d| d[13] = 9),
        refused,
        "more columns than a table has"
    );
    assert_eq!(
        bad(&|d| d[8..10].copy_from_slice(&[0, 0])),
        refused,
        "no rows"
    );
    assert_eq!(bad(&|d| d[12] = 0), refused, "no reader class");
    // more descriptors than the runtime holds, and a descriptor that is not word aligned
    let mem = BeMem::new();
    let many: Vec<u32> = std::iter::once(dkrt_tables::TABLES_MAX as u32 + 1)
        .chain(std::iter::repeat_n(AT, dkrt_tables::TABLES_MAX + 1))
        .collect();
    assert!(matches!(
        unsafe { read(&mem, many.as_ptr(), rows) },
        Err(TableError::Full)
    ));
    assert!(matches!(
        unsafe { read(&mem, [1u32, AT + 2].as_ptr(), rows) },
        Err(TableError::BadDesc)
    ));
}
