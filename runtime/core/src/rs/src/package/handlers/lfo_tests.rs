//! Host tests of the `lfo` service through the runtime (the crate `dkrt-svc-lfo` has its own over `FakeCore`): the proof that a kind the registry, the collector, the loader, dkheader and patchkit do not name works end to end
//! (R7): a fixture's record goes through `dk_record_add`'s collector, the `register` section, the registry walkers and the planner.
use super::test_seams::{shape, used, SAMPLES};
use super::tests::LOCK;
use crate::package::admission::Admission;
use crate::package::collect::Collect;
use crate::package::core_api::RealCore;
use crate::package::provider_rows::{self, RowSource};
use crate::package::registry;
use crate::package::tables::{self, ColumnMem, ImageTable, NO_ROW};
use dkheader::{write_table, PackageHeader, Table};
use dkrt_abi::dev_addr::SpaceGuard;
use dkrt_abi::package::PackageId;
use dkrt_abi::plan::{Reason, Verdict};
use dkrt_abi::provider::Provider;
use dkrt_abi::service::RecordSink;
use dkrt_abi::table_place::{TablePlace, Vacant};
use dkrt_sdk::proto::*;
use dkrt_sdk::records::{KINDS_LFO, KIND_LFO_SHAPE, LEN_LFO_SHAPE, SERVICE_LFO_SHAPE};
use dkrt_sdk::*;
use dkrt_svc_lfo_dks::{dk_svc_row, dk_svc_start, dk_svc_stop, Owner, DK_SVC_OWNER};
use dkrt_tables::{Readers, Row, TableDesc};
use dkrt_test_support::address_map::AddressMap;
use dkrt_test_support::SettleBacking;
use std::vec;
use std::vec::Vec;

/// The body of a shape record: the key, the name, then the 32 samples (a ramp from `from`), big-endian.
fn body(id: u32, from: i16) -> Vec<u8> {
    let mut b = id.to_be_bytes().to_vec();
    // a name of its own: the service refuses two shapes of one module with names that look alike
    b.extend_from_slice(&[b'T', b'S', b'A' + (id >> 8) as u8 % 26, b'X']);
    for s in 0..SAMPLES as i16 {
        b.extend_from_slice(&(from + 100 * s).to_be_bytes());
    }
    b
}

/// What a fixture module's `init` does: `dk_record_add` for each shape; then the commit appends them to the `register` section.
fn section(shapes: &[(u32, i16)]) -> Vec<u8> {
    let mut c = Collect::new();
    for (id, from) in shapes {
        let b = body(*id, *from);
        assert_eq!(
            c.add_record(
                SERVICE_LFO_SHAPE,
                KIND_LFO_SHAPE,
                b.as_ptr(),
                b.len() as u32
            ),
            OK
        );
    }
    // the commit appends the generic records to the block the services write, behind the header (magic, version, device, count)
    let mut sink = RecordSink::measure();
    c.write_generic(&mut sink);
    let mut buf = vec![0u8; sink.at];
    let mut out = RecordSink::over(buf.as_mut_ptr(), buf.len());
    c.write_generic(&mut out);
    for (at, word) in [
        (0, 0x444b_5247u32),
        (4, dkrt_abi::regcheck::VERSION),
        (8, 1),
        (12, out.count),
    ] {
        buf[at..at + 4].copy_from_slice(&word.to_be_bytes());
    }
    buf
}

/// The lfo service as the runtime has it: a service file (`lfo.dks`), not a row of the image. The file's `init` makes the owner object (`dk_svc_start`), its row joins the
/// table as `Registry::add` does at the commit of the loaded file, and leaves it as `Registry::remove` does at the unload; `fini` stops the owner (`dk_svc_stop`).
pub(crate) struct Loaded {
    _image: WaveImage,
}

/// The rows of the table of added waves in the host image, and its first wave number (`devices/*.toml`: `lfo_waves`, rows from 7).
pub(crate) const WAVES: usize = 8;
const FIRST: u16 = 7;
/// The service file's package, the owner of its rows.
const SERVICE: PackageId = PackageId(dkrt_abi::PROVIDER_BASE as u8);

/// The host image's table `lfo_waves` (`core/lfo-table`), bound as the runtime's tables of the run over host RAM and the address space that maps it, or no table at all (a stock
/// image, or one patched without core/lfo-table). Dropping it unbinds the tables.
pub(crate) struct WaveImage {
    _space: Option<SpaceGuard<'static>>,
}

/// The host image has the table of added waves (`present`: `WAVES` rows, empty) or has none.
pub(crate) fn image_has_wave_table(present: bool) -> WaveImage {
    tables::testing_stop();
    if !present {
        return WaveImage { _space: None };
    }
    // the memory of a test image is not given back: the table's rows are 512 bytes
    let map: &'static AddressMap = Box::leak(Box::new(AddressMap::new()));
    let space = map.install();
    MAP.set(Some(map));
    bind(map, &[]);
    WaveImage {
        _space: Some(space),
    }
}

/// The firmware addresses that the registry of an image names (its stock tables and the rows it reserves), over zeroed host memory.
const FIRMWARE: core::ops::Range<u32> = 0x4020_0000..0x4800_0000;

std::thread_local! {
    /// The address space of this thread's host image (`image_has_wave_table`).
    static MAP: core::cell::Cell<Option<&'static AddressMap>> = const { core::cell::Cell::new(None) };
}

/// The host image also has the row tables `places` (`dkrt_svc_rows::image_tables` of its registry), over zeroed memory where the image puts them, and `owner` (`len` bytes), the
/// service's object that the rows point into, has a device address. The tables of the run are bound again, all free: call it before a service opens a row table.
pub(crate) fn add_row_tables(places: &[TablePlace], owner: *mut u8, len: usize) {
    // an arena put up since the image hides the image's map: the rows go into the space that answers
    let arena = crate::fake_platform::test_arena::newest_map();
    let map: &AddressMap = match &arena {
        Some(map) => map,
        None => MAP.get().expect("the host image has a map"),
    };
    let firmware: &'static mut [u8] = Box::leak(vec![0u8; FIRMWARE.len()].into_boxed_slice());
    map.map(FIRMWARE, firmware.as_mut_ptr());
    map.place(owner, len);
    tables::testing_stop();
    bind(map, places);
}

/// Binds the tables of the run: the added waves and `places`.
fn bind(map: &AddressMap, places: &[TablePlace]) {
    let rows: &'static mut [u8] =
        Box::leak(vec![0u8; WAVES * dkrt_svc_lfo::waves::ROW_BYTES].into_boxed_slice());
    let base = map.place(rows.as_mut_ptr(), rows.len());
    let desc = TableDesc::new(
        dkheader::name_hash(dkrt_svc_lfo::waves::TABLE),
        WAVES as u16,
        FIRST,
        Readers::ABOVE_UI | Readers::IRQ,
        0,
        0,
        &[dkrt_svc_lfo::waves::ROW_BYTES as u16],
    )
    .unwrap();
    let mut columns = [ColumnMem::NONE; dkrt_tables::COLUMNS_MAX];
    columns[0] = ColumnMem::new(base, dkrt_svc_lfo::waves::ROW_BYTES as u16, NO_ROW, 0);
    let states: &'static mut [Row] = Box::leak(vec![Row::FREE; WAVES].into_boxed_slice());
    let mut bound = vec![ImageTable {
        desc,
        rows: states,
        columns,
        fill: 0,
        vacate: 0,
    }];
    for p in places.iter().filter(|p| p.rows != 0) {
        let strides: Vec<u16> = p.columns().map(|c| c.stride).collect();
        let desc = TableDesc::new(
            dkheader::name_hash(p.name),
            p.rows as u16,
            p.first as u16,
            Readers::UI | Readers::TASK | Readers::ABOVE_UI,
            0,
            0,
            &strides,
        )
        .expect("the table's descriptor");
        let mut columns = [ColumnMem::NONE; dkrt_tables::COLUMNS_MAX];
        for (to, c) in columns.iter_mut().zip(p.columns()) {
            // a vacant value of words: the tables take one word, repeated
            let (row, word) = match c.vacant {
                Vacant::Row(r) => (r as u16, 0),
                Vacant::Words(w, _) => (NO_ROW, w[0]),
            };
            *to = ColumnMem::new(c.base, c.stride, row, word);
        }
        bound.push(ImageTable {
            desc,
            rows: Box::leak(vec![Row::FREE; p.rows as usize].into_boxed_slice()),
            columns,
            fill: 0,
            vacate: 0,
        });
    }
    // SAFETY: the UI task is this test's thread, which holds the lock of the package tests
    unsafe { tables::start(bound) }.expect("the tables bind");
}

impl Drop for WaveImage {
    fn drop(&mut self) {
        tables::testing_stop();
    }
}

/// The start of the service file, as the lifecycle makes it: the table handle exists only inside it.
fn start() -> Result<*mut u8, i32> {
    if let Some(t) = tables::get() {
        t.begin_start(SERVICE);
    }
    let r = dk_svc_start();
    if let Some(t) = tables::get() {
        t.end_start();
    }
    r
}

/// The status of the start of the service file (`init`'s first step), then the owner is stopped: `None` when it started.
pub(crate) fn start_status() -> Option<i32> {
    let r = start().err();
    dk_svc_stop();
    r
}

/// The module record of the service file.
const FILE_REC: usize = 0;

impl Loaded {
    pub(crate) fn new() -> Loaded {
        // the host image has the table of added waves, empty
        let image = image_has_wave_table(true);
        let instance = start().expect("the owner starts");
        let row = RowSource {
            row: dk_svc_row(),
            instance,
            extent: 0..usize::MAX,
        };
        assert_eq!(unsafe { provider_rows::add(FILE_REC, row, None) }, OK);
        Loaded { _image: image }
    }
}

impl Drop for Loaded {
    fn drop(&mut self) {
        unsafe { provider_rows::remove(FILE_REC) };
        dk_svc_stop();
    }
}

/// The boot's settle over one module (selection index 0) that provides these shape keys, and that module loading.
fn settle(keys: &[u32]) {
    crate::package::loader::test_accept(0, &table(&[(KIND_LFO_SHAPE, keys)]));
    let mut backing = SettleBacking::new();
    let mut sel = backing.ctx();
    sel.count = 1;
    unsafe {
        DK_SVC_OWNER
            .with(|l| Provider::<RealCore>::settle(l, &crate::package::core_api::REAL_CORE, &sel))
            .expect("the owner is started");
        crate::package::boot_idx::set(0);
    }
}

/// The wave number the owner gave the key `key` of the module at selection index `at`.
fn number_of(at: u32, key: u32) -> u32 {
    DK_SVC_OWNER
        .with(|l: &mut Owner| l.number_of(at, key))
        .expect("the owner is started")
}

/// The consumer id of the module that keeps wave `number` in the table (0: none).
fn consumer_of(number: u32) -> u8 {
    DK_SVC_OWNER
        .with(|l: &mut Owner| {
            l.waves()
                .consumer(&crate::package::core_api::REAL_CORE, number)
        })
        .expect("the owner is started")
}

fn clear() {
    for owner in 1..=dkrt_abi::REC_CEIL as u8 {
        unsafe { registry::remove(owner) };
    }
}

#[test]
fn a_shape_record_goes_from_the_builder_call_to_the_table_and_back() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    let _l = Loaded::new();
    clear();
    settle(&[0x700]);
    let sec = section(&[(0x700, -1000)]);
    // the section is the header and one record of the kind's length
    assert_eq!(sec.len(), 16 + LEN_LFO_SHAPE as usize);
    unsafe {
        assert_eq!(registry::check(sec.as_ptr(), sec.len() as u32, 0, 1), OK);
        assert_eq!(
            registry::apply(1, sec.as_ptr(), sec.len() as u32, 0x1000, 0x100),
            OK
        );
    }
    let s = shape(number_of(0, 0x700)).expect("the walker applied the record");
    assert_eq!((s[0], s[1], s[31]), (-1000, -900, -1000 + 3100));
    assert_eq!((consumer_of(number_of(0, 0x700)), used()), (1, 1));
    unsafe { registry::remove(1) };
    // the lifecycle vacates the module's rows after the service's `detach`
    tables::get().unwrap().vacate(PackageId(0), false);
    assert_eq!(
        (shape(7), consumer_of(7), used()),
        (None, 0, 0),
        "the walker removed what the module kept"
    );
}

#[test]
fn an_id_twice_or_zero_and_a_file_that_does_not_fit_the_table_are_refused() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    let _l = Loaded::new();
    clear();
    let keys: Vec<u32> = (1..=WAVES as u32 + 1).map(|i| i << 8).collect();
    settle(&keys[..8]);
    let a = section(&[(0x100, 0)]);
    unsafe {
        assert_eq!(registry::check(a.as_ptr(), a.len() as u32, 0, 1), OK);
        assert_eq!(
            registry::apply(1, a.as_ptr(), a.len() as u32, 0x1000, 0x100),
            OK
        );
        // another key is accepted (the same key twice is the planner's refusal, `E_PLAN_KEY`, before any check runs)
        let other = section(&[(0x200, 5)]);
        assert_eq!(
            registry::check(other.as_ptr(), other.len() as u32, 0, 1),
            OK
        );
        // an id twice in one file, and the id 0
        let twice = section(&[(0x300, 0), (0x300, 1)]);
        assert_eq!(
            registry::check(twice.as_ptr(), twice.len() as u32, 0, 1),
            E_TYPE_USED
        );
        let zero = section(&[(0, 0)]);
        assert_eq!(
            registry::check(zero.as_ptr(), zero.len() as u32, 0, 1),
            E_FORMAT
        );
        // a table that cannot take the file's shapes: one is kept, so all eight do not fit
        let many: Vec<(u32, i16)> = keys[..WAVES].iter().map(|k| (*k, 0)).collect();
        let big = section(&many);
        assert_eq!(
            registry::check(big.as_ptr(), big.len() as u32, 0, 1),
            E_TABLE_FULL
        );
        registry::remove(1);
    }
    assert_eq!(used(), 0);
}

#[test]
fn a_record_of_a_kind_that_is_not_generic_or_has_the_wrong_length_never_reaches_the_service() {
    // `add_record` reads the service table, a static that the tests of the service rows replace under this lock
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    let b = body(1, 0);
    assert_eq!(b.len() + 8, LEN_LFO_SHAPE as usize);
    let mut c = Collect::new();
    assert_eq!(
        c.add_record(
            SERVICE_LFO_SHAPE,
            KIND_LFO_SHAPE,
            b.as_ptr(),
            b.len() as u32 - 4
        ),
        E_FORMAT
    );
    assert_eq!(c.ng, 0);
}

fn table(keys: &[(u32, &[u32])]) -> Vec<u8> {
    let groups: Vec<dkheader::Group> = keys
        .iter()
        .map(|(kind, ks)| dkheader::Group::of_kind(dkheader::SERVICE_LFO_SHAPE, *kind, ks))
        .collect();
    let t = Table {
        groups: &groups,
        ..Table::default()
    };
    let mut b = vec![0u8; dkheader::table_size(&t)];
    write_table(&t, &mut b).unwrap();
    b
}

/// The verdicts of the rules of the core for `tables`, one module each, in selection order.
fn plan_of(tables: &[Vec<u8>]) -> Vec<Verdict> {
    let keys: Vec<Option<PackageHeader>> = tables
        .iter()
        .map(|t| Some(PackageHeader::parse(t).unwrap()))
        .collect();
    let mut a = Admission::new();
    (0..keys.len())
        .map(|j| a.judge_module(&crate::package::handlers::services(), &keys, &[], j))
        .collect()
}

#[test]
fn admission_knows_the_kind_from_the_service_table_refuses_an_unowned_kind_and_a_second_owner() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    let _l = Loaded::new();
    let one = table(&[(KIND_LFO_SHAPE, &[7])]);
    let same = table(&[(KIND_LFO_SHAPE, &[7, 8])]);
    let other = table(&[(KIND_LFO_SHAPE, &[9])]);
    // the lfo service owns the kind: a module with a shape key is accepted
    let p = plan_of(&[one.clone()]);
    assert_eq!(p[0], Verdict::Accepted);
    // the same shape key in a second module is refused, another key is not
    let p = plan_of(&[one.clone(), same, other]);
    assert_eq!(
        p[..3],
        [
            Verdict::Accepted,
            Verdict::Refused(Reason::DuplicateKey(dkheader::SERVICE_LFO_SHAPE, 7)),
            Verdict::Accepted
        ]
    );
    assert_eq!(p[1].result(), E_PLAN_KEY);
    // a shape key twice in one module is refused too, so the assignment (`sticky::assign`) never sees a repeated key
    let twice = table(&[(KIND_LFO_SHAPE, &[5, 5])]);
    let p = plan_of(&[twice]);
    assert_eq!(
        p[0],
        Verdict::Refused(Reason::DuplicateKey(dkheader::SERVICE_LFO_SHAPE, 5))
    );
    // a kind its service does not own
    let p = plan_of(&[table(&[(77, &[1])])]);
    assert_eq!(
        p[0],
        Verdict::Refused(Reason::UnownedKind(dkheader::SERVICE_LFO_SHAPE, 77))
    );
    assert_eq!(p[0].result(), E_PLAN_KIND);
}
