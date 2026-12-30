//! The lfo service on the platform table `lfo_waves` (docs/plans/extensibility.md, sections 4.3 and 7): a saved sound names a wave number, so a number is the service's policy and the table
//! only keeps it. The scenario brings two shape modules up in one order, takes the closure down (modules, then the service), starts a new copy of the service over the same core and brings the
//! modules up in the other order: every key has the same wave number, the row of that number holds the same samples, and `Q_LIST` lists the shapes with their consumers.
use dkrt_test_support::contract::Work;
use dkrt_abi::package::PackageId;
use dkrt_abi::provider::name_hash;
use dkrt_abi::provider::query_list::{ListItems, ListRequest, ANY_KIND, CURSOR_END, Q_LIST};
use dkrt_abi::provider::{Consumer, ConsumerId, Provider, Records};
use dkrt_sdk::records::{KINDS_LFO, KIND_LFO_SHAPE, SERVICE_LFO_SHAPE};
use dkrt_sdk::OK;
use dkrt_svc_lfo::lfo::Lfo;
use dkrt_svc_lfo::shape::SAMPLES;
use dkrt_svc_lfo::waves::{ROW_BYTES, TABLE};
use dkrt_tables::{Quiet, Readers, TableDesc};
use dkrt_test_support::contract::locked;
use dkrt_test_support::{Driver, FakeCore, ProviderDriver, Recipe, RowBuilder, SettleBacking, SERVICE_PACKAGE};

const FIRST: u16 = 7;
const WAVES: u16 = 8;
const VACANT: u8 = 0xee;
const KEY_A: u32 = 0x00a1_0100;
const KEY_B: u32 = 0x00b2_0200;

struct LfoRecipe;

impl Recipe for LfoRecipe {
    type P = Lfo;
    const WORK: Work = Work::Nothing("a test service: no load or save");
    const NAME: &'static str = "lfo";
    fn parts(b: RowBuilder<Lfo>) -> RowBuilder<Lfo> {
        b.records(&KINDS_LFO).query()
    }
}

type Driven = ProviderDriver<LfoRecipe>;

fn core_with_the_table() -> FakeCore {
    let core = FakeCore::new();
    let desc = TableDesc::new(
        name_hash(TABLE),
        WAVES,
        FIRST,
        Readers::ABOVE_UI | Readers::IRQ,
        0,
        0,
        &[ROW_BYTES as u16],
    )
    .unwrap();
    core.set_tables(&[desc], VACANT);
    core
}

/// The row of wave `number` as the samples the LFO plays, or `None` for the vacant value (the stock sine).
fn playing(core: &FakeCore, number: u32) -> Option<[i16; SAMPLES]> {
    let t = core.tables();
    let d = *t.tables().table(name_hash(TABLE)).unwrap().desc();
    let place = (number - FIRST as u32) as u16;
    if t.writer().is_vacant(&d, place) {
        return None;
    }
    let row = t.writer().row(&d, place);
    Some(core::array::from_fn(|i| {
        i16::from_be_bytes([row[2 * i], row[2 * i + 1]])
    }))
}

/// The shape record of `key`: a ramp from `from`.
fn body(key: u32, name: &[u8; 4], from: i16) -> Vec<u8> {
    let mut b = key.to_be_bytes().to_vec();
    b.extend_from_slice(name);
    for s in 0..SAMPLES as i16 {
        b.extend_from_slice(&(from + 100 * s).to_be_bytes());
    }
    b
}

/// The boot's plan of numbers over the selection: module `k` provides `keys[k]`.
fn settle(d: &Driven, core: &FakeCore, keys: &[u32]) {
    let mut backing = SettleBacking::new();
    let mut sel = backing.ctx();
    sel.count = keys.len();
    for (k, key) in keys.iter().enumerate() {
        core.set_keys(k as u32, SERVICE_LFO_SHAPE, KIND_LFO_SHAPE, &[*key]);
    }
    d.with_instance(|lfo| Provider::settle(lfo, core, &sel));
}

/// Module record `rec` (selection index `at`) comes up with the shape `body`.
fn module_up(d: &Driven, core: &FakeCore, rec: u8, at: u32, body: &[u8]) {
    core.boot_index.set(at);
    let records = [(SERVICE_LFO_SHAPE, KIND_LFO_SHAPE, body)];
    let r = d.with_instance(|lfo| {
        Records::apply(
            lfo,
            core,
            KIND_LFO_SHAPE,
            body,
            &Consumer::new(ConsumerId::new(rec + 1), &records),
        )
    });
    assert_eq!(r.map_or_else(|e| e, |()| OK), OK);
}

/// Module record `rec` goes down: the service detaches it, the lifecycle vacates its rows.
fn module_down(d: &Driven, core: &FakeCore, rec: u8) {
    unsafe { d.remove(core, rec + 1) };
    core.tables().vacate(PackageId(rec), false);
}

fn list(d: &Driven, core: &FakeCore) -> Vec<(u32, u8, [u8; 4])> {
    let mut reply = [0u8; 256];
    let req = ListRequest {
        kind: ANY_KIND,
        cursor: 0,
    }
    .to_bytes();
    let n = unsafe { d.query(core, Q_LIST, &req, &mut reply) };
    assert!(n >= 0, "Q_LIST: {n}");
    let items = ListItems::parse(&reply[..n as usize]).unwrap();
    assert_eq!(items.next_cursor(), CURSOR_END);
    items
        .map(|i| (i.key, i.consumer, i.body.try_into().unwrap()))
        .collect()
}

#[test]
fn a_service_reload_keeps_every_wave_number_and_the_rows_play_the_same_samples() {
    let _lock = locked();
    let core = core_with_the_table();
    let d = <Driven as Driver>::start(&core);
    settle(&d, &core, &[KEY_A, KEY_B]);
    let (a, b) = d.with_instance(|l| (l.number_of(0, KEY_A), l.number_of(1, KEY_B)));
    assert_ne!(a, b);
    let (body_a, body_b) = (body(KEY_A, b"DOWN", -1000), body(KEY_B, b"UP  ", 0));
    // the modules come up in the order B, A
    module_up(&d, &core, 1, 1, &body_b);
    module_up(&d, &core, 0, 0, &body_a);
    let played = (playing(&core, a), playing(&core, b));
    assert!(played.0.is_some() && played.1.is_some() && played.0 != played.1);
    assert_eq!(list(&d, &core), [(a, 1, *b"DOWN"), (b, 2, *b"UP  ")]);

    // the closure goes down, consumers first: their rows are the sine at once; then the service stops (it holds no row of its own)
    module_down(&d, &core, 0);
    module_down(&d, &core, 1);
    assert_eq!((playing(&core, a), playing(&core, b)), (None, None));
    assert_eq!(core.tables().vacate(SERVICE_PACKAGE, true), 0);
    assert_eq!(core.tables().quiet(SERVICE_PACKAGE), Quiet::Yes);
    d.stop(&core);

    // a new copy over the same core; the selection lists the modules in the other order
    let d = <Driven as Driver>::start(&core);
    settle(&d, &core, &[KEY_B, KEY_A]);
    assert_eq!(
        d.with_instance(|l| (l.number_of(1, KEY_A), l.number_of(0, KEY_B))),
        (a, b),
        "the numbers are the sticky ones, not the order of the selection"
    );
    module_up(&d, &core, 0, 0, &body_b);
    module_up(&d, &core, 1, 1, &body_a);
    assert_eq!((playing(&core, a), playing(&core, b)), played);
    // the consumers are the other records now: the table says so
    assert_eq!(list(&d, &core), [(a, 2, *b"DOWN"), (b, 1, *b"UP  ")]);
}
