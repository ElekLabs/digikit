use super::*;
use crate::fake_platform::{FakePlatform, PlatformCall};
use dkrt_abi::profiles;
use std::boxed::Box;
use std::vec;
use std::vec::Vec;

const BASE: u32 = 0x4100_0000;
const SIZE: u32 = 0x1000;

/// A hook site of `len` stock bytes (the first `len` of `stock`) at `addr`, with the entry 0x40 in the image.
#[derive(Clone, Copy)]
struct Bd<'a> {
    addr: u32,
    len: u32,
    stock: &'a [u8],
}
fn bind(addr: u32, len: u32, stock: &[u8]) -> Bd<'_> {
    Bd { addr, len, stock }
}
/// The installer's items of `bs`: the check value is the one of the stock bytes.
fn items(bs: &[Bd]) -> Vec<HookItem> {
    bs.iter()
        .map(|b| {
            let n = (b.len as usize).min(b.stock.len());
            let mut check = [0u8; 8];
            if n != 0 {
                let mut sha = dkrt_abi::sha256::Sha::new();
                let mut out = [0u8; 32];
                unsafe {
                    sha.update(b.stock.as_ptr(), n as u32);
                    sha.finish(out.as_mut_ptr());
                }
                check.copy_from_slice(&out[..8]);
            }
            HookItem {
                addr: b.addr,
                len: b.len,
                check,
                entry: 0x40,
                ctx: CTX_TASK,
                mode: HookMode::Plain,
            }
        })
        .collect()
}
fn fake(binds: &[Bd]) -> FakePlatform {
    let f = FakePlatform::new(profiles::DN2);
    for b in binds {
        f.put_code(b.addr, &b.stock[..b.len as usize]);
    }
    f
}
fn code(f: &FakePlatform, addr: u32, n: usize) -> Vec<u8> {
    let mut out = std::vec![0u8; n];
    unsafe { f.read_code(addr, &mut out) };
    out
}

#[test]
fn one_provider_is_mask_writes_flush_slots_restore() {
    let (sa, sb) = ([0xaa; 6], [0xbb; 8]);
    let bs = [bind(0x1000_0000, 6, &sa), bind(0x1000_0100, 8, &sb)];
    let f = fake(&bs);
    let mut ins = Installer::new();
    unsafe {
        ins.install(
            &f,
            3,
            &items(&bs),
            &[],
            BASE,
            SIZE,
            &[(0x2000_0000, 0x4100_0080), (0x2000_0004, 0x4100_0090)],
        )
        .unwrap()
    };
    assert_eq!(
        *f.calls.borrow(),
        [
            PlatformCall::Mask,
            PlatformCall::Write {
                addr: 0x1000_0000,
                len: 6
            },
            PlatformCall::Write {
                addr: 0x1000_0100,
                len: 8
            },
            PlatformCall::Flush {
                addr: 0x1000_0000,
                len: 16
            },
            PlatformCall::Flush {
                addr: 0x1000_0100,
                len: 16
            },
            PlatformCall::Word {
                addr: 0x2000_0000,
                value: 0x4100_0080
            },
            PlatformCall::Flush {
                addr: 0x2000_0000,
                len: 16
            },
            PlatformCall::Word {
                addr: 0x2000_0004,
                value: 0x4100_0090
            },
            PlatformCall::Flush {
                addr: 0x2000_0000,
                len: 16
            },
            PlatformCall::Restore,
        ]
    );
    assert_eq!(
        code(&f, 0x1000_0000, 6),
        [0x4e, 0xf9, 0x41, 0x00, 0x00, 0x40]
    );
    assert_eq!(
        code(&f, 0x1000_0100, 8),
        [0x4e, 0xf9, 0x41, 0x00, 0x00, 0x40, 0x4e, 0x71]
    );
    assert_eq!((ins.count(), f.depth.get()), (2, 0));
}

/// A hook whose site carries the port file's check value of the stock bytes: a firmware that differs from those bytes is refused before any write, and the stock
/// one installs `jmp entry`.
#[test]
fn a_hook_is_refused_on_other_stock_and_installed_on_its_own() {
    let stock = [0x70, 0x06, 0xb2, 0x80, 0x67, 0x00, 0x00, 0x20];
    let bs = [Bd {
        addr: 0x1000_0000,
        len: 8,
        stock: &stock,
    }];
    let f = fake(&bs);
    let mut other = stock;
    other[1] = 0x07;
    f.put_code(0x1000_0000, &other);
    let mut ins = Installer::new();
    assert_eq!(
        unsafe { ins.install(&f, 0, &items(&bs), &[], BASE, SIZE, &[]) },
        Err(E_HOOK_STOCK)
    );
    assert!(
        f.calls.borrow().is_empty(),
        "the check value is compared outside the mask"
    );
    assert_eq!(code(&f, 0x1000_0000, 8), other, "nothing was written");
    f.put_code(0x1000_0000, &stock);
    unsafe {
        ins.install(&f, 0, &items(&bs), &[], BASE, SIZE, &[])
            .unwrap()
    };
    assert_eq!(
        code(&f, 0x1000_0000, 6),
        [0x4e, 0xf9, 0x41, 0x00, 0x00, 0x40]
    );
}

#[test]
fn a_stock_mismatch_writes_nothing() {
    let (sa, sb) = ([0xaa; 6], [0xbb; 6]);
    let bs = [bind(0x1000_0000, 6, &sa), bind(0x1000_0100, 6, &sb)];
    let f = fake(&bs);
    f.put_code(0x1000_0100, &[0; 6]);
    let mut ins = Installer::new();
    assert_eq!(
        unsafe { ins.install(&f, 0, &items(&bs), &[], BASE, SIZE, &[(0x2000_0000, 1)]) },
        Err(E_HOOK_STOCK)
    );
    assert!(
        f.calls.borrow().is_empty(),
        "refused outside the mask, nothing written"
    );
    assert_eq!(ins.count(), 0);
    assert_eq!(
        code(&f, 0x1000_0000, 6),
        sa,
        "the first site is still stock"
    );
}

#[test]
fn check_makes_no_call() {
    let sa = [0xaa; 6];
    let bs = [bind(0x1000_0000, 6, &sa)];
    let f = fake(&bs);
    let ins = Installer::new();
    assert_eq!(unsafe { ins.check(&f, &items(&bs), &[], SIZE) }, Ok(()));
    assert!(f.calls.borrow().is_empty());
}

#[test]
fn a_second_claimant_of_an_installed_site_is_refused() {
    let (sa, sc) = ([0xaa; 6], [0xcc; 6]);
    let bs = [bind(0x1000_0000, 6, &sa)];
    let f = fake(&bs);
    let mut ins = Installer::new();
    unsafe {
        ins.install(&f, 0, &items(&bs), &[], BASE, SIZE, &[])
            .unwrap()
    };
    f.calls.borrow_mut().clear();
    // overlapping range, stock that matches nothing is irrelevant: the owner check comes first
    let again = [bind(0x1000_0004, 6, &sc)];
    f.put_code(0x1000_0004, &sc);
    assert_eq!(
        unsafe { ins.install(&f, 1, &items(&again), &[], BASE, SIZE, &[]) },
        Err(E_PLAN_OWNER)
    );
    assert!(f.calls.borrow().is_empty());
    assert_eq!(ins.count(), 1);
}

#[test]
fn overlap_inside_one_batch_is_refused() {
    let s = [0xaa; 8];
    let bs = [bind(0x1000_0000, 8, &s), bind(0x1000_0006, 6, &s)];
    let f = fake(&bs);
    let mut ins = Installer::new();
    assert_eq!(
        unsafe { ins.install(&f, 0, &items(&bs), &[], BASE, SIZE, &[]) },
        Err(E_PLAN_OWNER)
    );
    assert!(!f
        .calls
        .borrow()
        .iter()
        .any(|c| matches!(c, PlatformCall::Write { .. })));
    assert_eq!(ins.count(), 0);
}

#[test]
fn bad_length_or_entry_is_refused() {
    let s = [0xaa; 66];
    let f = FakePlatform::new(profiles::DN2);
    let ins = Installer::new();
    for len in [4u32, 7, 66] {
        assert_eq!(
            unsafe { ins.check(&f, &items(&[bind(0x1000_0000, len, &s)]), &[], SIZE) },
            Err(E_RANGE),
            "len {len}"
        );
    }
    let mut it = items(&[bind(0x1000_0000, 6, &s)]);
    it[0].entry = SIZE;
    assert_eq!(unsafe { ins.check(&f, &it, &[], SIZE) }, Err(E_RANGE));
}

#[test]
fn safe_mode_makes_no_call() {
    let sa = [0xaa; 6];
    let bs = [bind(0x1000_0000, 6, &sa)];
    let f = fake(&bs);
    let mut ins = Installer::new();
    ins.set_armed(false);
    assert_eq!(
        unsafe { ins.install(&f, 0, &items(&bs), &[], BASE, SIZE, &[(0x2000_0000, 1)]) },
        Ok(())
    );
    assert!(f.calls.borrow().is_empty());
    assert_eq!(ins.count(), 0);
    assert_eq!(code(&f, 0x1000_0000, 6), sa);
}

#[test]
fn restore_writes_the_stock_back_and_clears_the_slot() {
    let (sa, sb) = ([0xaa; 6], [0xbb; 6]);
    let bs = [bind(0x1000_0000, 6, &sa), bind(0x1000_0100, 6, &sb)];
    let f = fake(&bs);
    let mut ins = Installer::new();
    unsafe {
        ins.install(
            &f,
            4,
            &items(&bs),
            &[],
            BASE,
            SIZE,
            &[(0x2000_0000, 0x4100_0080)],
        )
        .unwrap()
    };
    f.calls.borrow_mut().clear();
    unsafe { ins.restore(&f, 4) };
    assert_eq!(code(&f, 0x1000_0000, 6), sa);
    assert_eq!(code(&f, 0x1000_0100, 6), sb);
    assert_eq!(code(&f, 0x2000_0000, 4), [0, 0, 0, 0]);
    let c = f.calls.borrow();
    assert_eq!(
        (c[0], *c.last().unwrap()),
        (PlatformCall::Mask, PlatformCall::Restore)
    );
    let w = c
        .iter()
        .position(|x| {
            *x == PlatformCall::Word {
                addr: 0x2000_0000,
                value: 0,
            }
        })
        .unwrap();
    assert_eq!(
        c[w + 1],
        PlatformCall::Flush {
            addr: 0x2000_0000,
            len: 16
        }
    );
    assert_eq!((ins.count(), f.depth.get()), (0, 0));
}

#[test]
fn restore_keeps_the_sites_of_other_records() {
    let (sa, sb) = ([0xaa; 6], [0xbb; 6]);
    let a = [bind(0x1000_0000, 6, &sa)];
    let b = [bind(0x1000_0100, 6, &sb)];
    let f = fake(&a);
    f.put_code(0x1000_0100, &sb);
    let mut ins = Installer::new();
    unsafe {
        ins.install(&f, 1, &items(&a), &[], BASE, SIZE, &[])
            .unwrap();
        ins.install(&f, 2, &items(&b), &[], BASE, SIZE, &[])
            .unwrap();
        ins.restore(&f, 1);
    }
    assert_eq!(ins.count(), 1);
    assert_eq!(code(&f, 0x1000_0000, 6), sa);
    assert_eq!(code(&f, 0x1000_0100, 2), [0x4e, 0xf9]);
}

#[test]
fn the_flush_covers_a_site_that_straddles_a_line() {
    let (sa, sb) = ([0xaa; 6], [0xbb; 6]);
    let bs = [bind(0x1000_000c, 6, &sa), bind(0x1000_0100, 6, &sb)];
    let f = fake(&bs);
    let mut ins = Installer::new();
    unsafe {
        ins.install(&f, 0, &items(&bs), &[], BASE, SIZE, &[])
            .unwrap()
    };
    let c = f.calls.borrow();
    assert!(c.contains(&PlatformCall::Flush {
        addr: 0x1000_0000,
        len: 32
    }));
    assert!(c.contains(&PlatformCall::Flush {
        addr: 0x1000_0100,
        len: 16
    }));
}

#[test]
fn more_sites_than_the_table_holds_are_refused() {
    let s = [0xaa; 6];
    let bs: Vec<Bd> = (0..SITES_MAX as u32 + 1)
        .map(|i| bind(0x1000_0000 + i * 16, 6, &s))
        .collect();
    let f = fake(&bs);
    let mut ins = Installer::new();
    assert_eq!(
        unsafe { ins.install(&f, 0, &items(&bs), &[], BASE, SIZE, &[]) },
        Err(E_PLAN_FIT)
    );
    assert_eq!(ins.count(), 0);
    // exactly the capacity fits, and the next provider then finds no room
    unsafe {
        ins.install(&f, 0, &items(&bs[..SITES_MAX]), &[], BASE, SIZE, &[])
            .unwrap()
    };
    assert_eq!(
        unsafe { ins.check(&f, &items(&bs[SITES_MAX..]), &[], SIZE) },
        Err(E_PLAN_FIT)
    );
}

// ---- patches

/// A patch of `len` bytes at `addr` whose stock bytes are the first `len` of `stock`; the check value is theirs.
fn patch(addr: u32, len: u32, stock: &[u8], value: u32) -> PatchItem {
    PatchItem {
        addr,
        len,
        check: crate::package::loader::port::bytes_check(&stock[..len as usize]),
        value,
        ctx: CTX_TASK,
    }
}

fn fake_with(patches: &[(u32, &[u8])]) -> FakePlatform {
    let f = fake(&[]);
    for (a, b) in patches {
        f.put_code(*a, b);
    }
    f
}

#[test]
fn a_patch_writes_its_bytes_under_one_mask_and_restore_writes_the_stock_back() {
    let f = fake_with(&[
        (0x2000_0100, &[1, 2, 3, 4]),
        (0x2000_0200, &[9, 9]),
        (0x2000_0300, &[7]),
    ]);
    let ps = [
        patch(0x2000_0100, 4, &[1, 2, 3, 4], 0xdead_beef),
        patch(0x2000_0200, 2, &[9, 9], 0x5678),
        patch(0x2000_0300, 1, &[7], 0xdd),
    ];
    let mut ins = Installer::new();
    unsafe { ins.install(&f, 5, &[], &ps, BASE, SIZE, &[]).unwrap() };
    assert_eq!(code(&f, 0x2000_0100, 4), [0xde, 0xad, 0xbe, 0xef]);
    assert_eq!(
        code(&f, 0x2000_0200, 2),
        [0x56, 0x78],
        "a halfword takes its two bytes"
    );
    assert_eq!(code(&f, 0x2000_0300, 1), [0xdd], "a byte takes its byte");
    assert_eq!(
        *f.calls.borrow(),
        [
            PlatformCall::Mask,
            PlatformCall::Write {
                addr: 0x2000_0100,
                len: 4
            },
            PlatformCall::Write {
                addr: 0x2000_0200,
                len: 2
            },
            PlatformCall::Write {
                addr: 0x2000_0300,
                len: 1
            },
            PlatformCall::Flush {
                addr: 0x2000_0100,
                len: 16
            },
            PlatformCall::Flush {
                addr: 0x2000_0200,
                len: 16
            },
            PlatformCall::Flush {
                addr: 0x2000_0300,
                len: 16
            },
            PlatformCall::Restore,
        ]
    );
    assert_eq!((ins.patch_count(), ins.count(), f.depth.get()), (3, 0, 0));
    unsafe { ins.restore(&f, 5) };
    assert_eq!(code(&f, 0x2000_0100, 4), [1, 2, 3, 4]);
    assert_eq!(code(&f, 0x2000_0200, 2), [9, 9]);
    assert_eq!(code(&f, 0x2000_0300, 1), [7]);
    assert_eq!((ins.patch_count(), f.depth.get()), (0, 0));
}

#[test]
fn a_patch_whose_stock_differs_is_refused_outside_the_mask_and_writes_nothing() {
    let f = fake_with(&[(0x2000_0100, &[1, 2, 3, 4])]);
    let p = patch(0x2000_0100, 4, &[1, 2, 3, 5], 0xdead_beef);
    let mut ins = Installer::new();
    assert_eq!(
        unsafe { ins.install(&f, 0, &[], &[p], BASE, SIZE, &[]) },
        Err(E_HOOK_STOCK)
    );
    assert!(f.calls.borrow().is_empty());
    assert_eq!(code(&f, 0x2000_0100, 4), [1, 2, 3, 4]);
    assert_eq!(
        (
            ins.patch_count(),
            unsafe { ins.check(&f, &[], &[p], SIZE) }.err()
        ),
        (0, Some(E_HOOK_STOCK))
    );
}

/// A hook and a patch of one file install together or not at all: a patch that is not stock keeps the hook out, and a hook that is not stock keeps the patch out.
#[test]
fn hooks_and_patches_fail_together() {
    let sa = [0xaa; 6];
    let bs = [bind(0x1000_0000, 6, &sa)];
    let f = fake(&bs);
    f.put_code(0x2000_0100, &[1, 2, 3, 4]);
    let mut ins = Installer::new();
    let bad_patch = patch(0x2000_0100, 4, &[0, 0, 0, 0], 0xdead_beef);
    assert_eq!(
        unsafe { ins.install(&f, 0, &items(&bs), &[bad_patch], BASE, SIZE, &[]) },
        Err(E_HOOK_STOCK)
    );
    assert_eq!(code(&f, 0x1000_0000, 6), sa, "the hook was not written");
    assert_eq!((ins.count(), ins.patch_count()), (0, 0));
    let good_patch = patch(0x2000_0100, 4, &[1, 2, 3, 4], 0xdead_beef);
    f.put_code(0x1000_0000, &[0; 6]);
    assert_eq!(
        unsafe { ins.install(&f, 0, &items(&bs), &[good_patch], BASE, SIZE, &[]) },
        Err(E_HOOK_STOCK)
    );
    assert_eq!(
        code(&f, 0x2000_0100, 4),
        [1, 2, 3, 4],
        "the patch was not written"
    );
    assert_eq!((ins.count(), ins.patch_count()), (0, 0));
    assert!(!f
        .calls
        .borrow()
        .iter()
        .any(|c| matches!(c, PlatformCall::Write { .. })));
    // both stock: both go in
    f.put_code(0x1000_0000, &sa);
    unsafe {
        ins.install(&f, 0, &items(&bs), &[good_patch], BASE, SIZE, &[])
            .unwrap()
    };
    assert_eq!((ins.count(), ins.patch_count()), (1, 1));
    assert_eq!(code(&f, 0x1000_0000, 2), [0x4e, 0xf9]);
    assert_eq!(code(&f, 0x2000_0100, 4), [0xde, 0xad, 0xbe, 0xef]);
}

/// The live bytes are compared with the saved copy under the mask: a site that changed after the copy was read (another actor, an interrupt) refuses with nothing written and the
/// mask given back.
#[test]
fn a_site_that_changed_between_the_read_and_the_mask_is_refused_under_the_mask() {
    let (sa, pa) = ([0xaa; 6], [1u8, 2, 3, 4]);
    for patch_changes in [false, true] {
        let bs = [bind(0x1000_0000, 6, &sa)];
        let f = fake(&bs);
        f.put_code(0x2000_0100, &pa);
        let (at, bytes) = if patch_changes {
            (0x2000_0102, vec![0x77])
        } else {
            (0x1000_0003, vec![0x77])
        };
        *f.race_at_mask.borrow_mut() = Some(Box::new(move |f| f.put_code(at, &bytes)));
        let mut ins = Installer::new();
        let r = unsafe {
            ins.install(
                &f,
                0,
                &items(&bs),
                &[patch(0x2000_0100, 4, &pa, 0xdead_beef)],
                BASE,
                SIZE,
                &[(0x2000_0000, 1)],
            )
        };
        assert_eq!(r, Err(E_HOOK_STOCK), "patch_changes {patch_changes}");
        assert_eq!(
            *f.calls.borrow(),
            [PlatformCall::Mask, PlatformCall::Restore]
        );
        assert_eq!((ins.count(), ins.patch_count(), f.depth.get()), (0, 0, 0));
    }
}

#[test]
fn restore_writes_the_patches_back_in_the_reverse_of_the_install_order() {
    let f = fake_with(&[
        (0x2000_0100, &[1, 2, 3, 4]),
        (0x2000_0200, &[5, 6]),
        (0x2000_0300, &[7]),
    ]);
    let ps = [
        patch(0x2000_0100, 4, &[1, 2, 3, 4], 11),
        patch(0x2000_0200, 2, &[5, 6], 22),
        patch(0x2000_0300, 1, &[7], 33),
    ];
    let mut ins = Installer::new();
    unsafe { ins.install(&f, 1, &[], &ps, BASE, SIZE, &[]).unwrap() };
    f.calls.borrow_mut().clear();
    unsafe { ins.restore(&f, 1) };
    let writes: Vec<u32> = f
        .calls
        .borrow()
        .iter()
        .filter_map(|c| {
            if let PlatformCall::Write { addr, .. } = c {
                Some(*addr)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        writes,
        [0x2000_0300, 0x2000_0200, 0x2000_0100],
        "the last patch goes back first"
    );
}

#[test]
fn restore_keeps_the_patches_of_other_records_and_their_order() {
    let f = fake_with(&[
        (0x2000_0100, &[1, 2, 3, 4]),
        (0x2000_0200, &[5, 6]),
        (0x2000_0300, &[7]),
    ]);
    let mut ins = Installer::new();
    unsafe {
        ins.install(
            &f,
            1,
            &[],
            &[patch(0x2000_0100, 4, &[1, 2, 3, 4], 11)],
            BASE,
            SIZE,
            &[],
        )
        .unwrap();
        ins.install(
            &f,
            2,
            &[],
            &[patch(0x2000_0200, 2, &[5, 6], 22)],
            BASE,
            SIZE,
            &[],
        )
        .unwrap();
        ins.install(
            &f,
            1,
            &[],
            &[patch(0x2000_0300, 1, &[7], 33)],
            BASE,
            SIZE,
            &[],
        )
        .unwrap();
        ins.restore(&f, 1);
    }
    assert_eq!(ins.patch_count(), 1);
    assert_eq!(code(&f, 0x2000_0100, 4), [1, 2, 3, 4]);
    assert_eq!(code(&f, 0x2000_0300, 1), [7]);
    assert_eq!(
        code(&f, 0x2000_0200, 2),
        [0, 22],
        "record 2 keeps its patch"
    );
    unsafe { ins.restore(&f, 2) };
    assert_eq!(
        (ins.patch_count(), code(&f, 0x2000_0200, 2)),
        (0, vec![5, 6])
    );
}

#[test]
fn a_full_patch_log_refuses_and_writes_nothing() {
    let stock = [0u8; 4];
    let ps: Vec<PatchItem> = (0..PATCHES_MAX as u32 + 1)
        .map(|i| patch(0x2000_0000 + i * 16, 4, &stock, i))
        .collect();
    let f = fake(&[]);
    let mut ins = Installer::new();
    assert_eq!(
        unsafe { ins.install(&f, 0, &[], &ps, BASE, SIZE, &[]) },
        Err(E_PLAN_FIT)
    );
    assert!(f.calls.borrow().is_empty());
    // exactly the capacity fits; the next record finds no room, hooks and slots of it included
    unsafe {
        ins.install(&f, 0, &[], &ps[..PATCHES_MAX], BASE, SIZE, &[])
            .unwrap()
    };
    let sa = [0xaa; 6];
    let bs = [bind(0x1000_0000, 6, &sa)];
    f.put_code(0x1000_0000, &sa);
    f.calls.borrow_mut().clear();
    assert_eq!(
        unsafe { ins.install(&f, 1, &items(&bs), &ps[PATCHES_MAX..], BASE, SIZE, &[]) },
        Err(E_PLAN_FIT)
    );
    assert!(f.calls.borrow().is_empty());
    assert_eq!((ins.count(), ins.patch_count()), (0, PATCHES_MAX));
}

#[test]
fn a_patch_that_overlaps_a_hook_a_patch_or_an_installed_site_is_refused_and_a_bad_length_is_out_of_range(
) {
    let (sa, stock) = ([0xaa; 8], [0u8; 4]);
    let bs = [bind(0x1000_0000, 8, &sa)];
    let f = fake(&bs);
    let mut ins = Installer::new();
    // a patch inside a hook of the batch
    assert_eq!(
        unsafe {
            ins.install(
                &f,
                0,
                &items(&bs),
                &[patch(0x1000_0004, 4, &stock, 1)],
                BASE,
                SIZE,
                &[],
            )
        },
        Err(E_PLAN_OWNER)
    );
    // two patches of the batch
    let two = [
        patch(0x2000_0000, 4, &stock, 1),
        patch(0x2000_0002, 2, &stock, 2),
    ];
    assert_eq!(
        unsafe { ins.install(&f, 0, &[], &two, BASE, SIZE, &[]) },
        Err(E_PLAN_OWNER)
    );
    // a patch inside a site installed by another record, and a hook over an installed patch
    unsafe {
        ins.install(
            &f,
            1,
            &items(&bs),
            &[patch(0x2000_0000, 4, &stock, 1)],
            BASE,
            SIZE,
            &[],
        )
        .unwrap()
    };
    assert_eq!(
        unsafe {
            ins.install(
                &f,
                2,
                &[],
                &[patch(0x1000_0006, 2, &stock, 1)],
                BASE,
                SIZE,
                &[],
            )
        },
        Err(E_PLAN_OWNER)
    );
    assert_eq!(
        unsafe {
            ins.install(
                &f,
                2,
                &[],
                &[patch(0x2000_0003, 1, &stock, 1)],
                BASE,
                SIZE,
                &[],
            )
        },
        Err(E_PLAN_OWNER)
    );
    for len in [0u32, 3, 8] {
        assert_eq!(
            unsafe { ins.check(&f, &[], &[patch(0x3000_0000, len, &[0; 8], 1)], SIZE) },
            Err(E_RANGE),
            "len {len}"
        );
    }
}

#[test]
fn a_patch_value_that_does_not_fit_its_length_is_out_of_range_and_nothing_is_written() {
    let stock = [1u8, 2, 3, 4];
    let f = fake_with(&[(0x2000_0100, &stock)]);
    let mut ins = Installer::new();
    for (len, value) in [(1u32, 0x120u32), (2, 0x1_0000), (1, 0xffff_ffff)] {
        assert_eq!(
            unsafe {
                ins.install(
                    &f,
                    0,
                    &[],
                    &[patch(0x2000_0100, len, &stock, value)],
                    BASE,
                    SIZE,
                    &[],
                )
            },
            Err(E_RANGE),
            "len {len} value {value:#x}"
        );
    }
    assert!(
        f.calls.borrow().is_empty(),
        "no platform call before the refusal"
    );
    assert_eq!(
        (ins.patch_count(), code(&f, 0x2000_0100, 4)),
        (0, stock.to_vec())
    );
    // the largest value of each length is accepted
    for (len, value) in [(1u32, 0xffu32), (2, 0xffff), (4, 0xffff_ffff)] {
        assert_eq!(
            unsafe {
                ins.install(
                    &f,
                    1,
                    &[],
                    &[patch(0x2000_0100, len, &stock, value)],
                    BASE,
                    SIZE,
                    &[],
                )
            },
            Ok(()),
            "len {len}"
        );
        unsafe { ins.restore(&f, 1) };
    }
}

#[test]
fn safe_mode_installs_no_patch() {
    let f = fake_with(&[(0x2000_0100, &[1, 2, 3, 4])]);
    let mut ins = Installer::new();
    ins.set_armed(false);
    assert_eq!(
        unsafe {
            ins.install(
                &f,
                0,
                &[],
                &[patch(0x2000_0100, 4, &[1, 2, 3, 4], 9)],
                BASE,
                SIZE,
                &[],
            )
        },
        Ok(())
    );
    assert!(f.calls.borrow().is_empty());
    assert_eq!(
        (ins.patch_count(), code(&f, 0x2000_0100, 4)),
        (0, vec![1, 2, 3, 4])
    );
}

#[test]
fn restore_of_a_record_that_installed_nothing_costs_no_platform_call() {
    let f = FakePlatform::new(profiles::DN2);
    let mut ins = Installer::new();
    unsafe { ins.restore(&f, 3) };
    assert!(f.calls.borrow().is_empty());
}
