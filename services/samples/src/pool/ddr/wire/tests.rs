use super::*;

/// Eight halves as the DSP writes them, with their checksum.
fn words(halves: [u16; 7]) -> [u32; 4] {
    let mut h = [0u16; 8];
    h[..7].copy_from_slice(&halves);
    h[7] = halves.iter().fold(0u16, |s, &x| s.wrapping_add(x)) ^ ACK_XOR;
    core::array::from_fn(|i| u32::from(h[2 * i]) | u32::from(h[2 * i + 1]) << 16)
}

const GOOD: [u16; 7] = [ACK_MAGIC, ACK_VERSION, 1, 0x0305, 2, 1, 0x0402];

#[test]
fn a_tag_holds_the_sequence_number_and_the_page() {
    assert_eq!(page_tag(1, 5), 0xd010_0005);
    assert_eq!(page_tag(0x1ff, 0x123_4567), 0xdff3_4567);
    assert_eq!(tag_last(page_tag(7, 0x1234)), 0x0734);
}

#[test]
fn an_acknowledgement_is_decoded_from_its_four_words() {
    let a = Ack::decode(words(GOOD)).unwrap();
    assert_eq!(
        (a.status, a.error, a.errcount, a.count, a.last),
        (1, 5, 3, 0x1_0002, 0x0402)
    );
}

#[test]
fn stock_audio_a_wrong_field_and_a_torn_record_are_no_acknowledgement() {
    assert_eq!(Ack::decode([0x5a5a_5a5a; 4]), None);
    for (at, value) in [(0, 0x5351), (1, 2), (2, 4)] {
        let mut h = GOOD;
        h[at] = value;
        assert_eq!(Ack::decode(words(h)), None, "half {at}");
    }
    let good = words(GOOD);
    for bit in [8, 24] {
        for w in 0..4 {
            let mut torn = good;
            torn[w] ^= 1 << bit;
            assert_eq!(Ack::decode(torn), None, "word {w} bit {bit}");
        }
    }
}
