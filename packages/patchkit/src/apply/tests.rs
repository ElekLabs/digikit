use super::*;

fn write(cpu: &str, what: &str) -> PlanWrite {
    PlanWrite {
        cpu: cpu.into(),
        addr: 0x4000_0000,
        len: 6,
        kind: "patch".into(),
        owner: "core/sample-pool@0.1.0".into(),
        what: what.into(),
        old_sha256: None,
        new_sha256: String::new(),
        new_hex: None,
        code: vec![],
    }
}

fn with_hex(mut w: PlanWrite, hex: &str) -> PlanWrite {
    w.new_hex = Some(hex.into());
    w
}

#[test]
fn a_retargeted_boot_wire_size_widens_the_wire_to_the_dsp_literal() {
    let writes = [
        write(CF, "retarget cf.link.site.reply_copy+0"),
        write(CF, "retarget cf.link.site.boot_wire_size+0"),
        with_hex(
            write(SHARC, "write dsp.link.site.boot_wire_size+0"),
            "840fcc0a",
        ),
    ];
    assert_eq!(
        wire_extensions(&writes),
        [WireExtension {
            site: "cf.link.site.boot_wire_size".into(),
            wire_bytes: Some(0xacc),
        }]
    );
}

#[test]
fn a_widening_without_a_readable_dsp_literal_has_no_size() {
    let writes = [write(CF, "retarget cf.link.site.boot_wire_size+0")];
    assert_eq!(wire_extensions(&writes)[0].wire_bytes, None);
    let short = [
        write(CF, "retarget cf.link.site.boot_wire_size+0"),
        with_hex(write(SHARC, "write dsp.link.site.boot_wire_size+0"), "0fcc"),
    ];
    assert_eq!(wire_extensions(&short)[0].wire_bytes, None);
}

#[test]
fn each_widening_takes_the_size_of_its_own_dsp_site() {
    let writes = [
        write(CF, "retarget cf.link.site.boot_wire_size+0"),
        write(CF, "retarget cf.x.site.boot_wire_size+0"),
        with_hex(
            write(SHARC, "write dsp.x.site.boot_wire_size+0"),
            "840fd00a",
        ),
        with_hex(
            write(SHARC, "write dsp.link.site.boot_wire_size+0"),
            "840fcc0a",
        ),
    ];
    let sizes: Vec<_> = wire_extensions(&writes)
        .into_iter()
        .map(|e| (e.site, e.wire_bytes))
        .collect();
    assert_eq!(
        sizes,
        [
            ("cf.link.site.boot_wire_size".to_string(), Some(0xacc)),
            ("cf.x.site.boot_wire_size".to_string(), Some(0xad0)),
        ]
    );
}

#[test]
fn a_malformed_size_retarget_is_a_widening_of_unknown_size() {
    let writes = [
        write(CF, "retarget cf.link.site.boot_wire_size"),
        with_hex(
            write(SHARC, "write dsp.link.site.boot_wire_size+0"),
            "840fcc0a",
        ),
    ];
    assert_eq!(
        wire_extensions(&writes),
        [WireExtension {
            site: "cf.link.site.boot_wire_size".to_string(),
            wire_bytes: None,
        }]
    );
}

#[test]
fn other_link_writes_and_the_sharc_side_do_not_widen() {
    let writes = [
        write(CF, "retarget cf.link.site.reply_copy+0"),
        write(CF, "hook cf.link.fn.block_isr+0"),
        write(SHARC, "write dsp.link.site.boot_wire_size+0"),
    ];
    assert!(wire_extensions(&writes).is_empty());
}
