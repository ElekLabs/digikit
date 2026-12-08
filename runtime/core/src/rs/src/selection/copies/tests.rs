use super::*;

#[derive(Clone, Copy)]
enum In {
    Valid(u32),
    Invalid,
    ReadError,
}

fn read(i: In) -> CopyRead {
    match i {
        In::Valid(seq) => {
            let mut r = Record::empty();
            r.seq = seq;
            CopyRead::Valid(r)
        }
        In::Invalid => CopyRead::Invalid,
        In::ReadError => CopyRead::ReadError,
    }
}

/// (kind, seq, copy, other_valid)
fn summary(c: &Choice) -> (&'static str, u32, u32, bool) {
    match c {
        Choice::Use { record, copy, other_valid } => ("use", record.seq, *copy, *other_valid),
        Choice::Empty => ("empty", 0, 0, false),
        Choice::Unreadable => ("unreadable", 0, 0, false),
    }
}

#[test]
fn the_choice_over_every_pair_of_copy_states() {
    use In::*;
    let table = [
        (Valid(5), Valid(9), ("use", 9, 1, true)),
        (Valid(9), Valid(5), ("use", 9, 0, true)),
        (Valid(7), Valid(7), ("use", 7, 0, true)),
        (Valid(5), Invalid, ("use", 5, 0, false)),
        (Valid(5), ReadError, ("use", 5, 0, false)),
        (Invalid, Valid(5), ("use", 5, 1, false)),
        (Invalid, Invalid, ("empty", 0, 0, false)),
        (Invalid, ReadError, ("unreadable", 0, 0, false)),
        (ReadError, Valid(5), ("use", 5, 1, false)),
        (ReadError, Invalid, ("unreadable", 0, 0, false)),
        (ReadError, ReadError, ("unreadable", 0, 0, false)),
    ];
    for (a, b, want) in table {
        assert_eq!(summary(&choose(read(a), read(b))), want);
    }
}

/// The boot's choice over two copy sectors as a power cut leaves them.
#[test]
fn a_torn_copy_is_bad_and_the_boot_takes_the_valid_one_with_the_higher_seq() {
    let sector = |seq: u32, count: u32| {
        let mut r = Record::empty();
        r.seq = seq;
        r.count = count;
        let mut b = [0u8; 512];
        sel::encode(&r, &mut b);
        b
    };
    let new = sector(2, 0);
    let old = sector(1, 0);
    let mut torn = new;
    torn[100] ^= 0xff;
    let mut cut = new; // a cut inside the sector write: the second half still zero
    cut[256..].fill(0);
    // (copy A, copy B, what the boot uses: kind, seq, copy), the four cases of the device test
    let cases = [
        (new, old, ("use", 2, 0, true)),
        (torn, old, ("use", 1, 1, false)),
        (old, new, ("use", 2, 1, true)),
        (torn, torn, ("empty", 0, 0, false)),
        (cut, old, ("use", 1, 1, false)),
    ];
    for (a, b, want) in cases {
        assert_eq!(summary(&choose(parse_copy(&a), parse_copy(&b))), want);
    }
}

#[test]
fn a_card_without_a_store_is_empty_and_is_not_read() {
    let c = current_on(true, |_| panic!("no read on a card without a store"));
    assert_eq!(summary(&c), ("empty", 0, 0, false));
    assert_eq!(first_write(&c), 0);
    // with a store, read errors with no valid copy are still unreadable
    let c = current_on(false, |_| CopyRead::ReadError);
    assert_eq!(summary(&c), ("unreadable", 0, 0, false));
}

#[test]
fn selection_set_never_writes_first_to_the_only_valid_copy() {
    use In::*;
    let first = |a, b| first_write(&choose(read(a), read(b)));
    assert_eq!(first(Valid(5), ReadError), 1);
    assert_eq!(first(Valid(5), Invalid), 1);
    assert_eq!(first(Invalid, Valid(5)), 0);
    assert_eq!(first(ReadError, Valid(5)), 0);
    assert_eq!(first(Valid(5), Valid(9)), 0);
    assert_eq!(first(Invalid, Invalid), 0);
}
