extern crate std;
use super::*;
use std::vec;
use std::vec::Vec;

fn native(pcm: &[i16]) -> Vec<u8> {
    let mut bytes = vec![0; HEADER_BYTES];
    bytes[4..8].copy_from_slice(&(pcm.len() as u32 * 2).to_be_bytes());
    bytes[8..12].copy_from_slice(&48_000u32.to_be_bytes());
    bytes[0x14] = 0x7f;
    for value in pcm {
        bytes.extend_from_slice(&value.to_be_bytes());
    }
    bytes.resize(bytes.len() + TRAILER_BYTES, 0);
    bytes
}

#[test]
fn sample_decode_every_pcm16_value_matches_independent_float_reference() {
    for start in (i16::MIN as i32..=i16::MAX as i32).step_by(MAX_FRAMES) {
        let pcm: Vec<i16> = (start..start + MAX_FRAMES as i32)
            .map(|n| n as i16)
            .collect();
        let mut out = vec![0; MAX_FRAMES + 1];
        out[MAX_FRAMES] = 0xdeadbeef;
        assert_eq!(
            decode_native(&native(&pcm), &mut out),
            Ok(MAX_FRAMES as u32)
        );
        for (value, bits) in pcm.iter().zip(&out) {
            assert_eq!(*bits, (*value as f32 / 32768.0).to_bits(), "{value}");
        }
        assert_eq!(out[MAX_FRAMES], 0xdeadbeef);
    }
}

#[test]
fn header_check_reads_only_the_stock_fields() {
    let file = |channels: u8, pcm: u32| {
        let mut bytes = vec![0u8; HEADER_BYTES + pcm as usize + TRAILER_BYTES];
        bytes[1] = channels;
        bytes[4..8].copy_from_slice(&pcm.to_be_bytes());
        bytes[8..12].copy_from_slice(&48_000u32.to_be_bytes());
        bytes[0x14] = 0x7f;
        bytes
    };
    let m = file(0, 20);
    assert_eq!(native_header(&m, m.len() as u32), Ok((10, 1)));
    let s = file(1, 20);
    assert_eq!(native_header(&s, s.len() as u32), Ok((5, 2)));
    assert_eq!(
        native_header(&s[..HEADER_BYTES], s.len() as u32),
        Ok((5, 2))
    );
    // larger than the 8192-frame bank limit is fine here
    let big = file(1, 4 * 100_000);
    assert_eq!(
        native_header(&big[..HEADER_BYTES], big.len() as u32),
        Ok((100_000, 2))
    );
    assert_eq!(
        native_header(&s, s.len() as u32 + 1),
        Ok((5, 2)),
        "extra bytes after the trailer"
    );
    assert_eq!(native_header(&s, 64 + 20), Ok((5, 2)), "no trailer");
    assert!(native_header(&s, 64 + 20 - 1).is_err(), "pcm cut short");
    assert!(
        native_header(&file(1, 18), 64 + 18 + 16).is_err(),
        "a partial stereo frame"
    );
    assert!(native_header(&file(2, 20), 100).is_err(), "channels");
    assert!(native_header(&file(0, 0), 80).is_err(), "empty");
    for at in [0usize, 2, 3, 12, 0x13, 0x14, 63] {
        let mut h = s.clone();
        h[at] ^= 1;
        assert_eq!(native_header(&h, s.len() as u32), Ok((5, 2)), "byte {at}");
    }
    let mut rate = s.clone();
    rate[8..12].copy_from_slice(&44_100u32.to_be_bytes());
    assert!(native_header(&rate, s.len() as u32).is_err());
    assert!(native_header(&s[..40], s.len() as u32).is_err());
}

#[test]
fn sample_rejects_malformed_and_unsupported_files_before_writing() {
    let valid = native(&[-32768, 0, 32767]);
    let mut cases = vec![vec![], native(&[])];
    for at in [0, 1, 2, 3, 7, 8, 11, 12, 20, 63, valid.len() - 1] {
        let mut bytes = valid.clone();
        bytes[at] ^= 1;
        cases.push(bytes);
    }
    cases.push(valid[..valid.len() - 1].to_vec());
    let mut extra = valid.clone();
    extra.push(0);
    cases.push(extra);
    cases.push(native(&vec![1; MAX_FRAMES + 1]));
    for bytes in cases {
        let mut out = [0xdeadbeef; 4];
        assert!(decode_native(&bytes, &mut out).is_err());
        assert_eq!(out, [0xdeadbeef; 4]);
    }
    let mut out = [0xdeadbeef; 2];
    assert_eq!(decode_native(&valid, &mut out), Err(E_TOO_BIG));
    assert_eq!(out, [0xdeadbeef; 2]);
}
