use super::ReloadState::*;
use super::*;

/// A carry with nothing held and an arena that has nothing to give: these tests are about the states (`carried_state/tests.rs` holds the blocks' side).
struct NoBlocks;

impl Blocks for NoBlocks {
    unsafe fn alloc(&mut self, _: u32) -> Option<crate::package::loader::Block> {
        None
    }
    unsafe fn free(&mut self, _: dkrt_abi::dev_addr::DevAddr) {}
}

fn nothing() -> (CarriedState, NoBlocks) {
    (CarriedState::NEW, NoBlocks)
}

fn at(s: ReloadState) -> ReloadState {
    s
}

#[test]
fn a_reload_that_ends_well_is_idle_and_not_torn() {
    let (mut c, mut a) = nothing();
    let mut s = at(Idle);
    s.call();
    assert!(s.is_called() && !s.is_waiting() && !s.is_torn());
    unsafe { s.done(&mut c, &mut a) };
    assert_eq!(s, Idle);
}

#[test]
fn a_pending_restore_is_waiting_and_torn_until_it_ends() {
    let (mut c, mut a) = nothing();
    let mut s = at(Called);
    unsafe { s.failed(true, Some(false), &mut c, &mut a) };
    assert_eq!(s, Restoring);
    assert!(s.is_waiting() && s.is_torn());
    // the call that finishes it does not look at the members: what is known stays
    unsafe { s.failed(false, None, &mut c, &mut a) };
    assert_eq!(s, Down);
    assert!(!s.is_waiting() && s.is_torn());
}

#[test]
fn a_refusal_before_the_take_down_is_not_torn() {
    let (mut c, mut a) = nothing();
    let mut s = at(Called);
    unsafe { s.failed(false, Some(false), &mut c, &mut a) };
    assert_eq!(s, Idle);
    assert!(!s.is_torn());
    let mut s = at(Called);
    unsafe { s.failed(false, Some(true), &mut c, &mut a) };
    assert_eq!(s, Down);
}

#[test]
fn a_retained_closure_waits_and_is_not_torn() {
    let (mut c, mut a) = nothing();
    let mut s = at(Called);
    unsafe { s.wait_attaching(&mut c, &mut a) };
    assert!(s.is_waiting() && !s.is_torn());
    unsafe { s.stop_waiting(&mut c, &mut a) };
    assert_eq!(s, Idle);
    unsafe { s.wait_attaching(&mut c, &mut a) };
    unsafe { s.done(&mut c, &mut a) };
    assert_eq!(s, Idle);
}

#[test]
fn giving_up_a_restore_leaves_the_closure_down() {
    let (mut c, mut a) = nothing();
    let mut s = at(Restoring);
    unsafe { s.stop_waiting(&mut c, &mut a) };
    assert_eq!(s, Down);
    unsafe { s.stop_waiting(&mut c, &mut a) };
    assert_eq!(s, Down, "idempotent");
}

#[test]
fn call_does_not_step_back_and_reset_forgets_everything() {
    let (mut c, mut a) = nothing();
    let mut s = at(Down);
    s.call();
    assert_eq!(s, Down);
    unsafe { s.reset(&mut c, &mut a) };
    assert_eq!(s, Idle);
    assert!(!s.is_called());
}

/// An arena that hands out one block at a time and counts the blocks that are out.
struct Counting {
    out: usize,
    bytes: [u8; 16],
}

impl Blocks for Counting {
    unsafe fn alloc(&mut self, _: u32) -> Option<crate::package::loader::Block> {
        self.out += 1;
        Some(crate::package::loader::Block {
            ptr: self.bytes.as_mut_ptr(),
            addr: dkrt_abi::dev_addr::DevAddr::new(0x4000),
        })
    }
    unsafe fn free(&mut self, _: dkrt_abi::dev_addr::DevAddr) {
        self.out -= 1;
    }
}

/// A service with a `State` part that asks for 16 bytes.
struct Stateful;

impl super::super::carried_state::Donor for Stateful {
    fn name(&self) -> u32 {
        1
    }
    fn versions(&self) -> Option<(u16, u16)> {
        Some((1, 1))
    }
    unsafe fn export_max(&self) -> usize {
        16
    }
    unsafe fn export(&self, _: &mut [u8]) -> usize {
        0
    }
    unsafe fn import(&self, _: Option<(u16, &[u8])>) -> i32 {
        0
    }
}

/// A service reload that the fit refuses (`PackageManager::reload` answers `Short` before any take-down) ends as `failed(false, Some(false))`: the blocks it took for the state
/// are given back, and the reload is idle and not torn. The table of the old file is put back by `reload_closure` right after, and the manifest read of it is the same as before.
#[test]
fn a_service_reload_refused_by_the_fit_gives_back_the_carried_arena() {
    let mut c = CarriedState::NEW;
    let mut a = Counting {
        out: 0,
        bytes: [0; 16],
    };
    let members = [dkrt_abi::PROVIDER_BASE];
    unsafe {
        assert_eq!(
            c.reserve(&members, |_| Some(Stateful), &mut a),
            dkrt_sdk::OK
        );
        assert_eq!(
            a.out, 1,
            "the room for the state is taken before the take-down"
        );
        let mut s = at(Idle);
        s.call();
        s.failed(false, Some(false), &mut c, &mut a);
        assert_eq!(s, Idle);
        assert!(!s.is_torn());
        assert_eq!(a.out, 0, "the refusal released the reservation");
        assert_eq!(c.held_bytes(), 0);
    }
}
