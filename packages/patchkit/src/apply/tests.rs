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

#[test]
fn a_retargeted_boot_wire_size_widens_the_wire() {
    let writes = [
        write(CF, "retarget cf.link.site.reply_copy+0"),
        write(CF, "retarget cf.link.site.boot_wire_size+0"),
    ];
    assert!(writes_widen_dsp_wire(&writes));
}

#[test]
fn other_link_writes_and_the_sharc_side_do_not() {
    let writes = [
        write(CF, "retarget cf.link.site.reply_copy+0"),
        write(CF, "hook cf.link.fn.block_isr+0"),
        write(SHARC, "write dsp.link.site.boot_wire_size+0"),
    ];
    assert!(!writes_widen_dsp_wire(&writes));
}
