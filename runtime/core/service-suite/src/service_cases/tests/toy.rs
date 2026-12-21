//! A small service for the tests of the cases: it keeps one item for each module that is up, takes a row of the table `toy_rows` for it, and has one hook. Its `Fault` breaks
//! one rule of the suite at a time.
use crate::service_fixture::OwnerGuard;
use crate::service_manifest::ServiceManifest;
use crate::service_run::ServiceRun;
use core::cell::Cell;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::provider::{name_hash, Consumer, ConsumerId, Provider, Records, Status};
use dkrt_sdk::records::KIND_GENERIC;
use dkrt_sdk::E_FORMAT;
use dkrt_tables::{Readers, TableDesc};
use dkrt_test_support::contract::{Dsp, Fixture, Init, Module, Rows};
use dkrt_test_support::FakeCore;
use dkrt_test_support::{Recipe, RowBuilder};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fault {
    None,
    LoadAddsAgain,
    RemoveCountsAgain,
    StopWritesEachTime,
    FullAnswersOtherCode,
    FullWritesFirst,
    KeepsRow,
    HookEntersOwner,
    KindOfOtherLength,
}

std::thread_local! {
    static FAULT: Cell<Fault> = const { Cell::new(Fault::None) };
    static BUSY: Cell<bool> = const { Cell::new(false) };
    static REFUSED: Cell<u32> = const { Cell::new(0) };
}

fn fault() -> Fault {
    FAULT.with(|f| f.get())
}

const KIND: u32 = 1;
const KINDS: [(u32, u32); 1] = [(KIND, 12 | KIND_GENERIC)];
const TABLE: &str = "toy_rows";
/// A consumer nobody takes down: a row leased to it stays.
const NOBODY: u8 = 59;

pub struct Toy {
    table: u32,
    items: Vec<(u8, u32)>,
    detaches: u32,
    stops: u32,
}

impl<C: CoreApi> Provider<C> for Toy {
    fn start_in(core: &C, slot: &mut core::mem::MaybeUninit<Toy>) -> Result<(), Status> {
        let table = core.table(name_hash(TABLE));
        if table < 0 {
            return Err(table);
        }
        slot.write(Toy {
            table: table as u32,
            items: Vec::new(),
            detaches: 0,
            stops: 0,
        });
        Ok(())
    }

    fn detach(&mut self, _core: &C, consumer: ConsumerId) {
        if fault() == Fault::RemoveCountsAgain {
            self.detaches += 1;
        }
        self.items.retain(|i| i.0 != consumer.get());
    }

    fn stop(&mut self, core: &C) {
        if fault() == Fault::StopWritesEachTime {
            self.stops += 1;
            // SAFETY: a word of the fake memory
            unsafe { core.wr(0x2000, self.stops) };
        }
    }
}

impl<C: CoreApi> Records<C> for Toy {
    fn apply(
        &mut self,
        core: &C,
        _kind: u32,
        body: &[u8],
        consumer: &Consumer<'_>,
    ) -> Result<(), Status> {
        let key = u32::from_be_bytes(body.try_into().map_err(|_| E_FORMAT)?);
        let id = consumer.id().get();
        if fault() == Fault::LoadAddsAgain {
            self.items.push((id, key));
        }
        if fault() == Fault::FullWritesFirst {
            // SAFETY: a word of the fake memory; nothing undoes it
            unsafe { core.wr(0x3000, key) };
        }
        let leased = if fault() == Fault::KeepsRow {
            NOBODY
        } else {
            id
        };
        let at = core.table_add(self.table, leased, key, &key.to_be_bytes());
        if at < 0 {
            return Err(match fault() {
                Fault::FullAnswersOtherCode => E_FORMAT,
                _ => at,
            });
        }
        self.items.retain(|i| i.0 != id);
        self.items.push((id, key));
        Ok(())
    }
}

fn state(_core: &FakeCore) -> Vec<u32> {
    dkrt_test_support::subject::<Toy, _>(|t| {
        let mut v: Vec<u32> = t.items.iter().flat_map(|i| [i.0 as u32, i.1]).collect();
        v.push(t.detaches);
        v
    })
}

fn image(core: &mut FakeCore) {
    let readers = Readers::UI | Readers::TASK | Readers::ABOVE_UI;
    let desc = TableDesc::new(name_hash(TABLE), 2, 0, readers, 0, 0, &[4]).expect("the table");
    core.set_tables(&[desc], 0);
}

fn keys() -> KeysCopy {
    KeysCopy::empty()
}

fn init_a(i: &mut Init) {
    i.record(KIND, &0x100u32.to_be_bytes());
}
fn init_b(i: &mut Init) {
    i.record(KIND, &0x200u32.to_be_bytes());
}
fn init_a_changed(i: &mut Init) {
    i.record(KIND, &0x100u32.to_be_bytes());
}
fn init_bad(i: &mut Init) {
    i.record(KIND, &0u32.to_be_bytes());
}

fn module(sel: u32, key: u32, init: fn(&mut Init)) -> Module {
    let groups: &'static [(u32, &'static [u32])] = Box::leak(Box::new([(
        KIND,
        &*Box::leak(Box::new([key])) as &'static [u32],
    )]));
    Module {
        sel,
        keys,
        groups,
        init,
        dsp: Dsp::default(),
    }
}

pub struct ToyRecipe;

impl Recipe for ToyRecipe {
    type P = Toy;
    const NAME: &'static str = "toy";
    fn parts(b: RowBuilder<Toy>) -> RowBuilder<Toy> {
        b.records(&KINDS)
    }
}

fn manifest(len: u32) -> ServiceManifest {
    ServiceManifest::parse(&format!(
        r#"
[module]
id = "test/toy"
version = "0.1.0"
name = "toy"
category = "test"
role = "service"
service = "toy"
type = "raw"
author = "digikit"
status = "experimental"
summary = "s"
[targets]
"dt2-1.17" = "experimental"
[[service.record]]
name = "toy_item"
kind = 1
len = {len}
generic = true
claims = {{ rows = 1 }}
[[service.resource]]
name = "rows"
title = "rows"
limit = "table:{TABLE}"
limit_kind = "budget"
label = "ROWS"
unit = "rows"
[[export]]
name = "dk_service_query_v1"
[[hook]]
name = "cf.toy.hook.x"
entry = "x"
"#
    ))
    .expect("the toy manifest")
}

fn fire(_name: &str) -> bool {
    if fault() == Fault::HookEntersOwner && BUSY.with(|b| b.get()) {
        REFUSED.with(|r| r.set(r.get() + 1));
    }
    true
}

fn guard() -> OwnerGuard {
    OwnerGuard {
        start: || {},
        stop: || {},
        hold: |f| {
            BUSY.with(|b| b.set(true));
            f();
            BUSY.with(|b| b.set(false));
        },
        refused: || REFUSED.with(|r| r.get()),
    }
}

/// The toy on the first device of its manifest, with `fault`.
pub fn run(f: Fault) -> ServiceRun {
    FAULT.with(|c| c.set(f));
    let m = manifest(if f == Fault::KindOfOtherLength {
        16
    } else {
        12
    });
    let fixture = Fixture {
        name: "toy",
        device: m.devices()[0],
        service: name_hash("toy"),
        kinds: &KINDS,
        image,
        state,
        a: module(0, 0x100, init_a),
        b: module(1, 0x200, init_b),
        a2: module(0, 0x100, init_a_changed),
        enable: &[],
        parks_rows: false,
        kept: |_, _, _| false,
        kept_dsp: |_, _, _| false,
        rows: Rows::NONE,
        absent_rows: None,
        live: None,
        salt_same: &[],
        stateless: false,
        survives: None,
        bad: module(2, 0, init_bad),
        bad_late: None,
        rules: false,
        parked_knobs: None,
    };
    ServiceRun::new(fixture, m, Some(guard()), fire)
}
