//! The real row writer over a `FakeCore`'s memory: the order of the writes (fill publishes last, vacate hides first), the mask, the vacant values, the platform's own functions
//! and the module-range check (T5).
use super::*;
use dkrt_abi::package::PackageId;
use dkrt_tables::{PlatformTable, Readers, Row, RowId};
use dkrt_test_support::{FakeCore, ServiceCall};

const NAME: u32 = 0x7461_626c;
const FIRST: u16 = 7;
const ROWS: u16 = 4;
/// The row after the last of the 2-byte column is its gap row.
const GAP: [u8; 2] = [0xaa, 0xbb];
const WORDS: u32 = 0x1000;
const TAGS: u32 = 0x2000;
const MODULE: core::ops::Range<u32> = 0x8000..0x9000;

struct Modules;
impl ModuleMemory for Modules {
    fn holds(&self, word: u32) -> bool {
        MODULE.contains(&word)
    }
}

/// The mask of the host fake: the core's counter of open masks.
struct HostMask<'a>(&'a FakeCore);
impl IrqMask for HostMask<'_> {
    fn mask(&self) -> u32 {
        self.0.host.mask_irq()
    }
    fn restore(&self, sr: u32) {
        self.0.host.restore_irq(sr)
    }
}

fn desc(readers: u8) -> TableDesc {
    TableDesc::new(NAME, ROWS, FIRST, readers, 0, 0, &[4, 2]).unwrap()
}

fn columns() -> [ColumnMem; 2] {
    [
        // a null pointer: the vacant word repeated
        ColumnMem::new(WORDS, 4, crate::package::tables::NO_ROW, 0),
        // the gap row of the image: the row after the table's last
        ColumnMem::new(TAGS, 2, ROWS, 0),
    ]
}

fn writer<'a>(
    core: &'a FakeCore,
    d: &TableDesc,
    fill: u32,
    vacate: u32,
) -> MaskedRows<'a, FakeCore, Modules, HostMask<'a>> {
    unsafe {
        use dkrt_abi::mem::FwMem;
        core.wr8(TAGS + 2 * ROWS as u32, GAP[0] as u32);
        core.wr8(TAGS + 2 * ROWS as u32 + 1, GAP[1] as u32);
        core.calls.borrow_mut().clear();
    }
    let mut w = MaskedRows::new(core, Modules, HostMask(core));
    w.add_table(d, &columns(), fill, vacate).unwrap();
    w
}

fn row(word: u32, tag: u8) -> [u8; 6] {
    let b = word.to_be_bytes();
    [b[0], b[1], b[2], b[3], tag, tag]
}

fn word_at(core: &FakeCore, a: u32) -> u32 {
    unsafe { dkrt_abi::mem::FwMem::rd(core, a) }
}

fn byte_at(core: &FakeCore, a: u32) -> u32 {
    unsafe { dkrt_abi::mem::FwMem::rd8(core, a) }
}

/// The addresses written, in order.
fn writes(core: &FakeCore) -> std::vec::Vec<u32> {
    core.calls()
        .iter()
        .filter_map(|c| match c {
            ServiceCall::Wr(a, _) => Some(*a),
            ServiceCall::Wr8(a, _) => Some(*a),
            _ => None,
        })
        .collect()
}

#[test]
fn a_fill_writes_the_last_column_first_and_the_publishing_column_last() {
    let core = FakeCore::new();
    let d = desc(Readers::UI);
    let mut w = writer(&core, &d, 0, 0);
    w.fill_row(&d, 2, &row(0x4000_0000, 9)).unwrap();
    // the 2-byte column (bytes at TAGS + 4 and 5) before the word of the first column (WORDS + 8)
    assert_eq!(writes(&core), [TAGS + 4, TAGS + 5, WORDS + 8]);
    assert_eq!(word_at(&core, WORDS + 8), 0x4000_0000);
    assert_eq!((byte_at(&core, TAGS + 4), byte_at(&core, TAGS + 5)), (9, 9));
}

#[test]
fn a_vacate_hides_the_first_column_first_then_clears_the_rest_to_the_vacant_values() {
    let core = FakeCore::new();
    let d = desc(Readers::UI);
    let mut w = writer(&core, &d, 0, 0);
    w.fill_row(&d, 1, &row(0x4000_0000, 9)).unwrap();
    core.calls.borrow_mut().clear();
    w.vacate(&d, 1);
    assert_eq!(writes(&core), [WORDS + 4, TAGS + 2, TAGS + 3]);
    // the word column holds the vacant word, the tag column a copy of the gap row
    assert_eq!(word_at(&core, WORDS + 4), 0);
    assert_eq!(
        (byte_at(&core, TAGS + 2), byte_at(&core, TAGS + 3)),
        (GAP[0] as u32, GAP[1] as u32)
    );
    assert!(w.settled(&d, 1));
}

#[test]
fn a_table_that_interrupt_code_reads_is_written_under_the_mask_and_a_ui_table_is_not() {
    let core = FakeCore::new();
    let d = desc(Readers::UI | Readers::IRQ);
    let mut w = writer(&core, &d, 0, 0);
    w.fill_row(&d, 0, &row(0x4000_0000, 1)).unwrap();
    // one mask for each column write, none left open
    assert_eq!(core.host.masks_taken.get(), 2);
    w.vacate(&d, 0);
    assert_eq!(core.host.masks_taken.get(), 3);
    assert_eq!(core.host.masked.get(), 0);

    let core = FakeCore::new();
    let d = desc(Readers::UI | Readers::TASK);
    let mut w = writer(&core, &d, 0, 0);
    w.fill_row(&d, 0, &row(0x4000_0000, 1)).unwrap();
    w.vacate(&d, 0);
    assert_eq!(core.host.masks_taken.get(), 0);
}

#[test]
fn t5_a_word_that_points_into_a_module_is_refused_and_nothing_is_written() {
    let core = FakeCore::new();
    let d = desc(Readers::UI);
    let mut w = writer(&core, &d, 0, 0);
    assert_eq!(
        w.fill_row(&d, 0, &row(MODULE.start + 4, 1)),
        Err(TableError::PtrRange)
    );
    assert_eq!(
        w.fill(&d, 0, 0, &(MODULE.end - 4).to_be_bytes()),
        Err(TableError::PtrRange)
    );
    assert!(writes(&core).is_empty());
    // the edge past the range, a service's own memory, and the 2-byte column (not a pointer) pass
    assert_eq!(w.fill_row(&d, 0, &row(MODULE.end, 0x80)), Ok(()));
    assert_eq!(w.fill(&d, 0, 1, &[0x80, 0x00]), Ok(()));
}

#[test]
fn a_table_with_its_own_functions_is_filled_and_vacated_by_them_in_one_call() {
    let core = FakeCore::new();
    let d = desc(Readers::UI | Readers::ABOVE_UI);
    let mut w = writer(&core, &d, 0x5000, 0x5100);
    // the call runs while the mask is held
    let seen = std::rc::Rc::new(core::cell::Cell::new(0));
    let s = seen.clone();
    let c: &'static FakeCore = unsafe { &*(&core as *const FakeCore) };
    *core.on_call.borrow_mut() = Some(std::boxed::Box::new(move |_, _| {
        s.set(c.host.masked.get());
        0
    }));
    w.fill_row(&d, 3, &row(0x4000_0000, 1)).unwrap();
    w.vacate(&d, 3);
    assert_eq!(seen.get(), 1);
    let number = (FIRST + 3) as usize;
    let calls = core.calls();
    assert!(
        matches!(&calls[0], ServiceCall::Fw { addr: 0x5000, args } if args[0] == number && args.len() == 2)
    );
    assert!(matches!(&calls[1], ServiceCall::Fw { addr: 0x5100, args } if args == &[number]));
    assert_eq!(
        calls.len(),
        2,
        "no column is written beside the platform function"
    );
    // a platform fill that fails refuses the row
    *core.on_call.borrow_mut() = None;
    core.fw_result.set(-1isize as usize);
    assert_eq!(
        w.fill_row(&d, 3, &row(0x4000_0000, 1)),
        Err(TableError::Write)
    );
}

#[test]
fn a_table_the_writer_was_not_told_of_and_wrong_columns_are_refused() {
    let core = FakeCore::new();
    let d = desc(Readers::UI);
    let mut w = MaskedRows::new(&core, Modules, HostMask(&core));
    assert_eq!(w.fill(&d, 0, 0, &[0; 4]), Err(TableError::Missing));
    assert_eq!(
        w.add_table(&d, &columns()[..1], 0, 0),
        Err(TableError::BadDesc)
    );
    w.add_table(&d, &columns(), 0, 0).unwrap();
    assert_eq!(w.fill(&d, 0, 5, &[0]), Err(TableError::Column));
    assert_eq!(w.fill(&d, 0, 0, &[0; 3]), Err(TableError::Size));
    assert_eq!(w.fill_row(&d, 0, &[0; 5]), Err(TableError::Size));
}

#[test]
fn the_table_over_the_real_writer_adds_and_takes_a_modules_row_back_to_the_gap() {
    let core = FakeCore::new();
    let d = desc(Readers::UI);
    let mut w = writer(&core, &d, 0, 0);
    let rows: &mut [Row] =
        std::boxed::Box::leak(std::vec![Row::FREE; ROWS as usize].into_boxed_slice());
    let mut t = PlatformTable::bind(d, rows).unwrap();
    let (owner, module) = (PackageId(9), PackageId(0));
    assert_eq!(
        t.add(&mut w, owner, module, 5, &row(0x4000_0000, 7)),
        Ok(RowId(FIRST))
    );
    assert_eq!(word_at(&core, WORDS), 0x4000_0000);
    assert_eq!(t.vacate_consumer(&mut w, module), 1);
    assert_eq!(word_at(&core, WORDS), 0);
    assert_eq!(
        (byte_at(&core, TAGS), byte_at(&core, TAGS + 1)),
        (GAP[0] as u32, GAP[1] as u32)
    );
}
