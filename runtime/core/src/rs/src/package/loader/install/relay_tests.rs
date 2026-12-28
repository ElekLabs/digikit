//! The installer's relay path on the fake platform: the plan of a batch (patch, claim, join) and its execution against the pool: the order of the writes, the one patch of the site, the
//! single owner, many owners of a chain site in callback order, stop and reinstall, the missing pool and the gate of a task site. The bytes of an entry and the rules of the pool have their own
//! tests (`relay/entry/tests.rs`, `relay/pool/tests.rs`); these cover the seam between them and the installer.
use super::*;
use crate::fake_platform::{FakePlatform, PlatformCall};
use crate::test_lock::LOCK;
use dkheader::{CTX_IRQ, CTX_UI};
use dkrt_abi::profiles;
use std::boxed::Box;
use std::sync::MutexGuard;
use std::vec::Vec;

const BASE: u32 = 0x4100_0000;
const SIZE: u32 = 0x1000;
const POOL: u32 = 0x2000_0000;
const SHARED: u32 = 0x3000_0000;
const SITE: u32 = 0x1000_0000;
const ENTRY: u32 = dkheader::RELAY_ENTRY_BYTES;
const DESC: u32 = POOL + 32;
const STOCK: [u8; 8] = [0x70, 0x06, 0xb2, 0x80, 0x67, 0x00, 0x00, 0x20];

fn hook(addr: u32, ctx: u8, relay: bool) -> HookItem {
    policy_hook(addr, ctx, relay, RelayPolicy::Single)
}

fn policy_hook(addr: u32, ctx: u8, relay: bool, policy: RelayPolicy) -> HookItem {
    HookItem {
        addr,
        len: 8,
        check: crate::package::loader::port::bytes_check(&STOCK),
        entry: 0x40,
        ctx,
        mode: if relay {
            HookMode::Relay {
                tail: TailBuild::plain(8).unwrap(),
                policy,
            }
        } else {
            HookMode::Plain
        },
    }
}

/// The test lock with the package installed (the installer asks the resident's table) and no log sink: the installer logs its gate (`trace::emit`), and a sink that another test has set would run on this thread.
fn turn() -> MutexGuard<'static, ()> {
    let guard = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    // SAFETY: the lock is held, so no other test uses the sinks
    unsafe { crate::dlog::test_reset_sinks() };
    guard
}

fn fake() -> FakePlatform {
    let f = FakePlatform::new(profiles::DN2);
    for site in [SITE, SITE + 0x100, SITE + 0x200] {
        f.put_code(site, &STOCK);
    }
    f
}

fn installer(entries: u32) -> Installer {
    let mut ins = Installer::new();
    ins.locate(RelayPool::test_at(POOL, entries, SHARED).unwrap());
    ins
}

/// Whether the pool holds an entry for the site at `addr`.
fn claimed(ins: &Installer, addr: u32) -> bool {
    ins.pool.find(addr, 8).is_some()
}

/// The callback of the first row of the site whose entry is at `entry`: head, then the row word of that cell (0: no row).
fn first_row(f: &FakePlatform, entry: u32) -> u32 {
    let head = word(f, entry + 32);
    if head == 0 {
        0
    } else {
        word(f, head + 4)
    }
}

fn code(f: &FakePlatform, addr: u32, n: usize) -> Vec<u8> {
    let mut out = std::vec![0u8; n];
    unsafe { f.read_code(addr, &mut out) };
    out
}

fn word(f: &FakePlatform, addr: u32) -> u32 {
    u32::from_be_bytes(code(f, addr, 4).try_into().unwrap())
}

fn writes_at(f: &FakePlatform, addr: u32) -> usize {
    f.calls
        .borrow()
        .iter()
        .filter(|c| matches!(c, PlatformCall::Write { addr: a, .. } if *a == addr))
        .count()
}

unsafe fn install(ins: &mut Installer, f: &FakePlatform, rec: u8, h: HookItem) -> Result<(), i32> {
    ins.install(f, rec, &[h], &[], BASE, SIZE, &[])
}

/// An install of record `rec` that sorts at `order` in the callback order.
unsafe fn install_ordered(
    ins: &mut Installer,
    f: &FakePlatform,
    rec: u8,
    order: u32,
    h: HookItem,
) -> Result<(), i32> {
    ins.install_gated(
        f,
        rec,
        &[h],
        &[],
        BASE,
        SIZE,
        &[],
        &Gate::BOOT,
        sort_key(Some(order), rec as u32),
    )
}

#[test]
fn the_initial_installer_is_the_all_zero_value() {
    // SAFETY: every field of `Installer` is an integer, a bool or an array or struct of them (the pool is plain integers too), so all-zero is a valid value; it is compared field-wise
    // with `new()` (a byte view would read padding).
    let zero: Installer = unsafe { core::mem::zeroed() };
    let new = Installer::new();
    assert!(!zero.pool.is_located() && !new.pool.is_located());
    assert_eq!(zero.pool.free_count(), new.pool.free_count());
    assert_eq!((zero.n, zero.np, zero.ns), (new.n, new.np, new.ns));
    assert_eq!(zero.disarmed, new.disarmed);
}

#[test]
fn a_claim_writes_the_entry_then_patches_the_site_to_its_thunk_then_sets_the_row() {
    let _turn = turn();
    let f = fake();
    let mut ins = installer(2);
    unsafe { install(&mut ins, &f, 1, hook(SITE, CTX_IRQ, true)).unwrap() };
    assert_eq!(first_row(&f, POOL), BASE + 0x40, "the owner's row");
    let mut jmp = std::vec![0x4e, 0xf9];
    jmp.extend(POOL.to_be_bytes());
    jmp.extend([0x4e, 0x71]);
    assert_eq!(
        code(&f, SITE, 8),
        jmp,
        "jmp.l to the thunk, nop over the rest of the displaced bytes"
    );
    // under the mask: the entry is written and flushed, then the site is patched, and the row is set after
    let calls = f.calls.borrow();
    let at = |want: &dyn Fn(&PlatformCall) -> bool| calls.iter().position(|c| want(c)).unwrap();
    let mask = at(&|c| matches!(c, PlatformCall::Mask));
    let entry = at(&|c| matches!(c, PlatformCall::Write { addr, len: 128 } if *addr == POOL));
    let flush = at(&|c| matches!(c, PlatformCall::Flush { addr, len: 128 } if *addr == POOL));
    let site = at(&|c| matches!(c, PlatformCall::Write { addr, .. } if *addr == SITE));
    // the link of the cell: the head word is written once, non-zero
    let row =
        at(&|c| matches!(c, PlatformCall::Word { addr, value } if *addr == DESC && *value != 0));
    assert!(mask < entry && entry < flush && flush < site && site < row);
    assert!(claimed(&ins, SITE));
    assert_eq!(
        ins.count(),
        0,
        "a relay site is not in the table of the restorable sites"
    );
}

#[test]
fn locating_again_keeps_the_pool_and_its_claims() {
    let _turn = turn();
    let f = fake();
    let mut ins = installer(2);
    unsafe { install(&mut ins, &f, 1, hook(SITE, CTX_IRQ, true)).unwrap() };
    ins.locate(RelayPool::test_at(POOL + 0x1000, 2, SHARED).unwrap());
    assert!(
        claimed(&ins, SITE),
        "the claim of the first pool is still there"
    );
}

#[test]
fn a_second_relay_hook_on_an_owned_site_is_refused() {
    let _turn = turn();
    let f = fake();
    let mut ins = installer(2);
    unsafe { install(&mut ins, &f, 1, hook(SITE, CTX_IRQ, true)).unwrap() };
    f.calls.borrow_mut().clear();
    assert_eq!(
        unsafe { install(&mut ins, &f, 2, hook(SITE, CTX_IRQ, true)) },
        Err(E_PLAN_OWNER)
    );
    assert!(f.calls.borrow().is_empty());
    assert_eq!(
        first_row(&f, POOL),
        BASE + 0x40,
        "the owner's row is untouched"
    );
}

#[test]
fn stop_takes_the_row_out_and_keeps_the_patch_and_the_entry_and_a_reinstall_adds_the_row_alone() {
    let _turn = turn();
    let f = fake();
    let mut ins = installer(2);
    unsafe { install(&mut ins, &f, 1, hook(SITE, CTX_IRQ, true)).unwrap() };
    let patched = code(&f, SITE, 8);
    unsafe { ins.restore(&f, 1) };
    assert_eq!(word(&f, DESC), 0, "no row: the stub continues");
    assert_eq!(code(&f, SITE, 8), patched, "the site stays patched");
    assert!(claimed(&ins, SITE), "the entry is kept");
    f.calls.borrow_mut().clear();
    // a reload: the same site again, by another record
    unsafe { install(&mut ins, &f, 2, hook(SITE, CTX_IRQ, true)).unwrap() };
    assert_eq!(writes_at(&f, SITE), 0, "no second patch of the site");
    assert_eq!(writes_at(&f, POOL), 0, "and the entry is not written again");
    assert_eq!(first_row(&f, POOL), BASE + 0x40);
    assert_eq!(code(&f, SITE, 8), patched);
    // the stock check of a relay hook at the patched site takes the claim as it is
    unsafe { ins.restore(&f, 2) };
    assert_eq!(
        unsafe { ins.check(&f, &[hook(SITE, CTX_IRQ, true)], &[], SIZE) },
        Ok(())
    );
}

#[test]
fn a_relay_hook_without_a_pool_or_in_a_full_pool_is_refused_with_no_call() {
    let _turn = turn();
    let f = fake();
    let mut ins = installer(1);
    unsafe { install(&mut ins, &f, 1, hook(SITE, CTX_IRQ, true)).unwrap() };
    f.calls.borrow_mut().clear();
    assert_eq!(
        unsafe { install(&mut ins, &f, 2, hook(SITE + 0x100, CTX_IRQ, true)) },
        Err(E_PLAN_FIT)
    );
    assert!(f.calls.borrow().is_empty());
    // no pool at all: another answer, from the check as from the install
    let mut none = Installer::new();
    assert_eq!(
        unsafe { install(&mut none, &f, 1, hook(SITE + 0x200, CTX_IRQ, true)) },
        Err(E_MISSING)
    );
    assert_eq!(
        unsafe { none.check(&f, &[hook(SITE + 0x200, CTX_IRQ, true)], &[], SIZE) },
        Err(E_MISSING)
    );
}

#[test]
fn a_batch_of_an_idle_relay_site_a_new_one_and_a_plain_hook_pairs_each_hook_with_its_step() {
    let _turn = turn();
    let f = fake();
    let mut ins = installer(2);
    unsafe {
        install(&mut ins, &f, 1, hook(SITE, CTX_IRQ, true)).unwrap();
        ins.restore(&f, 1);
    }
    f.calls.borrow_mut().clear();
    // the plain hook first, the idle site in the middle, the new relay site last
    let batch = [
        hook(SITE + 0x200, CTX_IRQ, false),
        hook(SITE, CTX_IRQ, true),
        hook(SITE + 0x100, CTX_IRQ, true),
    ];
    unsafe { ins.install(&f, 2, &batch, &[], BASE, SIZE, &[]).unwrap() };
    assert_eq!(
        word(&f, SITE + 0x200 + 2),
        BASE + 0x40,
        "the plain hook jumps to its entry"
    );
    assert_eq!(
        word(&f, SITE + 0x100 + 2),
        POOL + ENTRY,
        "the new relay site takes the free entry"
    );
    assert_eq!(writes_at(&f, SITE), 0, "the idle site is not patched again");
    assert_eq!(writes_at(&f, POOL), 0, "nor its entry written again");
    assert_eq!(
        code(&f, SITE + 0x200 + 6, 2),
        [0x4e, 0x71],
        "nop over the rest of the site"
    );
    assert_eq!(
        first_row(&f, POOL),
        BASE + 0x40,
        "the idle site's row is the new owner's"
    );
    assert_eq!(first_row(&f, POOL + ENTRY), BASE + 0x40);
    assert_eq!(ins.count(), 1);
    // the plain hook is restored to stock, the relay sites stay patched
    unsafe { ins.restore(&f, 2) };
    assert_eq!(code(&f, SITE + 0x200, 8), STOCK);
    assert_eq!(ins.count(), 0);
    assert!(claimed(&ins, SITE) && claimed(&ins, SITE + 0x100));
    assert_eq!(first_row(&f, POOL + ENTRY), 0);
}

#[test]
fn a_replacing_check_lets_a_hook_take_over_a_leaving_relay_site_only_at_the_same_address_and_length(
) {
    let _turn = turn();
    let f = fake();
    let mut ins = installer(2);
    unsafe { install(&mut ins, &f, 1, hook(SITE, CTX_IRQ, true)).unwrap() };
    f.calls.borrow_mut().clear();
    let replacing = |h: HookItem| unsafe { ins.check_replacing(&f, 1, &[h], &[], SIZE) };
    let mut longer = hook(SITE, CTX_IRQ, true);
    longer.len = 10;
    assert_eq!(replacing(longer), Err(E_PLAN_OWNER), "another length");
    let mut overlap = hook(SITE + 2, CTX_IRQ, true);
    overlap.len = 8;
    assert_eq!(replacing(overlap), Err(E_PLAN_OWNER), "another address");
    assert_eq!(
        replacing(hook(SITE, CTX_IRQ, false)),
        Err(E_PLAN_OWNER),
        "not a relay hook"
    );
    assert_eq!(
        replacing(hook(SITE, CTX_IRQ, true)),
        Ok(()),
        "the same site is taken over"
    );
    assert!(f.calls.borrow().is_empty(), "a check writes nothing");
}

#[test]
fn a_site_that_changes_before_the_mask_is_refused_and_claims_no_entry() {
    let _turn = turn();
    let f = fake();
    let mut ins = installer(1);
    *f.race_at_mask.borrow_mut() = Some(Box::new(|f| f.put_code(SITE + 3, &[0x77])));
    assert_eq!(
        unsafe { install(&mut ins, &f, 1, hook(SITE, CTX_IRQ, true)) },
        Err(E_HOOK_STOCK)
    );
    assert!(!claimed(&ins, SITE), "the entry is still free");
    assert_eq!(writes_at(&f, POOL), 0);
    assert_eq!(f.depth.get(), 0);
    // the site is stock again: the one entry is there for the next try
    *f.race_at_mask.borrow_mut() = None;
    f.put_code(SITE, &STOCK);
    unsafe { install(&mut ins, &f, 1, hook(SITE, CTX_IRQ, true)).unwrap() };
    assert!(claimed(&ins, SITE));
}

#[test]
fn two_services_on_a_chain_site_keep_the_callback_order_through_stop_and_reload() {
    let _turn = turn();
    let f = fake();
    let mut ins = installer(1);
    let chain = |ctx| policy_hook(SITE, ctx, true, RelayPolicy::Chain);
    unsafe {
        install_ordered(&mut ins, &f, 1, 20, chain(CTX_IRQ)).unwrap();
        install_ordered(&mut ins, &f, 2, 10, chain(CTX_IRQ)).unwrap();
    }
    let id = ins.pool.find(SITE, 8).unwrap();
    assert_eq!(
        unsafe { ins.pool.row_owners(&f, id) },
        [2, 1],
        "by order, not by load order"
    );
    assert_eq!(writes_at(&f, SITE), 1, "the site is patched once");
    unsafe {
        ins.restore(&f, 2);
        assert_eq!(ins.pool.row_owners(&f, id), [1]);
        install_ordered(&mut ins, &f, 2, 10, chain(CTX_IRQ)).unwrap();
        assert_eq!(
            ins.pool.row_owners(&f, id),
            [2, 1],
            "the reloaded service is back in its place"
        );
        // a replacing check of the one that reloads sees its own cell and a free one
        assert_eq!(
            ins.check_replacing(&f, 1, &[chain(CTX_IRQ)], &[], SIZE),
            Ok(())
        );
    }
}

#[test]
fn a_full_row_pool_refuses_at_plan_time_before_anything_is_written() {
    let _turn = turn();
    let f = fake();
    let mut ins = installer(2);
    let chain = policy_hook(SITE, CTX_UI, true, RelayPolicy::Chain);
    for rec in 0..dkheader::RELAY_ROWS as u8 {
        unsafe { install_ordered(&mut ins, &f, rec, rec as u32, chain).unwrap() };
    }
    f.calls.borrow_mut().clear();
    let other = policy_hook(SITE + 0x100, CTX_UI, true, RelayPolicy::Chain);
    assert_eq!(
        unsafe { install(&mut ins, &f, 60, chain) },
        Err(E_PLAN_FIT),
        "a join needs a cell"
    );
    assert_eq!(
        unsafe { install(&mut ins, &f, 60, other) },
        Err(E_PLAN_FIT),
        "so does a claim, and it takes no entry"
    );
    assert!(f.calls.borrow().is_empty(), "no write, no mask");
    assert!(!claimed(&ins, SITE + 0x100));
}

#[test]
fn a_ui_site_is_written_and_stopped_with_no_wait_and_a_task_site_only_with_the_tasks_parked() {
    let _turn = turn();
    let f = fake();
    let mut ins = installer(2);
    let unparked = [Park {
        tcb: 7,
        wait: POOL + 0x800,
        indirect: false,
        off: 0,
        made: 0,
    }];
    let gate = Gate {
        live: true,
        parks: Some(&unparked),
        op: Some(0),
    };
    let key = sort_key(None, 0);
    let go = |ins: &mut Installer, rec, ctx, site| unsafe {
        ins.install_gated(
            &f,
            rec,
            &[policy_hook(site, ctx, true, RelayPolicy::Chain)],
            &[],
            BASE,
            SIZE,
            &[],
            &gate,
            key,
        )
    };
    // a UI site: the gate is not asked
    assert_eq!(go(&mut ins, 1, CTX_UI, SITE), Ok(()));
    assert!(unsafe { ins.restore_gated(&f, 1, &gate) }.is_ok());
    // a task site: the task is not parked (its waiter word does not hold its TCB)
    assert_eq!(
        go(&mut ins, 2, CTX_TASK, SITE + 0x100),
        Err(E_BUSY),
        "start waits"
    );
    assert!(!claimed(&ins, SITE + 0x100) && f.depth.get() == 0);
    f.put_code(POOL + 0x800, &7u32.to_be_bytes());
    assert_eq!(
        go(&mut ins, 2, CTX_TASK, SITE + 0x100),
        Ok(()),
        "the task is parked now"
    );
    f.put_code(POOL + 0x800, &0u32.to_be_bytes());
    assert!(
        unsafe { ins.restore_gated(&f, 2, &gate) }.is_err(),
        "stop waits for the task as well"
    );
    assert!(
        unsafe { ins.pool.owned_by(&f, 2, None) },
        "the row is still there"
    );
    f.put_code(POOL + 0x800, &7u32.to_be_bytes());
    assert!(unsafe { ins.restore_gated(&f, 2, &gate) }.is_ok());
    assert!(!unsafe { ins.pool.owned_by(&f, 2, None) });
}

#[test]
fn a_hook_that_is_not_a_relay_hook_jumps_to_its_entry_and_touches_no_pool() {
    let _turn = turn();
    let f = fake();
    let mut ins = installer(2);
    unsafe { install(&mut ins, &f, 1, hook(SITE, CTX_IRQ, false)).unwrap() };
    assert_eq!(code(&f, SITE, 6), [0x4e, 0xf9, 0x41, 0x00, 0x00, 0x40]);
    assert_eq!(writes_at(&f, POOL), 0);
    unsafe { ins.restore(&f, 1) };
    assert_eq!(code(&f, SITE, 8), STOCK, "restored to stock");
    assert_eq!(ins.count(), 0);
}
