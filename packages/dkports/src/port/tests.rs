use crate::port::Port;

fn text(dsp: bool, limits: &str) -> String {
    let h = "a".repeat(64);
    let dsp = if dsp {
        format!("dsp_sha256 = \"{h}\"\n")
    } else {
        String::new()
    };
    format!(
        "[port]\ndevice = \"d\"\nversion = \"1\"\nsyx_sha256 = \"{h}\"\nmain_sha256 = \"{h}\"\n{dsp}resolved_by = \"t\"\n[limits]\ncontainer_max = 1\nmain_staged_max = 1\n{limits}"
    )
}

#[test]
fn a_port_with_a_dsp_must_state_both_dsp_limits() {
    let both = "dsp_stored_max = 5\ndsp_depacked_max = 9\n";
    let p = Port::parse(&text(true, both)).unwrap();
    assert_eq!((p.limits.dsp_stored_max, p.limits.dsp_depacked_max), (5, 9));
    for (what, limits) in [
        ("none", ""),
        ("depacked only", "dsp_depacked_max = 9\n"),
        ("stored only", "dsp_stored_max = 5\n"),
    ] {
        let e = Port::parse(&text(true, limits)).unwrap_err().to_string();
        assert!(e.contains("dsp_") && e.contains("missing"), "{what}: {e}");
    }
    // a port without a DSP has none
    assert_eq!(
        Port::parse(&text(false, "")).unwrap().limits.dsp_stored_max,
        0
    );
}
