use super::*;

const RTE: [u8; 2] = [0x4e, 0x73];
const RTS: [u8; 2] = [0x4e, 0x75];
const NOP: [u8; 2] = [0x4e, 0x71];
/// `bra.s .+4`: over the next instruction.
const BRA_NEXT: [u8; 2] = [0x60, 0x02];
/// `bra.s .+0x22`: out of a short handler.
const BRA_OUT: [u8; 2] = [0x60, 0x20];

fn handler(size: u32) -> Handler<'static> {
    Handler {
        name: "isr",
        start: 0,
        size,
    }
}

fn refused(words: &[[u8; 2]], size: u32) -> String {
    handler_return(&words.concat(), 0, &handler(size))
        .unwrap_err()
        .to_string()
}

#[test]
fn a_handler_has_one_rte_and_it_is_the_end() {
    let image = [BRA_NEXT, NOP, RTE].concat();
    assert_eq!(handler_return(&image, 0, &handler(6)).unwrap(), 4);
    assert!(refused(&[RTE, RTE], 4).contains("has 2"));
    assert!(refused(&[RTE, NOP], 4).contains("last instruction"));
    assert!(refused(&[NOP, NOP], 4).contains("has 0"));
    assert!(refused(&[NOP, RTE], 0).contains("no .size"));
    assert!(refused(&[RTS, RTE], 4).contains("leaves by `rts`"));
    assert!(refused(&[BRA_OUT, RTE], 4).contains("leaves by `bra`"));
}

#[test]
fn an_rte_outside_the_declared_handler_is_refused() {
    let image = [NOP, RTE, RTE].concat();
    refuse_stray_rte(&image[..4], 0, &[(0, 4)], Some(&handler(4))).unwrap();
    for declared in [Some(handler(4)), None] {
        let e = refuse_stray_rte(&image, 0, &[(0, 6)], declared.as_ref()).unwrap_err();
        assert!(e.to_string().contains(STRAY_RTE), "{e}");
    }
}

fn pit(n: usize) -> Vec<InterruptDef> {
    let def = InterruptDef {
        source: "cf.rtos.interrupt.pit1".into(),
        handler: "isr".into(),
    };
    vec![def; n]
}

#[test]
fn only_a_listed_user_takes_a_source_and_only_one() {
    assert!(Interrupt::of("digikit/debug", &[]).unwrap().is_none());
    assert!(Interrupt::of("digikit/debug", &pit(1)).unwrap().is_some());
    let text = |module, defs: &[InterruptDef]| Interrupt::of(module, defs).unwrap_err().to_string();
    assert!(text("digikit/remote", &pit(1)).contains("may not take"));
    assert!(text("core/services/machines", &pit(1)).contains("may not take"));
    assert!(text("digikit/debug", &pit(2)).contains("one [[interrupt]]"));
    let mut other = pit(1);
    other[0].source = "cf.rtos.interrupt.pit2".into();
    assert!(text("digikit/debug", &other).contains("no interrupt source"));
}

#[test]
fn a_handler_is_not_built_for_the_syntakt() {
    let defs = pit(1);
    let taken = Interrupt::of("digikit/debug", &defs).unwrap().unwrap();
    let on = |devices: &[&str]| {
        taken.require_devices(&devices.iter().map(|d| d.to_string()).collect::<Vec<_>>())
    };
    on(&["dt2", "dn2"]).unwrap();
    on(&["dn2"]).unwrap();
    for devices in [&["st"][..], &["dt2", "st"], &[]] {
        assert!(
            on(devices).unwrap_err().to_string().contains("only"),
            "{devices:?}"
        );
    }
}
