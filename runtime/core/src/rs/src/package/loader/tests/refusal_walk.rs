//! The runtime's half of a refused load: a module that uses several services in one load, a later service refuses, and the loader tells every earlier one to give back what it took.
//! (Each real service proves for itself that `detach` leaves nothing: `runtime/core/service-suite`.) Three fake providers that own different record kinds log each call with the
//! owner it was for, and hold a row per owner (taken in `attach`, one more per record in `apply`) that only `detach` vacates. They run over the real rows (`provider_rows`), the
//! real walks (`registry::check_with`, `Loader::package_attach_walk` and `package_detach_walk` through the seams of `Session`) and the real loader state of the fakes in `tests.rs`.
//!
//! Not reachable here: a refusal in the services' `commit` (the loader's undo of it is `RealRegistry::remove`, which a host test replaces by the cleanup tests' hook) and a pool
//! claim of the core (it needs the manager's ledger). The step after `apply` that can refuse is the payload walk; it is covered with a payload whose body is not in a staged file.
use super::payloads::payload_file;
use super::seam_tests::{set_reg, shared};
use super::*;
use crate::package::fixture_provider::Fixture;
use crate::package::provider_rows::{self, RowSource};
use dkheader::name_hash;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::package::PackageId;
use dkrt_abi::provider::{Consumer, ConsumerId, Payloads, Provider, Records, Step};
use dkrt_abi::service::{check_step, ServiceTable};
use dkrt_lifecycle::PackageCode;
use std::sync::Mutex;

/// One call a provider heard: (provider 1..3, call, argument, the reload phase `live_op` it saw). The argument is the owner for `attach`, `detach` and `retire`, the local kind
/// for `apply`, the check step for `check`.
type Call = (u32, &'static str, u32, u32);
static LOG: Mutex<Vec<Call>> = Mutex::new(Vec::new());
/// What the providers hold: (provider, owner, 0 for the row `attach` took, else the kind `apply` took).
static HELD: Mutex<Vec<(u32, u32, u32)>> = Mutex::new(Vec::new());
/// Where a provider refuses: (provider, call). It refuses with `-90 - provider`.
static REFUSE: Mutex<Option<(u32, &'static str)>> = Mutex::new(None);

fn lock<T>(m: &'static Mutex<T>) -> std::sync::MutexGuard<'static, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn refuses(n: u32, call: &'static str) -> bool {
    *lock(&REFUSE) == Some((n, call))
}

fn log(core: &impl CoreApi, n: u32, call: &'static str, arg: u32) {
    lock(&LOG).push((n, call, arg, core.live_op()));
}

/// The provider `N`: owns the kind 1 of its service, takes a row in `attach` and one in `apply`.
struct P<const N: u32>;

impl<const N: u32, C: CoreApi> Provider<C> for P<N> {
    fn start_in(_: &C, slot: &mut core::mem::MaybeUninit<P<N>>) -> Result<(), i32> {
        slot.write(P);
        Ok(())
    }
    fn attach(&mut self, c: &C, who: &Consumer<'_>) -> Result<(), i32> {
        let owner = who.id().get() as u32;
        log(c, N, "attach", owner);
        if refuses(N, "attach") {
            return Err(-90 - N as i32);
        }
        lock(&HELD).push((N, owner, 0));
        Ok(())
    }
    fn detach(&mut self, c: &C, who: ConsumerId) {
        log(c, N, "detach", who.get() as u32);
        lock(&HELD).retain(|h| !(h.0 == N && h.1 == who.get() as u32));
    }
}

impl<const N: u32, C: CoreApi> Records<C> for P<N> {
    fn check(&mut self, c: &C, step: u32, _: &dkrt_abi::service::CheckCtx) -> Result<(), i32> {
        log(c, N, "check", step);
        if refuses(N, "check") && step == check_step::COUNTS {
            return Err(-90 - N as i32);
        }
        Ok(())
    }
    fn apply(&mut self, c: &C, kind: u32, _: &[u8], who: &Consumer<'_>) -> Result<(), i32> {
        log(c, N, "apply", kind);
        // taken before the refusal, so that only a `detach` of the refusing provider leaves nothing
        lock(&HELD).push((N, who.id().get() as u32, kind));
        if refuses(N, "apply") {
            return Err(-90 - N as i32);
        }
        Ok(())
    }
}

impl<const N: u32, C: CoreApi> Payloads<C> for P<N> {
    fn install(&mut self, c: &C, kind: u16, _: Option<&[u8]>, _: ConsumerId) -> Result<Step, i32> {
        log(c, N, "install", kind as u32);
        Ok(Step::Done)
    }
    fn retire(&mut self, c: &C, who: ConsumerId) -> Step {
        log(c, N, "retire", who.get() as u32);
        Step::Done
    }
}

const NAMES: [&str; 3] = ["wr-alpha", "wr-beta", "wr-gamma"];

fn row<const N: u32>() -> RowSource<'static> {
    Fixture::of::<P<N>>(NAMES[N as usize - 1])
        .records::<P<N>>(&[(1, 12)])
        .payloads::<P<N>>()
        .source()
}

/// A `register` section with one record of kind 1 of each provider, in the order alpha, beta, gamma (the head of a record: service, kind and length, a body word).
fn section() -> Vec<u8> {
    let mut b = Vec::new();
    for w in [0x444b_5247u32, dkrt_abi::regcheck::VERSION, 0, 3] {
        b.extend_from_slice(&w.to_be_bytes());
    }
    for name in NAMES {
        for w in [name_hash(name), 1 << 16 | 12, 0] {
            b.extend_from_slice(&w.to_be_bytes());
        }
    }
    b
}

const MODULE: usize = 3;
const OWNER: u32 = MODULE as u32 + 1;

/// The three rows in the table (callback order alpha, beta, gamma) and module 3 with its section; dropping it takes the rows out and puts the machines row back.
struct World {
    l: Box<Fake>,
    block: Vec<u8>,
    ids: [PackageId; 3],
}

impl World {
    unsafe fn new() -> World {
        let _ = crate::package::handlers::services();
        provider_rows::remove(machines_rec());
        let l = Box::new(loader_of(Init::Ok, module_file()));
        let ids = [0, 1, 2].map(|i| PackageId((PROVIDER_BASE + i) as u8));
        assert_eq!(provider_rows::add(PROVIDER_BASE, row::<1>(), Some(10)), OK);
        assert_eq!(
            provider_rows::add(PROVIDER_BASE + 1, row::<2>(), Some(20)),
            OK
        );
        assert_eq!(
            provider_rows::add(PROVIDER_BASE + 2, row::<3>(), Some(30)),
            OK
        );
        let block = section();
        set_reg(MODULE, block.as_ptr(), block.len() as u32);
        let m = records::test_module(MODULE);
        m.base = 0x4000_0000;
        m.size = 48;
        lock(&LOG).clear();
        lock(&HELD).clear();
        *lock(&REFUSE) = None;
        crate::package::reload::set_phase(0);
        World { l, block, ids }
    }

    /// The module's records out (a module with none is attached to every provider it needs, by `attach` alone).
    unsafe fn without_records(&self) {
        set_reg(MODULE, core::ptr::null(), 0);
    }

    /// `PackageCode::attach` of module 3 over the three services.
    unsafe fn attach(&mut self) -> Result<Step, i32> {
        let mut s = shared(&mut self.l);
        let (.., mut host) = s.seams();
        host.attach(PackageId(MODULE as u8), &self.ids)
    }

    unsafe fn detach(&mut self) {
        let mut s = shared(&mut self.l);
        let (.., mut host) = s.seams();
        host.detach(PackageId(MODULE as u8), &self.ids);
    }

    /// The registry walker's check of the section over the three services (the services only: the machines row is not in the table).
    unsafe fn check(&self) -> i32 {
        let table = ServiceTable {
            rows: provider_rows::walk_rows(&self.ids),
            ..crate::package::handlers::services()
        };
        crate::package::registry::check_with(
            table,
            self.block.as_ptr(),
            self.block.len() as u32,
            48,
            0,
        )
    }
}

fn machines_rec() -> usize {
    PROVIDER_BASE + dkrt_sdk::PROVIDER_MAX - 1
}

impl Drop for World {
    fn drop(&mut self) {
        unsafe {
            for i in 0..3 {
                provider_rows::remove(PROVIDER_BASE + i);
            }
            provider_rows::add(
                machines_rec(),
                crate::package::handlers::test_seams::machines_row(),
                Some(200),
            );
            crate::package::reload::set_phase(0);
        }
        *lock(&REFUSE) = None;
    }
}

/// The calls so far, without the phase, and forgotten.
fn calls() -> Vec<(u32, &'static str, u32)> {
    core::mem::take(&mut *lock(&LOG))
        .into_iter()
        .map(|(n, c, a, _)| (n, c, a))
        .collect()
}

fn held() -> Vec<(u32, u32, u32)> {
    lock(&HELD).clone()
}

fn refuse_at(n: u32, call: &'static str) {
    *lock(&REFUSE) = Some((n, call));
}

const OK_ATTACH: [(u32, &str, u32); 6] = [
    (1, "attach", OWNER),
    (2, "attach", OWNER),
    (3, "attach", OWNER),
    (1, "apply", 1),
    (2, "apply", 1),
    (3, "apply", 1),
];

/// The same module loads: every provider is attached once and applied once, and the next detach leaves nothing.
unsafe fn loads_afterwards(w: &mut World) {
    *lock(&REFUSE) = None;
    assert_eq!(w.attach(), Ok(Step::Done));
    assert_eq!(calls(), OK_ATTACH, "every provider is applied once");
    assert_eq!(held().len(), 6, "each took its row and its record");
    w.detach();
    assert_eq!(
        calls(),
        [
            (3, "detach", OWNER),
            (2, "detach", OWNER),
            (1, "detach", OWNER)
        ],
        "the take-down is the last row first"
    );
    assert_eq!(held(), [], "nothing is left");
}

#[test]
fn a_refusal_in_the_check_of_the_last_provider_applies_nothing() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut w = World::new();
        refuse_at(3, "check");
        assert_eq!(w.check(), -93, "the reason is the refusing provider's");
        assert_eq!(
            calls(),
            [(1, "check", 0), (2, "check", 0), (3, "check", 0)],
            "the step runs over the rows in table order and stops at the refusal"
        );
        // the loader returns the refusal from its commit and never walks the module's attach: nothing was applied or taken
        assert_eq!(held(), []);
        loads_afterwards(&mut w);
    }
}

#[test]
fn a_refusal_in_apply_of_the_last_provider_detaches_every_one_once_and_the_module_loads_afterwards()
{
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut w = World::new();
        // in `attach` of the last: the earlier ones attached, the walk undid it for every row, the last first (the refusing one too: its `detach` is idempotent)
        refuse_at(3, "attach");
        assert_eq!(w.attach(), Err(-93), "the refusing provider's reason");
        assert_eq!(
            calls(),
            [
                (1, "attach", OWNER),
                (2, "attach", OWNER),
                (3, "attach", OWNER),
                (3, "detach", OWNER),
                (2, "detach", OWNER),
                (1, "detach", OWNER),
            ]
        );
        assert_eq!(held(), [], "the rows made for the module are vacated");
        loads_afterwards(&mut w);

        // in the `apply` of its record: it took the record before it refused, and its `detach` gives it back, with the others'
        refuse_at(3, "apply");
        assert_eq!(w.attach(), Err(-93));
        assert_eq!(
            calls(),
            [
                (1, "attach", OWNER),
                (2, "attach", OWNER),
                (3, "attach", OWNER),
                (1, "apply", 1),
                (2, "apply", 1),
                (3, "apply", 1),
                (3, "detach", OWNER),
                (2, "detach", OWNER),
                (1, "detach", OWNER),
            ]
        );
        assert_eq!(held(), [], "the refusing provider is not left half applied");
        loads_afterwards(&mut w);

        // a module with no records: the walk of `attach` alone undoes the providers that attached before the refusing one; that one never held anything
        w.without_records();
        refuse_at(3, "attach");
        assert_eq!(w.attach(), Err(-93));
        assert_eq!(
            calls(),
            [
                (1, "attach", OWNER),
                (2, "attach", OWNER),
                (3, "attach", OWNER),
                (2, "detach", OWNER),
                (1, "detach", OWNER),
            ]
        );
        assert_eq!(held(), []);
        *lock(&REFUSE) = None;
        assert_eq!(w.attach(), Ok(Step::Done));
        assert_eq!(
            calls(),
            [
                (1, "attach", OWNER),
                (2, "attach", OWNER),
                (3, "attach", OWNER)
            ]
        );
        w.detach();
        assert_eq!(held(), []);
    }
}

#[test]
fn a_refusal_of_the_middle_provider_never_applies_the_one_after_it() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut w = World::new();
        // in `attach`: the walk stops at the second row, the third never attaches or applies, and is told to detach (idempotent) with the others
        refuse_at(2, "attach");
        assert_eq!(w.attach(), Err(-92));
        assert_eq!(
            calls(),
            [
                (1, "attach", OWNER),
                (2, "attach", OWNER),
                (3, "detach", OWNER),
                (2, "detach", OWNER),
                (1, "detach", OWNER),
            ]
        );
        assert_eq!(held(), []);
        loads_afterwards(&mut w);

        // in the `apply` of its record: every attach came first, the third provider's record is never applied
        refuse_at(2, "apply");
        assert_eq!(w.attach(), Err(-92));
        assert_eq!(
            calls(),
            [
                (1, "attach", OWNER),
                (2, "attach", OWNER),
                (3, "attach", OWNER),
                (1, "apply", 1),
                (2, "apply", 1),
                (3, "detach", OWNER),
                (2, "detach", OWNER),
                (1, "detach", OWNER),
            ]
        );
        assert_eq!(held(), []);
        loads_afterwards(&mut w);
    }
}

#[test]
fn a_refusal_of_a_payload_after_apply_gives_every_provider_back() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut w = World::new();
        // the module's header table carries a payload for the last provider; no staged file holds its body, so the install step refuses with `E_FORMAT` after every record was applied
        let file = payload_file(
            &[dkheader::Need {
                service: name_hash(NAMES[2]),
                min_version: 0,
                hard: true,
            }],
            &[dkheader::Payload {
                service: name_hash(NAMES[2]),
                kind: 7,
                offset: 0,
                bytes: 1,
            }],
            &[0],
        );
        w.l.capture(MODULE, &file);
        assert_eq!(w.attach(), Err(E_FORMAT));
        assert_eq!(
            calls(),
            [
                (1, "attach", OWNER),
                (2, "attach", OWNER),
                (3, "attach", OWNER),
                (1, "apply", 1),
                (2, "apply", 1),
                (3, "apply", 1),
                (3, "retire", OWNER),
                (3, "detach", OWNER),
                (2, "detach", OWNER),
                (1, "detach", OWNER),
            ],
            "the owner retires, then the records go, the last row first"
        );
        assert_eq!(held(), []);
        // a version of the module with no payload loads
        w.l.capture(MODULE, &payload_file(&[], &[], &[]));
        loads_afterwards(&mut w);
    }
}

#[test]
fn a_replacement_that_is_refused_has_torn_down_the_old_version_and_gives_the_services_back() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut w = World::new();
        // the old version is up
        assert_eq!(w.attach(), Ok(Step::Done));
        assert_eq!(calls(), OK_ATTACH);
        assert_eq!(held().len(), 6);
        // the reload job's phase is on from the checks of the new file until its end; the old version is torn down first (`Job::torn`: the module is not loaded unless the new
        // file loads), so the new version meets services that hold nothing for the module
        crate::package::reload::set_phase(OWNER as u8);
        w.detach();
        assert_eq!(
            held(),
            [],
            "the old version's rows are gone before the new one is attached"
        );
        // the new version is refused by the last provider: the services that attached are told once more, and the module stays not loaded
        refuse_at(3, "attach");
        assert_eq!(w.attach(), Err(-93));
        let seen = core::mem::take(&mut *lock(&LOG));
        assert_eq!(
            seen.iter().map(|c| (c.0, c.1, c.2)).collect::<Vec<_>>(),
            [
                (3, "detach", OWNER),
                (2, "detach", OWNER),
                (1, "detach", OWNER),
                (1, "attach", OWNER),
                (2, "attach", OWNER),
                (3, "attach", OWNER),
                (3, "detach", OWNER),
                (2, "detach", OWNER),
                (1, "detach", OWNER),
            ],
            "the old version's detach, the new version's attach and its undo"
        );
        assert!(
            seen.iter().all(|c| c.3 == OWNER),
            "every provider saw the reload phase of the module"
        );
        assert_eq!(held(), [], "the module is not loaded and holds nothing");
        // the job ends; the new version loads as any module would
        crate::package::reload::set_phase(0);
        loads_afterwards(&mut w);
    }
}
