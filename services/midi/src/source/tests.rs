use super::*;

fn number(msb: u8, lsb: u8) -> u16 {
    u16::from(msb) << 7 | u16::from(lsb)
}

#[test]
fn a_control_change_and_a_note_are_controls_of_their_own() {
    let sources = Sources::new();
    let read = |message| sources.read(message).map(|c| (c.source, c.number, c.value));
    assert_eq!(
        read([0xb2, 20, 100]),
        Some((CC << 4 | 2, 20, Value::Level(100)))
    );
    assert_eq!(
        read([0x93, 60, 1]),
        Some((NOTE << 4 | 3, 60, Value::Key(true)))
    );
    assert_eq!(
        read([0x93, 60, 0]),
        Some((NOTE << 4 | 3, 60, Value::Key(false)))
    );
    assert_eq!(
        read([0x83, 60, 64]),
        Some((NOTE << 4 | 3, 60, Value::Key(false)))
    );
    assert_eq!(read([0xc0, 1, 2]), None);
}

#[test]
fn an_nrpn_is_data_for_the_number_named_before() {
    let sources = Sources::new();
    let read = |number, value| {
        sources
            .read([0xb0, number, value])
            .map(|c| (c.source, c.number, c.value))
    };
    let fine = |n, v| Some((NRPN << 4, n, Value::Fine(v)));
    // in either order
    assert_eq!((read(98, 20), read(99, 1)), (None, None));
    assert_eq!(read(6, 5), fine(number(1, 20), 5 << 7));
    assert_eq!(read(38, 3), fine(number(1, 20), 5 << 7 | 3));
    assert_eq!(
        read(6, 7),
        fine(number(1, 20), 7 << 7 | 3),
        "the fine part stays"
    );
    assert_eq!(read(96, 1), None);
    // another number clears the data
    assert_eq!(read(98, 21), None);
    assert_eq!(read(38, 2), fine(number(1, 21), 2));
    // the "null" number
    read(99, 127);
    assert_eq!(read(6, 1), Some((CC << 4, 6, Value::Level(1))));
    assert_eq!(
        sources.read([0xb1, 6, 1]).map(|c| c.source),
        Some(CC << 4 | 1),
        "each channel has its own number"
    );
}

#[test]
fn the_data_numbers_are_controls_of_their_own_while_no_number_is_chosen() {
    let sources = Sources::new();
    for number in [6, 38, 96, 97] {
        let read = sources.read([0xb0, number, 9]);
        assert_eq!(
            read.map(|c| (c.source, c.number, c.value)),
            Some((CC << 4, u16::from(number), Value::Level(9))),
            "{number}"
        );
    }
    sources.read([0xb0, 99, 1]);
    sources.read([0xb0, 98, 2]);
    assert_eq!(sources.read([0xb0, 96, 1]), None, "a part of the NRPN");
    assert_eq!(sources.read([0xb0, 97, 1]), None, "a part of the NRPN");
}

#[test]
fn an_rpn_takes_the_data_from_the_nrpn_until_its_null() {
    let sources = Sources::new();
    let send = |number, value| sources.read([0xb0, number, value]);
    for (high, low) in [(101, 100), (100, 101)] {
        send(99, 1);
        send(98, 20);
        assert_eq!((send(high, 0), send(low, 0)), (None, None));
        for data in [6, 38, 96, 97] {
            assert_eq!(send(data, 5), None, "{data}");
        }
        send(101, 127);
        send(100, 127);
        assert_eq!(
            send(6, 5).map(|c| c.source),
            Some(CC << 4),
            "no number is chosen, the NRPN neither"
        );
    }
    // an NRPN that is named after an RPN takes the data back
    send(101, 0);
    send(100, 1);
    send(99, 1);
    send(98, 20);
    assert_eq!(send(6, 5).map(|c| c.source), Some(NRPN << 4));
}

#[test]
fn a_number_fits_its_kind() {
    assert!(number_fits(CC, 74) && !number_fits(CC, 128));
    for data in [6, 38, 96, 97] {
        assert!(number_fits(CC, data), "{data}");
    }
    for selector in [98, 99, 100, 101] {
        assert!(!number_fits(CC, selector), "{selector}");
    }
    assert!(number_fits(NOTE, 6) && !number_fits(NOTE, 128));
    assert!(number_fits(NRPN, number(1, 20)) && number_fits(NRPN, number(126, 126)));
    assert!(!number_fits(NRPN, number(127, 0)) && !number_fits(NRPN, number(0, 127)));
    assert!(!number_fits(0, 1) && !number_fits(4, 1));
}
