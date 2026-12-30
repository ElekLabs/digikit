//! A small service for the tests of the cases: it keeps one item for each module that is up, takes a row of the table `page_rows` for it, and has one hook. Its `Fault` breaks
//! one rule of the suite at a time.
use crate::service_declared::Declared;
use crate::service_fixture::OwnerGuard;
use crate::service_hooks::Hooks;
use crate::service_manifest::ServiceManifest;
use crate::service_run::ServiceRun;
use core::cell::Cell;
use dkheader::name_hash;
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::{CoreApi, ResourceId};
use dkrt_abi::declared::{unit_kind, DeclaredParameter};
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::parameter::{ParameterPlace, ParameterRange, RowCode, Track};
use dkrt_abi::provider::{Consumer, ConsumerId, ParameterStore, Provider, Records, Status};
use dkrt_sdk::records::KIND_GENERIC;
use dkrt_sdk::{E_FORMAT, E_NOT_FOUND};
use dkrt_tables::{Readers, TableDesc};
use dkrt_test_support::contract::Work;
use dkrt_test_support::contract::{Dsp, Fixture, Init, Module, Rows};
use dkrt_test_support::{DeclaredFake, FakeCore};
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
    /// The service takes no row of its table for a record: no example module fills the pool.
    TakesNoRow,
    /// The fixture's `hooks` does not say the hook.
    HookNeverFires,
    /// The service answers a full counted pool with a code that does not say it is full.
    ClaimAnswersOtherCode,
    /// The service does not give back the units it claimed.
    ClaimNeverReleased,
    /// The service that keeps a limit itself (`Shape::keeps`) does not give its items back.
    KeptNeverReleased,
    /// Two parameters have one firmware number.
    SharesRowCode,
    /// A module declares two knobs with one name.
    NamesTwoKnobsAlike,
    /// The store states a wider range than the module declared.
    StatesAWiderRange,
    /// The store writes before it refuses a track that has no parameter.
    WritesAndRefuses,
    /// A row stays after its module left.
    KeepsParameters,
}

/// Which parts of the toy are there: what its `module.toml` declares and what it does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shape {
    /// A pool that is the rows of the table `page_rows`, taken for each record.
    pub table_pool: bool,
    /// A pool `slots` with this limit (`"3"`, `"chain:slots.total"`), claimed by each record in the manifest.
    pub counted: Option<&'static str>,
    /// The service also claims one unit of `slots` at run time (`pool_claim`) for each record.
    pub runtime_claim: bool,
    /// The service itself keeps this many items, one for each key, and refuses one more: a limit its code holds.
    pub keeps: Option<usize>,
    /// A pool `borrowed` that draws from `slots`: a pool a host test cannot judge.
    pub unjudged: bool,
    /// A `[[hook]]` in the manifest.
    pub hook: bool,
    /// The hook is for this device only (`devices = ["dn2"]`).
    pub hook_for: Option<&'static str>,
    /// The parameter store part: two parameters for each item.
    pub parameters: bool,
}

impl Shape {
    /// The parameter store part, and nothing else.
    pub const PARAMETERS: Shape = Shape {
        parameters: true,
        ..Shape::BARE
    };
    /// The table pool and the hook.
    pub const TABLE: Shape = Shape {
        table_pool: true,
        counted: None,
        runtime_claim: false,
        keeps: None,
        unjudged: false,
        hook: true,
        hook_for: None,
        parameters: false,
    };
    /// No pool and no hook.
    pub const BARE: Shape = Shape {
        table_pool: false,
        counted: None,
        runtime_claim: false,
        keeps: None,
        unjudged: false,
        hook: false,
        hook_for: None,
        parameters: false,
    };
    /// A counted pool of 3, claimed by the records and by the service at run time.
    pub const COUNTED: Shape = Shape {
        table_pool: false,
        counted: Some("3"),
        runtime_claim: true,
        keeps: None,
        unjudged: false,
        hook: false,
        hook_for: None,
        parameters: false,
    };
}

std::thread_local! {
    static FAULT: Cell<Fault> = const { Cell::new(Fault::None) };
    static BUSY: Cell<bool> = const { Cell::new(false) };
    static REFUSED: Cell<u32> = const { Cell::new(0) };
    /// The items the toy holds now, in a static as a service with statics holds them: a case that ends with a module loaded leaves it above 0.
    pub static HELD: Cell<usize> = const { Cell::new(0) };
    static HOOK_CALLS: Cell<u32> = const { Cell::new(0) };
    static SHAPE: Cell<Shape> = const { Cell::new(Shape::TABLE) };
}

fn shape() -> Shape {
    SHAPE.with(|s| s.get())
}

fn fault() -> Fault {
    FAULT.with(|f| f.get())
}

const KIND: u32 = 1;
const KINDS: [(u32, u32); 1] = [(KIND, 12 | KIND_GENERIC)];
const TABLE: &str = "page_rows";
/// A consumer nobody takes down: a row leased to it stays.
const NOBODY: u8 = 59;

pub struct Toy {
    table: Option<u32>,
    items: Vec<(u8, u32)>,
    detaches: u32,
    stops: u32,
    /// The modules that had rows, for the fault that keeps them.
    left: Vec<u8>,
}

impl<C: CoreApi> Provider<C> for Toy {
    fn start_in(core: &C, slot: &mut core::mem::MaybeUninit<Toy>) -> Result<(), Status> {
        let table = if shape().table_pool {
            let t = core.table(name_hash(TABLE));
            if t < 0 {
                return Err(t);
            }
            Some(t as u32)
        } else {
            None
        };
        slot.write(Toy {
            table,
            items: Vec::new(),
            detaches: 0,
            stops: 0,
            left: Vec::new(),
        });
        Ok(())
    }

    fn detach(&mut self, core: &C, consumer: ConsumerId) {
        if fault() == Fault::RemoveCountsAgain {
            self.detaches += 1;
        }
        if shape().runtime_claim && fault() != Fault::ClaimNeverReleased {
            for item in self.items.iter().filter(|i| i.0 == consumer.get()) {
                core.pool_release(SLOTS, consumer, item.1 as u8);
            }
        }
        if fault() != Fault::KeptNeverReleased {
            self.items.retain(|i| i.0 != consumer.get());
        }
        HELD.with(|h| h.set(self.items.len()));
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
        if shape().runtime_claim {
            let r = core.pool_claim(SLOTS, consumer.id(), key as u8);
            if r != 0 {
                return Err(if fault() == Fault::ClaimAnswersOtherCode {
                    E_FORMAT
                } else {
                    r
                });
            }
        }
        let leased = if fault() == Fault::KeepsRow {
            NOBODY
        } else {
            id
        };
        let at = match self.table {
            Some(t) if fault() != Fault::TakesNoRow => {
                core.table_add(t, leased, key, &key.to_be_bytes())
            }
            _ => 0,
        };
        if at < 0 {
            return Err(match fault() {
                Fault::FullAnswersOtherCode => E_FORMAT,
                _ => at,
            });
        }
        // a toy that keeps a limit holds every key of a module, else one item for each module
        match shape().keeps {
            Some(keeps) => {
                self.items.retain(|i| *i != (id, key));
                if self.items.len() >= keeps {
                    return Err(dkrt_sdk::E_POOL);
                }
            }
            None => self.items.retain(|i| i.0 != id),
        }
        self.items.push((id, key));
        if shape().parameters && fault() == Fault::KeepsParameters {
            self.left.push(id);
        }
        HELD.with(|h| h.set(self.items.len()));
        Ok(())
    }
}

/// The pool `slots` as a claim names it.
const SLOTS: ResourceId = ResourceId::new(name_hash("toy"), name_hash("slots"));

/// The track on which the toy has no parameter.
pub const ABSENT: u32 = 5;
const RANGE: (i32, i32) = (0, 1000);

impl<C: CoreApi> ParameterStore<C> for Toy {
    /// Two rows for each item, in the order of the items.
    fn row_code(
        &self,
        core: &C,
        at: &ParameterPlace,
        track: Option<Track>,
        range: &mut ParameterRange,
    ) -> Result<RowCode, Status> {
        let slot = match fault() {
            Fault::KeepsParameters => self.left.iter().position(|&o| o == at.owner),
            _ => self.items.iter().position(|i| i.0 == at.owner),
        };
        let row = slot.ok_or(E_NOT_FOUND)? as u32 * 2 + u32::from(at.in_kind);
        if track.is_some_and(|t| t.0 == ABSENT) {
            if fault() == Fault::WritesAndRefuses {
                // SAFETY: a word of the fake memory
                unsafe { core.wr(0x3800, row + 1) };
            }
            return Err(E_NOT_FOUND);
        }
        *range = ParameterRange {
            min: RANGE.0,
            max: RANGE.1 + i32::from(fault() == Fault::StatesAWiderRange),
            def: 10,
        };
        Ok(RowCode(match fault() {
            Fault::SharesRowCode => 10,
            _ => 10 + row,
        }))
    }
}

/// The names of the two parameters each module declares.
const NAMES: [&str; 2] = ["one", "two"];

/// Put the parameter table of the module that loads into the core, when the toy has the part.
fn declare(i: &mut Init) {
    if !shape().parameters {
        return;
    }
    let names = match fault() {
        Fault::NamesTwoKnobsAlike => [NAMES[0]; 2],
        _ => NAMES,
    };
    let parameters = names
        .map(|name| DeclaredParameter {
            id: name_hash(name),
            unit_kind: unit_kind::MACHINE,
            unit: 0,
            max: RANGE.1,
            ..DeclaredParameter::EMPTY
        })
        .to_vec();
    let table = DeclaredFake {
        parameters,
        ..DeclaredFake::default()
    };
    i.core.declared.borrow_mut().insert(i.rec as u8 + 1, table);
}

/// The parameters of module `a`.
fn declared() -> Vec<Declared> {
    NAMES
        .map(|name| Declared {
            id: TargetId::new(name_hash("fake"), name_hash(name)),
            kit: false,
            min: RANGE.0,
            max: RANGE.1,
        })
        .to_vec()
}

fn state(_core: &FakeCore) -> Vec<u32> {
    dkrt_test_support::subject::<Toy, _>(|t| {
        let mut v: Vec<u32> = t.items.iter().flat_map(|i| [i.0 as u32, i.1]).collect();
        v.push(t.detaches);
        v
    })
}

fn image(core: &mut FakeCore) {
    if !shape().table_pool {
        return;
    }
    let readers = Readers::UI | Readers::TASK | Readers::ABOVE_UI;
    let desc = TableDesc::new(name_hash(TABLE), 2, 0, readers, 0, 0, &[4]).expect("the table");
    core.set_tables(&[desc], 0);
}

fn keys() -> KeysCopy {
    KeysCopy::empty()
}

fn init_a(i: &mut Init) {
    declare(i);
    i.record(KIND, &0x100u32.to_be_bytes());
}
fn init_b(i: &mut Init) {
    declare(i);
    i.record(KIND, &0x200u32.to_be_bytes());
}
fn init_a_changed(i: &mut Init) {
    declare(i);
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

fn init_keys<const BASE: u32, const N: u32>(i: &mut Init) {
    for key in 0..N {
        i.record(KIND, &(BASE + key).to_be_bytes());
    }
}

fn claiming_from<const BASE: u32, const N: u32>(sel: u32) -> Module {
    let keys_of: &'static [u32] = Vec::leak((0..N).map(|k| BASE + k).collect());
    Module {
        sel,
        keys,
        groups: Box::leak(Box::new([(KIND, keys_of)])),
        init: init_keys::<BASE, N>,
        dsp: Dsp::default(),
    }
}

/// A module that claims `N` items of the pool.
pub fn claiming<const N: u32>() -> Module {
    claiming_from::<0x300, N>(0)
}

/// Another module that claims `N` items: other keys, another place in the selection.
pub fn claiming_others<const N: u32>() -> Module {
    claiming_from::<0x400, N>(1)
}

pub struct ToyRecipe;

impl Recipe for ToyRecipe {
    type P = Toy;
    const WORK: Work = Work::Nothing("a test service: no load or save");
    const NAME: &'static str = "toy";
    fn parts(b: RowBuilder<Toy>) -> RowBuilder<Toy> {
        let b = b.records(&KINDS);
        if shape().parameters {
            b.parameters()
        } else {
            b
        }
    }
}

fn manifest(len: u32, shape: Shape) -> ServiceManifest {
    let mut claims = Vec::new();
    if shape.table_pool {
        claims.push("rows = 1");
    }
    if shape.keeps.is_some() {
        claims.push("slots = 1");
    }
    let mut text = format!(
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
claims = {{ {} }}
[[export]]
name = "dk_service_query_v1"
"#,
        claims.join(", ")
    );
    if shape.table_pool {
        text += &format!(
            "[[service.resource]]\nname = \"rows\"\ntitle = \"rows\"\nlimit = \"device:{TABLE}\"\nlimit_kind = \"budget\"\nlabel = \"ROWS\"\nunit = \"rows\"\n"
        );
    }
    if let Some(limit) = shape.counted {
        let limit = if limit.parse::<u32>().is_ok() {
            limit.to_string()
        } else {
            format!("\"{limit}\"")
        };
        text += &format!(
            "[[service.resource]]\nname = \"slots\"\ntitle = \"slots\"\nlimit = {limit}\nlimit_kind = \"budget\"\nlabel = \"SLOT\"\nunit = \"slots\"\n"
        );
    }
    if shape.unjudged {
        text += "[[service.resource]]\nname = \"borrowed\"\ntitle = \"borrowed\"\ndraws_from = \"slots\"\nlimit_kind = \"budget\"\nlabel = \"BORR\"\nunit = \"slots\"\n";
    }
    if shape.hook {
        text += "[[hook]]\nname = \"cf.toy.hook.x\"\nentry = \"x\"\n";
        if let Some(device) = shape.hook_for {
            text += &format!("devices = [\"{device}\"]\n");
        }
    }
    ServiceManifest::parse(&text).expect("the toy manifest")
}

fn fire() {
    HOOK_CALLS.with(|c| c.set(c.get() + 1));
    if fault() == Fault::HookEntersOwner && BUSY.with(|b| b.get()) {
        REFUSED.with(|r| r.set(r.get() + 1));
    }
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

/// Break `fault` in the toy of a run that exists.
pub fn set_fault(f: Fault) {
    FAULT.with(|c| c.set(f));
}

/// The toy with the table pool and the hook, on the first device of its manifest, with `fault`.
pub fn run(f: Fault) -> ServiceRun {
    run_shaped(f, Shape::TABLE)
}

/// The toy of `shape` on the first device of its manifest, with `fault`.
pub fn run_shaped(f: Fault, shape: Shape) -> ServiceRun {
    FAULT.with(|c| c.set(f));
    SHAPE.with(|c| c.set(shape));
    let m = manifest(
        if f == Fault::KindOfOtherLength {
            16
        } else {
            12
        },
        shape,
    );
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
        parked: |_, _, _| false,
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
    let mut hooks = Hooks::default();
    if shape.hook && f != Fault::HookNeverFires {
        hooks.fire("cf.toy.hook.x", fire);
    }
    let mut run = ServiceRun::new(fixture, m, shape.hook.then(guard), hooks);
    if shape.parameters {
        run.parameters = declared();
        run.absent_track = Some(ABSENT);
    }
    run
}
