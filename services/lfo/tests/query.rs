//! `Q_LIST` of the lfo service: every shape a module keeps, in wave-number order, with the consumer the platform table records for its row.
use dkrt_abi::package::PackageId;
use dkrt_abi::provider::query_list::{ListItems, ListRequest, ANY_KIND, CURSOR_END, Q_LIST};
use dkrt_abi::provider::{Consumer, ConsumerId, Provider, Query, Records};
use dkrt_sdk::records::{KIND_LFO_SHAPE, SERVICE_LFO_SHAPE};
use dkrt_sdk::{E_NOT_FOUND, OK};
use dkrt_svc_lfo::lfo::Lfo;
use dkrt_svc_lfo::shape::SAMPLES;
use dkrt_test_support::{FakeCore, SettleBacking};

mod support;

const KEY_A: u32 = 0x00a1_0100;
const KEY_B: u32 = 0x00b2_0200;

fn body(key: u32, name: &[u8; 4]) -> Vec<u8> {
    let mut b = key.to_be_bytes().to_vec();
    b.extend_from_slice(name);
    for s in 0..SAMPLES as i16 {
        b.extend_from_slice(&(100 * s - 1500).to_be_bytes());
    }
    b
}

fn load(lfo: &mut Lfo, core: &FakeCore, owner: u8, at: u32, key: u32, name: &[u8; 4]) {
    core.boot_index.set(at);
    let body = body(key, name);
    let records = [(SERVICE_LFO_SHAPE, KIND_LFO_SHAPE, &body[..])];
    let r = Records::apply(
        lfo,
        core,
        KIND_LFO_SHAPE,
        &body,
        &Consumer::new(ConsumerId::new(owner), &records),
    );
    assert_eq!(r.map_or_else(|e| e, |()| OK), OK);
}

fn list(lfo: &Lfo, core: &FakeCore, kind: u16) -> Vec<(u32, u16, u8, [u8; 4])> {
    let mut reply = [0u8; 256];
    let req = ListRequest { kind, cursor: 0 }.to_bytes();
    let n = Query::query(lfo, core, Q_LIST, &req, &mut reply).unwrap();
    let items = ListItems::parse(&reply[..n]).unwrap();
    assert_eq!(items.next_cursor(), CURSOR_END);
    items
        .map(|i| (i.key, i.kind, i.consumer, i.body.try_into().unwrap()))
        .collect()
}

#[test]
fn the_list_has_each_kept_shape_by_wave_number_with_the_module_that_keeps_it() {
    let _g = dkrt_test_support::contract::locked();
    let core = support::core_with_waves(8);
    let mut lfo = dkrt_test_support::start_boxed::<Lfo>(&core).unwrap();
    let mut backing = SettleBacking::new();
    let mut sel = backing.ctx();
    sel.count = 2;
    core.set_keys(0, SERVICE_LFO_SHAPE, KIND_LFO_SHAPE, &[KEY_A]);
    core.set_keys(1, SERVICE_LFO_SHAPE, KIND_LFO_SHAPE, &[KEY_B]);
    Provider::settle(&mut *lfo, &core, &sel);
    // module 2 (record 1) loads first: the numbers are the sticky ones, not the order of loading
    load(&mut lfo, &core, 2, 1, KEY_B, b"UP  ");
    load(&mut lfo, &core, 1, 0, KEY_A, b"DOWN");
    let kind = KIND_LFO_SHAPE as u16;
    let (a, b) = (lfo.number_of(0, KEY_A), lfo.number_of(1, KEY_B));
    assert!(a < b);
    assert_eq!(
        list(&lfo, &core, ANY_KIND),
        [(a, kind, 1, *b"DOWN"), (b, kind, 2, *b"UP  ")]
    );
    // a module that goes down leaves the list: its row is vacated by the lifecycle
    Provider::detach(&mut *lfo, &core, ConsumerId::new(1));
    core.tables().vacate(PackageId(0), false);
    assert_eq!(list(&lfo, &core, kind), [(b, kind, 2, *b"UP  ")]);
    assert_eq!(list(&lfo, &core, kind + 1), []);
}

#[test]
fn an_operation_of_another_number_is_refused() {
    let _g = dkrt_test_support::contract::locked();
    let core = support::core_with_waves(8);
    let lfo = dkrt_test_support::start_boxed::<Lfo>(&core).unwrap();
    let mut reply = [0u8; 16];
    assert_eq!(
        Query::query(&*lfo, &core, 0x100, &[0; 4], &mut reply),
        Err(E_NOT_FOUND)
    );
}
