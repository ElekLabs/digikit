//! The send amounts of the tracks: kept in the settings, read back after a reload, written into the kit the firmware switches to.
mod fixture;
use dkrt_abi::mem::FwMem;
use dkrt_abi::profiles::DT2;
use dkrt_svc_fx::image::{self, DeviceFacts};
use dkrt_test_support::contract::{locked, Lifecycle};
use dkrt_test_support::{FakeCore, Provided};
#[allow(unused_imports)]
pub use fixture::file::{builder, DK_SVC_OWNER};
use fixture::probe::*;
use fixture::*;

/// `image_with_kit` for a device whose kit object holds the 16 Sound objects: track `t` of the kit starts at `SOUND_OFF + t * SOUND_STRIDE`, its array at 0x14 into the object,
/// and send cell `c` is the halfword `SEND_INDEX[c]` of that array.
const SOUND_OFF: u32 = 0x400;
const SOUND_STRIDE: u32 = 0x100;
const SEND_INDEX: [u32; 2] = [5, 6];

fn image_with_sounds(core: &mut FakeCore) {
    image(core);
    let facts = DeviceFacts {
        sound_off: SOUND_OFF,
        sound_stride: SOUND_STRIDE,
        send_index: SEND_INDEX,
        ..facts(KIT_CELL, 2, 13)
    };
    unsafe {
        assert_eq!(
            image::PageTable.bind_facts(core, &facts, [0, 0]),
            dkrt_sdk::OK
        )
    };
}

/// The halfword of the send knob of cell `cell` in track `track` of `kit`.
fn send_at(kit: u32, cell: usize, track: u32) -> u32 {
    kit + SOUND_OFF + SOUND_STRIDE * track + 0x14 + 2 * SEND_INDEX[cell]
}

/// The service's tables, zero as at the start, when a test of the kit begins and ends: the kit last seen is state of the tables, and a test that follows must not meet it.
struct FreshTables;

impl FreshTables {
    fn new() -> FreshTables {
        Self::zero();
        FreshTables
    }
    fn zero() {
        // SAFETY: the test holds the lock of the suite
        unsafe {
            core::ptr::write_volatile(core::ptr::addr_of_mut!(image::DKRT_FXP_NLOAD), 0);
            core::ptr::write_volatile(core::ptr::addr_of_mut!(image::DKRT_FXP_NINIT), 0);
        }
    }
}

impl Drop for FreshTables {
    fn drop(&mut self) {
        Self::zero();
    }
}

/// The amount a track's send knob shows, and the settings entry that keeps the amounts of the effect (16 bytes, one for each track).
fn stored_amounts(core: &FakeCore) -> Option<Vec<u8>> {
    core.settings
        .borrow()
        .iter()
        .find(|(k, _)| k.starts_with(b"fx/send/"))
        .map(|(_, v)| v.clone())
}

/// Each write of the amounts: the stored key and the 16 bytes.
fn saves(core: &FakeCore) -> Vec<(Vec<u8>, Vec<u8>)> {
    core.calls()
        .iter()
        .filter_map(|c| match c {
            dkrt_test_support::ServiceCall::SettingsPut(k, v) => Some((k.clone(), v.clone())),
            _ => None,
        })
        .collect()
}

/// The amounts are written when a turn changes them, under `fx/send/<id>` on the device; a pass with no turn and a kit switch write nothing.
#[test]
fn the_send_amounts_are_saved_at_each_turn_and_at_no_other_pass() {
    let _g = locked();
    let _fresh = FreshTables::new();
    let mut f = fixture(DT2.id);
    f.image = image_with_sounds;
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    assert_eq!(l.load(0, &f.a2), dkrt_sdk::OK);
    unsafe { l.core.wr(KIT_CELL, KIT_A) };
    pass(&l);
    assert_eq!(saves(&l.core), [], "a pass with no turn");
    unsafe { l.core.wr16(send_at(KIT_A, 0, 3), 40 << 8) };
    let mut want = vec![0u8; 16];
    want[3] = 40;
    let saved = [(b"fx/send/fake".to_vec(), want)];
    pass(&l);
    assert_eq!(saves(&l.core), saved, "the pass that sees the turn");
    pass(&l);
    assert_eq!(saves(&l.core), saved, "the pass after it");
    unsafe { l.core.wr(KIT_CELL, KIT_B) };
    pass(&l);
    assert_eq!(saves(&l.core), saved, "a kit switch");
    l.unload(0);
}

fn image_of_a_dotted_effect(core: &mut FakeCore) {
    image_with_sounds(core);
    core.name = String::from("em/lo..fi\0");
}

/// A module name may hold `..`: the amounts of such an effect are saved and come back like any other's.
#[test]
fn the_send_amounts_of_an_effect_whose_id_holds_two_dots_are_saved_and_come_back() {
    let _g = locked();
    let _fresh = FreshTables::new();
    let mut f = fixture(DT2.id);
    f.image = image_of_a_dotted_effect;
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    assert_eq!(l.load(0, &f.a2), dkrt_sdk::OK);
    unsafe { l.core.wr(KIT_CELL, KIT_A) };
    pass(&l);
    unsafe { l.core.wr16(send_at(KIT_A, 0, 3), 40 << 8) };
    pass(&l);
    let mut want = vec![0u8; 16];
    want[3] = 40;
    assert_eq!(saves(&l.core), [(b"fx/send/em/lo..fi".to_vec(), want)]);
    l.unload(0);
    assert_eq!(l.load(0, &f.a2), dkrt_sdk::OK);
    unsafe { l.core.wr16(send_at(KIT_A, 0, 3), 0) };
    pass(&l);
    assert_eq!(unsafe { l.core.rd16(send_at(KIT_A, 0, 3)) }, 40 << 8);
    l.unload(0);
}

/// A turn of the send knob of a track is an amount for that track: it is kept in the settings, one byte for each track.
#[test]
fn a_send_amount_turned_on_a_track_is_kept_in_the_settings() {
    let _g = locked();
    let _fresh = FreshTables::new();
    let mut f = fixture(DT2.id);
    f.image = image_with_sounds;
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    assert_eq!(l.load(0, &f.a2), dkrt_sdk::OK);
    unsafe { l.core.wr(KIT_CELL, KIT_A) };
    // the first pass sees the kit and writes the stored amounts (none) into it
    pass(&l);
    unsafe { l.core.wr16(send_at(KIT_A, 0, 3), 40 << 8) };
    pass(&l);
    let mut want = vec![0u8; 16];
    want[3] = 40;
    assert_eq!(stored_amounts(&l.core), Some(want));
    l.unload(0);
}

/// After a reload the stored amounts are read back and the first pass writes them into the sound objects, which the firmware zeroed.
#[test]
fn the_send_amounts_of_a_track_come_back_into_the_kit_after_a_reload() {
    let _g = locked();
    let _fresh = FreshTables::new();
    let mut f = fixture(DT2.id);
    f.image = image_with_sounds;
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    assert_eq!(l.load(0, &f.a2), dkrt_sdk::OK);
    unsafe { l.core.wr(KIT_CELL, KIT_A) };
    pass(&l);
    unsafe { l.core.wr16(send_at(KIT_A, 0, 3), 40 << 8) };
    pass(&l);
    l.unload(0);
    assert_eq!(l.load(0, &f.a2), dkrt_sdk::OK);
    unsafe { l.core.wr16(send_at(KIT_A, 0, 3), 0) };
    pass(&l);
    assert_eq!(unsafe { l.core.rd16(send_at(KIT_A, 0, 3)) }, 40 << 8);
    l.unload(0);
}

/// A pattern's kit is another object: the stored amounts are written into it before anything is read from it, so its zeroes are not taken as turns.
#[test]
fn the_send_amounts_are_written_into_a_kit_object_the_firmware_switches_to() {
    let _g = locked();
    let _fresh = FreshTables::new();
    let mut f = fixture(DT2.id);
    f.image = image_with_sounds;
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    assert_eq!(l.load(0, &f.a2), dkrt_sdk::OK);
    unsafe { l.core.wr(KIT_CELL, KIT_A) };
    pass(&l);
    unsafe { l.core.wr16(send_at(KIT_A, 0, 3), 40 << 8) };
    pass(&l);
    unsafe { l.core.wr(KIT_CELL, KIT_B) };
    pass(&l);
    assert_eq!(unsafe { l.core.rd16(send_at(KIT_B, 0, 3)) }, 40 << 8);
    let mut want = vec![0u8; 16];
    want[3] = 40;
    assert_eq!(stored_amounts(&l.core), Some(want), "the switch is no turn");
    l.unload(0);
}
