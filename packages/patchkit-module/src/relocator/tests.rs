use super::*;
use crate::prim::cf_site;

const BASE: u64 = 0x4000_0000;

fn site(code: &[u8]) -> CfSite {
    cf_site(code, BASE, BASE, BASE).unwrap()
}

fn recipe(code: &[u8], consumes: bool) -> Result<TailRecipe> {
    Relocator::new(&site(code)).recipe(consumes)
}

fn steps(code: &[u8]) -> Vec<TailStep> {
    recipe(code, false).unwrap().steps().to_vec()
}

#[test]
fn a_jsr_pc_displacement_becomes_jsr_abs_and_a_bra_becomes_jmp_abs_with_no_jump_back() {
    // jsr (0x10,pc) ; bra.b +8: the shape of the sequencer's call site
    let r = recipe(&[0x4e, 0xba, 0x00, 0x10, 0x60, 0x08], true).unwrap();
    assert_eq!(
        r.steps(),
        [
            TailStep::JsrAbs((BASE + 2 + 0x10) as u32),
            TailStep::JmpAbs((BASE + 4 + 2 + 8) as u32)
        ]
    );
    assert_eq!(
        (r.resume(), r.built_len(), r.falls_through()),
        (6, 12, false)
    );
}

#[test]
fn a_bsr_of_every_size_becomes_jsr_abs_and_the_tail_falls_through_behind_the_site() {
    // bsr.w, then nop
    let r = recipe(&[0x61, 0x00, 0x00, 0x10, 0x4e, 0x71], true).unwrap();
    assert_eq!(
        r.steps(),
        [
            TailStep::JsrAbs((BASE + 2 + 0x10) as u32),
            TailStep::Copy { offset: 4, len: 2 }
        ]
    );
    assert_eq!(
        (r.resume(), r.built_len(), r.falls_through()),
        (6, 14, true)
    );
    // bsr.b (the displacement is from the word behind the opcode), the two nops the site covers merged into one copy
    assert_eq!(
        steps(&[0x61, 0x08, 0x4e, 0x71, 0x4e, 0x71, 0x4e, 0x71]),
        [
            TailStep::JsrAbs((BASE + 2 + 8) as u32),
            TailStep::Copy { offset: 2, len: 4 }
        ]
    );
    // bsr.l
    assert_eq!(
        steps(&[0x61, 0xff, 0x00, 0x00, 0x00, 0x10])[0],
        TailStep::JsrAbs((BASE + 2 + 0x10) as u32)
    );
}

#[test]
fn a_bra_of_every_size_becomes_jmp_abs() {
    for (code, target) in [
        (
            &[0x60u8, 0x08, 0x4e, 0x71, 0x4e, 0x71, 0x4e, 0x71][..],
            BASE + 2 + 8,
        ),
        (&[0x60, 0x00, 0x00, 0x10, 0x4e, 0x71][..], BASE + 2 + 0x10),
        (&[0x60, 0xff, 0x00, 0x00, 0x00, 0x10][..], BASE + 2 + 0x10),
    ] {
        assert_eq!(
            steps(code)[0],
            TailStep::JmpAbs(target as u32),
            "{code:02x?}"
        );
        assert_eq!(recipe(code, false).unwrap().resume(), 0);
    }
}

#[test]
fn an_instruction_with_no_pc_dependence_is_one_copy_and_only_a_first_call_sets_the_resume_offset() {
    // lea -0x34,sp ; movem.l: the entry of the old builder site, a plain copy of both instructions
    let r = recipe(&[0x4f, 0xef, 0xff, 0xcc, 0x48, 0xd7, 0x3c, 0x0c], false).unwrap();
    assert_eq!(r.steps(), [TailStep::Copy { offset: 0, len: 8 }]);
    assert_eq!(r.built_len(), 14);
    // `consumes` needs a first call: nop ; jsr (0x10,pc)
    let code = [0x4e, 0x71, 0x4e, 0xba, 0x00, 0x10];
    let e = recipe(&code, true).unwrap_err().0;
    assert!(
        e.contains("first displaced instruction to be a call"),
        "{e}"
    );
    assert_eq!(
        steps(&code),
        [
            TailStep::Copy { offset: 0, len: 2 },
            TailStep::JsrAbs((BASE + 4 + 0x10) as u32)
        ]
    );
    // jsr abs.l is already position independent: a copy that still counts as the call
    let r = recipe(&[0x4e, 0xb9, 0x40, 0x13, 0xa9, 0x2c], true).unwrap();
    assert_eq!(
        (r.steps(), r.resume()),
        (&[TailStep::Copy { offset: 0, len: 6 }][..], 6)
    );
}

#[test]
fn every_other_pc_dependent_instruction_is_refused_with_its_address() {
    let cases: [(&[u8], &str); 4] = [
        // bne.b: no absolute form
        (&[0x66, 0x08, 0x4e, 0x71, 0x4e, 0x71, 0x4e, 0x71], "branch"),
        // lea (0x10,pc),a0
        (
            &[0x41, 0xfa, 0x00, 0x10, 0x4e, 0x71, 0x4e, 0x71],
            "PC-relative operand",
        ),
        // jmp (0x10,pc): not in the closed set
        (
            &[0x4e, 0xfa, 0x00, 0x10, 0x4e, 0x71, 0x4e, 0x71],
            "PC-relative operand",
        ),
        // move.l (2,pc,d1.l),d0
        (
            &[0x20, 0x3b, 0x18, 0x02, 0x4e, 0x71, 0x4e, 0x71],
            "(d8,PC,Xn)",
        ),
    ];
    for (code, what) in cases {
        let e = recipe(code, false).unwrap_err().0;
        assert!(e.contains(what), "{code:02x?}: {e}");
        assert!(e.contains("0x40000000"), "{e}");
    }
}

#[test]
fn pc_relative_operands_are_re_encoded_or_refused() {
    // lea (0x10,pc),a0 at 0x40000000: target = 0x40000002 + 0x10; then nop nop
    let code = [0x41, 0xfa, 0x00, 0x10, 0x4e, 0x71, 0x4e, 0x71];
    let s = site(&code);
    assert_eq!(s.insns.len(), 2);
    let t = Relocator::new(&s)
        .bytes_at(0x47e8_c000, 0x4000_0006)
        .unwrap();
    // lea abs.l,a0 (41f9 + target), nop, jmp.l
    assert_eq!(&t[..6], [0x41, 0xf9, 0x40, 0x00, 0x00, 0x12]);
    assert_eq!(&t[6..8], [0x4e, 0x71]);
    assert_eq!(&t[8..], [0x4e, 0xf9, 0x40, 0x00, 0x00, 0x06]);
    // a conditional branch (bne.w, 0x20 forward) becomes bne.l
    let code = [0x66, 0x00, 0x00, 0x20, 0x4e, 0x71, 0x4e, 0x71, 0x4e, 0x71];
    let s = site(&code);
    assert_eq!(s.insns.len(), 2);
    let t = Relocator::new(&s)
        .bytes_at(0x4000_1000, 0x4000_0006)
        .unwrap();
    // target = 0x40000002 + 0x20 = 0x40000022; new pc 0x40001000: disp = 0x40000022 - 0x40001002
    let disp = (0x4000_0022i64 - 0x4000_1002) as i32;
    assert_eq!(&t[..2], [0x66, 0xff]);
    assert_eq!(&t[2..6], disp.to_be_bytes());
    // (d8,PC,Xn) is refused: move.l (2,pc,d1.l*1),d0 = 203b 1802 ; nop nop
    let code = [0x20, 0x3b, 0x18, 0x02, 0x4e, 0x71, 0x4e, 0x71];
    let s = site(&code);
    let e = Relocator::new(&s)
        .bytes_at(0x47e8_c000, 0x4000_0008)
        .unwrap_err();
    assert!(e.0.contains("refused"), "{e}");
}
