use super::*;
use crate::project_part::fake_part::{Kits, VecWindow, GAIN, WIDE};
use crate::project_part::identity::Identity;
use crate::project_part::kit_words::ALL_KITS;
use crate::project_part::part_entry::fold;
use std::vec::Vec;

/// Two effects folded: GAIN in kits 0 and 127, WIDE in kit 5.
fn two_effects() -> Vec<u8> {
    let mut k = Kits::new();
    for kit in 0..ALL_KITS {
        k.0[kit][0] = GAIN.defaults;
        k.0[kit][1] = WIDE.defaults;
    }
    k.turn(0, 0, 0, 0x6400);
    k.turn(127, 0, 7, 0x1200);
    k.turn(127, 0, 0, 0x0001);
    k.turn(5, 1, 3, 0xabcd);
    let mut w = VecWindow::new(&[], 1 << 14);
    fold(&mut w, &WIDE, 1, &k, true).unwrap();
    fold(&mut w, &GAIN, 0, &k, true).unwrap();
    w.bytes
}

#[test]
fn what_is_written_reads_back_by_key_kit_and_word() {
    let bytes = two_effects();
    let part = PartBytes::parse(&bytes).unwrap();
    let (_, gain) = part.find(GAIN.key);
    let gain = gain.unwrap();
    assert_eq!(gain.defaults(), GAIN.defaults);
    let kits: Vec<_> = gain.kits().collect();
    assert_eq!(kits.iter().map(|k| k.0).collect::<Vec<_>>(), [0, 127]);
    let d = gain.defaults();
    let w0 = Entry::values(kits[0].1, kits[0].2, &d);
    let w1 = Entry::values(kits[1].1, kits[1].2, &d);
    assert_eq!((w0[0], w0[7]), (0x6400, GAIN.defaults[7]));
    assert_eq!((w1[0], w1[7]), (1, 0x1200));
    assert!(part.find(0x3333_3333).1.is_none());
    assert_eq!(bytes[0], VERSION);
    assert!(
        part.find(GAIN.key).0 < part.find(WIDE.key).0,
        "sorted by key"
    );
}

#[test]
fn the_sizes_are_those_of_the_format() {
    let mut w = VecWindow::new(&[], 1 << 14);
    let mut k = Kits::new();
    let id = Identity {
        key: 1,
        nknob: 7,
        defaults: [0; WORDS],
    };
    k.turn(0, 0, 0, 1);
    fold(&mut w, &id, 0, &k, true).unwrap();
    assert_eq!(w.bytes.len(), 27, "one knob in one kit");
    k.turn(0, 0, 7, 1);
    fold(&mut w, &id, 0, &k, true).unwrap();
    assert_eq!(
        w.bytes.len(),
        29,
        "a second value of the same kit is two bytes"
    );
    for kit in 0..PROJECT_KITS {
        for word in 0..WORDS {
            k.turn(kit, 0, word, 1);
        }
    }
    fold(&mut w, &id, 0, &k, true).unwrap();
    assert_eq!(w.bytes.len(), 2327, "one effect, all kits, all words");
}

#[test]
fn bytes_that_are_not_a_part_are_refused_at_every_cut_and_every_flaw() {
    let good = two_effects();
    assert!(PartBytes::parse(&[]).is_ok());
    for cut in 2..good.len() {
        // a cut at an entry border is a shorter part, not a flaw
        let ok = PartBytes::parse(&good[..cut]).is_ok();
        let border = cut == 1 + entry_len(&good, 1);
        assert_eq!(ok, border, "cut at {cut}");
    }
    let mut v = good.clone();
    v[0] = 2;
    assert!(PartBytes::parse(&v).is_err(), "newer version");
    let mut v = good.clone();
    v.push(0);
    assert!(PartBytes::parse(&v).is_err(), "a byte left over");
    let (at, _) = PartBytes::parse(&good).unwrap().find(WIDE.key);
    let mut v = good.clone();
    v[at + HEAD + 1] = 0;
    assert!(PartBytes::parse(&v).is_err(), "an empty mask");
    let mut v = good.clone();
    v[at + HEAD + 1] = 0xff;
    assert!(
        PartBytes::parse(&v).is_err(),
        "a word the entry does not know"
    );
    let mut v = good.clone();
    v[at + HEAD] = 128;
    assert!(PartBytes::parse(&v).is_err(), "a kit past 127");
    let mut v = good.clone();
    v[1..5].copy_from_slice(&[0xff; 4]);
    assert!(PartBytes::parse(&v).is_err(), "keys out of order");
}

fn entry_len(b: &[u8], at: usize) -> usize {
    Entry::parse(b, at).unwrap().len()
}
