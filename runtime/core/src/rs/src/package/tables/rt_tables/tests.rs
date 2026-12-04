//! The tables of the run over the real writer and `RealCore`'s verbs, in RAM mapped into the host's device address space: the handle only inside a start, a row in memory,
//! the vacate of a module and of a service, and the sweep.
use super::*;
use crate::fake_platform::address_map::AddressMap;
use crate::package::core_api::REAL_CORE;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::FwMem;
use dkrt_abi::package::PackageId;
use dkrt_sdk::{E_CONTEXT, E_MISSING};
use dkrt_tables::{Quiet, Readers};
use std::boxed::Box;

pub(crate) const NAME: u32 = 0x7069_6e67;
pub(crate) const FIRST: u16 = 3;
pub(crate) const ROWS: u16 = 4;
pub(crate) const GRACE: u8 = 2;

/// The RAM a test table lies in: a word column and a 2-byte column whose row 0 is the gap row.
pub(crate) struct Ram {
    pub(crate) words: u32,
    pub(crate) tags: u32,
}

/// A table of `ROWS` rows over host RAM that `map` maps; the word column's vacant value is 0, the tag column's is the row after the table (0xaa 0xbb).
pub(crate) fn ram_table(map: &AddressMap, readers: u8, grace: u8) -> (ImageTable, Ram) {
    let words: &'static mut [u32] = Box::leak(std::vec![0u32; ROWS as usize].into_boxed_slice());
    let tags: &'static mut [u8] =
        Box::leak(std::vec![0, 0, 0, 0, 0, 0, 0, 0, 0xaa, 0xbb].into_boxed_slice());
    let ram = Ram {
        words: map.place(words.as_mut_ptr() as *mut u8, 4 * ROWS as usize),
        tags: map.place(tags.as_mut_ptr(), 2 * (ROWS as usize + 1)),
    };
    let desc = TableDesc::new(NAME, ROWS, FIRST, readers, 0, grace, &[4, 2]).unwrap();
    let mut columns = [ColumnMem::NONE; dkrt_tables::COLUMNS_MAX];
    columns[0] = ColumnMem::new(ram.words, 4, crate::package::tables::NO_ROW, 0);
    columns[1] = ColumnMem::new(ram.tags, 2, ROWS, 0);
    let rows: &'static mut [Row] =
        Box::leak(std::vec![Row::FREE; ROWS as usize].into_boxed_slice());
    (
        ImageTable {
            desc,
            rows,
            columns,
            fill: 0,
            vacate: 0,
        },
        ram,
    )
}

pub(crate) fn row(word: u32, tag: u8) -> [u8; 6] {
    let b = word.to_be_bytes();
    [b[0], b[1], b[2], b[3], tag, tag]
}

pub(crate) fn word(a: u32) -> u32 {
    unsafe { REAL_CORE.rd(a) }
}

const SERVICE: PackageId = PackageId(dkrt_abi::PROVIDER_BASE as u8);
const MODULE: PackageId = PackageId(0);

fn handle() -> u32 {
    let t = get().unwrap();
    t.begin_start(SERVICE);
    let h = REAL_CORE.table(NAME);
    t.end_start();
    assert!(h >= 0, "open: {h}");
    h as u32
}

#[test]
fn the_verbs_of_the_real_core_write_the_row_in_memory_and_a_vacate_puts_the_gap_back() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    let map = AddressMap::new();
    map.with_addresses(|| unsafe {
        // before the start no table is bound: nothing to open
        stop();
        assert_eq!(REAL_CORE.table(NAME), E_MISSING);
        let (t, ram) = ram_table(&map, Readers::UI | Readers::IRQ, 0);
        start([t]).unwrap();
        assert_eq!(
            REAL_CORE.table(NAME),
            E_CONTEXT,
            "a handle only inside start_in"
        );
        let h = handle();
        let module = MODULE.0 + 1;
        let at = REAL_CORE.table_add(h, module, 9, &row(0x4000_0000, 7));
        assert_eq!(at, FIRST as i32);
        assert_eq!(word(ram.words), 0x4000_0000, "the word column is written");
        assert_eq!(REAL_CORE.rd8(ram.tags + 0), 7, "and the tag column");
        assert_eq!(REAL_CORE.table_consumer(h, at as u32), module);
        assert_eq!(REAL_CORE.table_info(h).unwrap().leased, 1);

        // the module stops: its row is free at once and holds the vacant values
        let t = get().unwrap();
        assert_eq!(t.vacate(MODULE, false), 1);
        assert_eq!(word(ram.words), 0);
        assert_eq!(REAL_CORE.rd8(ram.tags), 0xaa);
        assert_eq!(REAL_CORE.table_consumer(h, at as u32), 0);
        assert_eq!(t.quiet(MODULE), Quiet::Yes);
        stop();
    });
}

#[test]
fn a_services_row_in_a_table_a_task_reads_is_free_after_the_grace_in_ui_passes() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    let map = AddressMap::new();
    map.with_addresses(|| unsafe {
        let (t, ram) = ram_table(&map, Readers::UI | Readers::TASK, GRACE);
        start([t]).unwrap();
        let h = handle();
        assert_eq!(
            REAL_CORE.table_add(h, MODULE.0 + 1, 1, &row(0x4000_0000, 1)),
            FIRST as i32
        );
        let t = get().unwrap();
        assert_eq!(t.vacate(SERVICE, true), 1);
        assert_eq!(
            word(ram.words),
            0,
            "the service's row holds the vacant value at once"
        );
        assert_eq!(t.quiet(SERVICE), Quiet::Wait);
        // the runtime's pass: the clock counts, the sweep frees what is idle
        for pass in 1..=GRACE {
            t.clock().pass();
            let freed = t.sweep();
            assert_eq!(freed, (pass == GRACE) as u32, "pass {pass}");
        }
        assert_eq!(t.quiet(SERVICE), Quiet::Yes);
        stop();
    });
}
