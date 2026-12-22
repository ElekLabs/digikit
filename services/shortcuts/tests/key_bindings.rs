//! `KeyBindings`: the keys a default key binding names on a device, the layers that resolve an action's keys, and the clash rule (the first owner of clashing keys wins).
use dkrt_abi::platform::{DeviceProfile, KeyGroup, KEY_SLOTS};
use dkrt_abi::profiles::{ALL, KEY_GROUP_BASE};
use dkrt_svc_shortcuts::bindings::{lacks_key, Added, Binding, KeyBindings};
use dkrt_svc_shortcuts::chords::Precedence;
use dkrt_svc_shortcuts::key_pair::KeyPair;
use dkrt_svc_shortcuts::key_range::KeyRange;

const TRK: u16 = 1;
const PAGE: u16 = 5;
const TRIG1: u8 = 20;

static GROUPS: [KeyGroup; 2] = [KeyGroup::new(TRIG1, 4), KeyGroup::new(0, 0)];

/// A device with panel codes for TRK, PAGE and four trig keys, the `track` group (the first group) and no second group.
fn device() -> DeviceProfile {
    let mut p = ALL[0];
    p.key_codes = [0; KEY_SLOTS];
    for k in [TRK as usize, PAGE as usize, 20, 21, 22, 23] {
        p.key_codes[k] = 40 + k as u8;
    }
    p.key_groups = &GROUPS;
    p
}

fn binding(owner: u8, keys: KeyPair) -> Binding {
    let mut b = Binding::free();
    b.owner = owner;
    b.keys = keys;
    b
}

#[test]
fn a_press_of_one_key_is_a_range_of_one_and_a_group_is_the_range_the_device_gives() {
    let t = KeyBindings::new();
    let p = device();
    assert_eq!(
        t.declared(Some(&p), TRK, PAGE),
        KeyPair::new(TRK as u8, KeyRange::single(PAGE as u8))
    );
    let group = t.declared(Some(&p), TRK, KEY_GROUP_BASE as u16 + 1);
    assert_eq!(group, KeyPair::new(TRK as u8, KeyRange::new(TRIG1, 4)));
    assert_eq!(group.press().key(3), Some(TRIG1 + 3));
}

#[test]
fn a_group_the_device_lacks_or_a_missing_device_makes_a_binding_that_can_never_complete() {
    let t = KeyBindings::new();
    let p = device();
    let lacking = t.declared(Some(&p), TRK, KEY_GROUP_BASE as u16 + 2);
    assert!(lacks_key(Some(&p), lacking));
    let unknown = t.declared(Some(&p), TRK, KEY_GROUP_BASE as u16 + 9);
    assert!(lacks_key(Some(&p), unknown), "no such group");
    let ok = t.declared(Some(&p), TRK, KEY_GROUP_BASE as u16 + 1);
    assert!(!lacks_key(Some(&p), ok));
    assert!(lacks_key(None, ok), "a device with no profile has no keys");
    // a key the device has no code for
    assert!(lacks_key(
        Some(&p),
        KeyPair::new(TRK as u8, KeyRange::single(9))
    ));
}

#[test]
fn the_module_default_is_the_keys_of_an_action_while_it_is_the_only_layer() {
    let t = KeyBindings::new();
    let declared = KeyPair::new(TRK as u8, KeyRange::single(PAGE as u8));
    assert_eq!(t.resolve(0x1234, declared), declared);
}

#[test]
fn a_group_clashes_with_a_key_inside_it_and_the_first_owner_keeps_the_keys() {
    let mut t = KeyBindings::new();
    let group = KeyPair::new(TRK as u8, KeyRange::new(TRIG1, 4));
    let inside = KeyPair::new(TRK as u8, KeyRange::single(TRIG1 + 2));
    let outside = KeyPair::new(TRK as u8, KeyRange::single(PAGE as u8));
    assert_eq!(t.bind(binding(1, group)), Added::Enabled);
    assert_eq!(t.bind(binding(2, inside)), Added::Disabled { owner: 1 });
    assert_eq!(t.bind(binding(2, outside)), Added::Enabled);
    t.unbind(1);
    // the disabled binding works once its keeper is gone
    assert!(t
        .completed(
            u32::from(TRIG1 + 2),
            |k| k == u32::from(TRK),
            &Precedence::global_only(),
        )
        .is_some());
}
