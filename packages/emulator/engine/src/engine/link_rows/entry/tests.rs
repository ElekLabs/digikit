use super::*;

fn image() -> DspLinkImage {
    DspLinkImage {
        window_rows: [3, 4],
        wire_extensions: vec![
            WireExtension {
                site: "cf.link.site.boot_wire_size".into(),
                wire_bytes: Some(0xacc),
            },
            WireExtension {
                site: "other".into(),
                wire_bytes: None,
            },
        ],
        bases: WindowBases {
            slots: 0x100,
            area: 0x200,
            rows: [0x300, u32::MAX],
        },
    }
}

#[test]
fn an_entry_survives_a_write_and_read() {
    let written = image();
    let read = decode(&encode(&written)).unwrap();
    assert_eq!(read.window_rows, written.window_rows);
    assert_eq!(read.wire_extensions, written.wire_extensions);
    assert_eq!(read.bases, written.bases);
}

#[test]
fn another_format_and_a_cut_off_file_are_misses() {
    let data = encode(&image());
    let mut other: Value = serde_json::from_slice(&data).unwrap();
    other["format"] = (FORMAT + 1).into();
    assert!(decode(other.to_string().as_bytes()).is_none());
    assert!(decode(&data[..data.len() - 1]).is_none());
}
