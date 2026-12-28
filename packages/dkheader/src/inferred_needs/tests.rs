extern crate std;

use super::*;

/// What the needs claim of the pool (owner hash, name hash): 0 when they list none.
fn claimed(n: &Needs, pool: (u32, u32)) -> u32 {
    n.claims()
        .iter()
        .find(|c| (c.owner, c.resource) == pool)
        .map_or(0, |c| c.count)
}
use std::vec;
use std::vec::Vec;

fn put(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_be_bytes());
}

/// A file with this image, bss, keys table and DSP section (both may be empty), laid out like the packer's: header, keys table, DSP
/// section, image. The tables the loader reads (relocations, imports) are empty.
fn dkm(image: u32, bss: u32, reg: &[u8], dsp: &[u8]) -> Vec<u8> {
    // a file always has a header table: with none given, the table of a module that needs and keeps nothing
    let none = register(&[]);
    let reg = if reg.is_empty() { &none[..] } else { reg };
    let reg_off = HEADER as usize;
    let dsp_off = (reg_off + reg.len()).div_ceil(16) * 16;
    let image_off = (dsp_off + dsp.len()).div_ceil(16) * 16;
    let total = image_off + image as usize;
    let mut f = vec![0u8; total];
    put(&mut f, 0, MAGIC);
    put(&mut f, 4, FORMAT);
    put(&mut f, 8, total as u32);
    put(&mut f, 0x0c, HEADER);
    put(&mut f, H_IMAGE_OFF as usize, image_off as u32);
    put(&mut f, H_IMAGE_SIZE as usize, image);
    put(&mut f, H_BSS as usize, bss);
    put(&mut f, H_ALIGN as usize, 4);
    for at in [H_RELOC_OFF, H_IMPORT_OFF] {
        put(&mut f, at as usize, HEADER);
    }
    put(&mut f, H_REG_OFF as usize, reg_off as u32);
    put(&mut f, H_REG_SIZE as usize, reg.len() as u32);
    put(&mut f, H_DSP_OFF as usize, dsp_off as u32);
    put(&mut f, H_DSP_SIZE as usize, dsp.len() as u32);
    f[reg_off..reg_off + reg.len()].copy_from_slice(reg);
    f[dsp_off..dsp_off + dsp.len()].copy_from_slice(dsp);
    f
}

use crate::{KIND_MACHINE, KIND_PAGE, KIND_PARAM};

/// A header table whose row counts are those of these kinds (one machine key per machine row).
fn register(kinds: &[u32]) -> Vec<u8> {
    let n = |k: u32| kinds.iter().filter(|&&x| x == k).count();
    let machines: Vec<u32> = (0..n(KIND_MACHINE) as u32).map(|i| 0x100 + i).collect();
    let rows = (
        n(KIND_MACHINE) as u32,
        n(KIND_PARAM) as u32,
        n(KIND_PAGE) as u32,
    );
    let mut t = vec![0u8; keys_size(rows, 0, machines.len(), 0)];
    write_keys(rows, 0, &machines, &[], &mut t).unwrap();
    t
}

/// A DSP section (no relocations or imports) of `image` bytes and `bss`, version `version`, and voice records `(state_bytes, voices)`.
fn dsp_section(version: u32, image: u32, bss: u32, voices: &[(u32, u32)]) -> Vec<u8> {
    let stride = if version == 1 {
        16
    } else if version == 2 {
        48
    } else {
        64
    };
    let voice_off = DSP_HEADER as usize;
    let image_off = voice_off + stride * voices.len();
    let mut s = vec![0u8; image_off + image as usize];
    put(&mut s, 0, DSP_MAGIC);
    put(&mut s, 4, version);
    put(&mut s, 8, 1);
    put(&mut s, 0x0c, image);
    put(&mut s, 0x10, bss);
    put(&mut s, 0x14, 16);
    put(&mut s, 0x18, image_off as u32);
    put(&mut s, 0x1c, voice_off as u32);
    put(&mut s, 0x24, voice_off as u32);
    put(&mut s, 0x2c, voice_off as u32);
    put(&mut s, 0x30, voices.len() as u32);
    for (i, &(state, count)) in voices.iter().enumerate() {
        let at = voice_off + stride * i;
        put(&mut s, at, 17 + i as u32);
        if version == 3 {
            put(&mut s, at + 12, state);
            put(&mut s, at + 52, count);
        }
    }
    s
}

fn of(f: &[u8]) -> Result<Needs, Error> {
    needs_of(&mut &f[..])
}

/// The payload of the arena block of a module of `total` bytes of image and bss that registers no settings: the record behind them, rounded to 16 as the arena does.
fn in_block(total: u32) -> u32 {
    record_block_bytes(total, false).next_multiple_of(16)
}

/// `f` with these names as its ColdFire import table (the file grows by the table).
fn with_imports(mut f: Vec<u8>, names: &[&str]) -> Vec<u8> {
    let at = f.len();
    for n in names {
        let mut e = [0u8; CF_IMPORT_LEN as usize];
        e[..n.len()].copy_from_slice(n.as_bytes());
        f.extend_from_slice(&e);
    }
    put(&mut f, H_IMPORT_OFF as usize, at as u32);
    put(&mut f, H_IMPORT_N as usize, names.len() as u32);
    let len = f.len() as u32;
    put(&mut f, 8, len);
    f
}

#[test]
fn a_coldfire_only_module_takes_an_arena_block() {
    // image 12 + bss 20 = 32: two units of 16, and the header
    let n = of(&dkm(12, 20, &[], &[])).unwrap();
    assert_eq!(n.arena, in_block(32) + ARENA_HDR);
    assert_eq!(
        (
            n.arena_xfer,
            n.dsp_area,
            n.dsp_align,
            claimed(&n, POOL_MACHINE_ROWS),
            claimed(&n, POOL_VOICE_ROWS),
            claimed(&n, POOL_PARAM_ROWS),
            claimed(&n, POOL_PAGE_ROWS),
            claimed(&n, POOL_FX_SLOTS)
        ),
        (0, 0, 0, 0, 0, 0, 0, 0)
    );
    assert_eq!(n.file_size as usize, dkm(12, 20, &[], &[]).len());
    // rounded up to 16
    assert_eq!(
        of(&dkm(4, 0, &[], &[])).unwrap().arena,
        in_block(4) + ARENA_HDR
    );
    assert_eq!(
        of(&dkm(17, 0, &[], &[])).unwrap().arena,
        in_block(17) + ARENA_HDR
    );
}

#[test]
fn the_rows_come_from_the_keys_table() {
    let t = {
        let mut t = [0u8; 256];
        let size = write_keys((2, 9, 3), 0x1b0, &[0x11, 0x22], &[0x33], &mut t).unwrap();
        t[..size].to_vec()
    };
    let n = of(&dkm(4, 0, &t, &[])).unwrap();
    assert_eq!(
        (
            claimed(&n, POOL_MACHINE_ROWS),
            claimed(&n, POOL_PARAM_ROWS),
            claimed(&n, POOL_PAGE_ROWS)
        ),
        (2, 9, 3)
    );
    // the record block is one more arena block: 0x1b0 payload bytes and the header
    let plain = of(&dkm(4, 0, &[], &[])).unwrap().arena;
    assert_eq!(n.arena, plain + arena_block(0x1b0).unwrap());
    // a module with no machine and no effect has the head only
    assert_eq!(
        claimed(&of(&dkm(4, 0, &[], &[])).unwrap(), POOL_MACHINE_ROWS),
        0
    );
    // a file without a table (the format of runtime 0.7 with no machine) is refused
    let mut old = dkm(4, 0, &[], &[]);
    put(&mut old, H_REG_SIZE as usize, 0);
    assert_eq!(of(&old), Err(Error::Register));
    // a table whose size is not the counts' size, is refused
    assert_eq!(of(&dkm(4, 0, &t[..t.len() - 4], &[])), Err(Error::Register));
}

#[test]
fn the_dsp_cost_comes_from_the_uses_of_the_keys_table() {
    let claim = |pool: (u32, u32), count| Claim {
        owner: pool.0,
        resource: pool.1,
        count,
    };
    let claims = [
        claim(crate::POOL_DSP_COST_VOICE, 6239),
        claim(crate::POOL_DSP_COST_FX, 5282),
    ];
    let table = Table {
        claims: &claims,
        ..Default::default()
    };
    let mut t = vec![0u8; table_size(&table)];
    write_table(&table, &mut t).unwrap();
    let n = of(&dkm(4, 0, &t, &[])).unwrap();
    assert_eq!(
        (
            claimed(&n, POOL_DSP_COST_VOICE),
            claimed(&n, POOL_DSP_COST_FX)
        ),
        (6239, 5282)
    );
    // a module that lists none has no cost
    let n = of(&dkm(4, 0, &[], &[])).unwrap();
    assert_eq!(
        (
            claimed(&n, POOL_DSP_COST_VOICE),
            claimed(&n, POOL_DSP_COST_FX)
        ),
        (0, 0)
    );
}

#[test]
fn the_menu_reader_reads_the_one_table_version_and_refuses_every_other() {
    let claims = [Claim {
        owner: crate::POOL_MACHINE_ROWS.0,
        resource: crate::POOL_MACHINE_ROWS.1,
        count: 3,
    }];
    let stock = [1u8, 2, 3];
    let table = Table {
        claims: &claims,
        slots: &[Slot {
            id: 1,
            flags: 0,
            entry: 0x40,
        }],
        provides: &[Pair { a: 5, b: 1 }],
        bind: &[Bind {
            site: 6,
            addr: 0x1000,
            tramp: 0x20,
            stock: &stock,
        }],
        ..Default::default()
    };
    let mut t = vec![0u8; table_size(&table)];
    write_table(&table, &mut t).unwrap();
    assert_eq!(t[5], 4);
    assert_eq!(
        claimed(&of(&dkm(4, 0, &t, &[])).unwrap(), POOL_MACHINE_ROWS),
        3
    );
    // the versions of the packers before version 4 and a newer one are refused
    for v in [1, 2, 3, 5] {
        t[5] = v;
        assert_eq!(of(&dkm(4, 0, &t, &[])), Err(Error::Register), "version {v}");
    }
}

#[test]
fn a_dsp_section_takes_a_range_a_block_and_voice_rows() {
    // image 8, bss 100, three states of 20 (24 each) of one voice record: 108 -> 112, + 72 = 184, granule 192
    let f = dkm(4, 0, &[], &dsp_section(3, 8, 100, &[(20, 3)]));
    let n = of(&f).unwrap();
    assert_eq!(
        (
            n.dsp_area,
            n.dsp_align,
            claimed(&n, POOL_VOICE_ROWS),
            n.arena_xfer
        ),
        (192, 16, 1, 16 + ARENA_HDR)
    );
    // version 2 voices have no state: 108 -> 112 -> granule 128
    let n = of(&dkm(4, 0, &[], &dsp_section(2, 8, 100, &[(0, 0), (0, 0)]))).unwrap();
    assert_eq!((n.dsp_area, claimed(&n, POOL_VOICE_ROWS)), (128, 2));
    // version 1 too
    let n = of(&dkm(4, 0, &[], &dsp_section(1, 8, 0, &[(0, 0)]))).unwrap();
    assert_eq!((n.dsp_area, claimed(&n, POOL_VOICE_ROWS)), (64, 1));
    // two voice records of version 3: the states of each, in turn
    let n = of(&dkm(4, 0, &[], &dsp_section(3, 64, 0, &[(8, 2), (12, 1)]))).unwrap();
    assert_eq!(n.dsp_area, (64u32 + 16 + 16).div_ceil(GRANULE) * GRANULE);
    // the DSP image's block is the image rounded to 16, and the header
    assert_eq!(
        of(&dkm(4, 0, &[], &dsp_section(2, 20, 0, &[(0, 0)])))
            .unwrap()
            .arena_xfer,
        32 + ARENA_HDR
    );
    // the placement can lose up to align - 8 bytes
    let n = of(&f).unwrap();
    assert_eq!(n.dsp_need(), 192 + 8);
    assert_eq!(Needs::default().dsp_need(), 0);
}

/// A version 4 DSP section: one voice record of version 3 form is not needed, `fx` effect records `(state_bytes)` follow an empty voice table.
fn dsp_section_v4(image: u32, bss: u32, fx: &[u32]) -> Vec<u8> {
    let fx_off = DSP_HEADER as usize;
    let image_off = fx_off + FX_LEN as usize * fx.len();
    let mut s = vec![0u8; image_off + image as usize];
    put(&mut s, 0, DSP_MAGIC);
    put(&mut s, 4, 4);
    put(&mut s, 8, 1);
    put(&mut s, 0x0c, image);
    put(&mut s, 0x10, bss);
    put(&mut s, 0x14, 16);
    put(&mut s, 0x18, image_off as u32);
    put(&mut s, 0x1c, fx_off as u32);
    put(&mut s, 0x24, fx_off as u32);
    put(&mut s, 0x2c, fx_off as u32);
    put(&mut s, 0x34, fx_off as u32);
    put(&mut s, 0x38, fx.len() as u32);
    for (i, &state) in fx.iter().enumerate() {
        put(&mut s, fx_off + FX_LEN as usize * i + 8, state);
    }
    s
}

#[test]
fn effect_records_take_effect_slots_and_their_state() {
    // image 8, bss 100 (108 -> 112), one effect with 20 bytes of state (24): 136, granule 192; no voice row
    let n = of(&dkm(4, 0, &[], &dsp_section_v4(8, 100, &[20]))).unwrap();
    assert_eq!(
        (
            claimed(&n, POOL_FX_SLOTS),
            claimed(&n, POOL_VOICE_ROWS),
            n.dsp_area,
            n.arena_xfer
        ),
        (1, 0, 192, 16 + ARENA_HDR)
    );
    // an effect with no state adds none; three effects count three slots and add their states in turn
    let n = of(&dkm(4, 0, &[], &dsp_section_v4(8, 0, &[0]))).unwrap();
    assert_eq!((claimed(&n, POOL_FX_SLOTS), n.dsp_area), (1, 64));
    let n = of(&dkm(4, 0, &[], &dsp_section_v4(64, 0, &[8, 12, 16]))).unwrap();
    assert_eq!(claimed(&n, POOL_FX_SLOTS), 3);
    assert_eq!(
        n.dsp_area,
        (64u32 + 8 + 16 + 16).div_ceil(GRANULE) * GRANULE
    );
    // versions before 4 take no slot
    assert_eq!(
        claimed(
            &of(&dkm(4, 0, &[], &dsp_section(3, 8, 0, &[(0, 0)]))).unwrap(),
            POOL_FX_SLOTS
        ),
        0
    );
    // more than DK_FX_MAX records, a table outside the section and an absurd state are refused
    let f = dkm(4, 0, &[], &dsp_section_v4(8, 0, &[0, 0, 0, 0, 0]));
    assert_eq!(of(&f), Err(Error::Dsp));
    let mut bad = dsp_section_v4(8, 0, &[0]);
    put(&mut bad, 0x34, 0x1000);
    assert_eq!(of(&dkm(4, 0, &[], &bad)), Err(Error::Dsp));
    assert_eq!(
        of(&dkm(
            4,
            0,
            &[],
            &dsp_section_v4(8, 0, &[MAX_STATE_BYTES + 4])
        )),
        Err(Error::Dsp)
    );
}

#[test]
fn the_claims_of_a_file_add_up_per_pool_and_more_pools_than_a_header_holds_are_refused() {
    let mut n = Needs::default();
    assert_eq!(n.claims(), []);
    n.claim(1, 2, 3).unwrap();
    n.claim(1, 2, 4).unwrap();
    n.claim(5, 6, 0).unwrap();
    assert_eq!(
        n.claims(),
        [Claim {
            owner: 1,
            resource: 2,
            count: 7
        }],
        "one pool adds up; zero units is no claim"
    );
    for i in 1..NEED_CLAIMS as u32 {
        n.claim(10, i, 1).unwrap();
    }
    assert_eq!(n.claim(11, 0, 1), Err(Error::Sizes));
    assert_eq!(n.claims().len(), NEED_CLAIMS);
}

#[test]
fn a_file_that_is_not_a_dkm_has_no_needs() {
    let good = dkm(4, 0, &[], &[]);
    assert_eq!(of(&[]), Err(Error::Header));
    assert_eq!(of(&good[..HEADER as usize - 1]), Err(Error::Header));
    let mut f = good.clone();
    f[0] ^= 1;
    assert_eq!(of(&f), Err(Error::Header));
    let mut f = good.clone();
    put(&mut f, 4, 2); // another format
    assert_eq!(of(&f), Err(Error::Header));
    let mut f = good.clone();
    put(&mut f, 8, good.len() as u32 + 1); // the size field is not the file's
    assert_eq!(of(&f), Err(Error::Header));
    let mut f = good.clone();
    put(&mut f, 0x0c, 0xd0); // another header size
    assert_eq!(of(&f), Err(Error::Header));
    // a file cut short: the size field no longer matches
    assert_eq!(of(&good[..good.len() - 1]), Err(Error::Header));
}

#[test]
fn absurd_sizes_and_counts_are_refused_without_a_panic() {
    let reg = register(&[KIND_PARAM, KIND_MACHINE]);
    let dsp = dsp_section(3, 8, 0, &[(20, 3)]);
    let good = dkm(16, 0, &reg, &dsp);
    assert!(of(&good).is_ok());
    let edit = |at: usize, v: u32| {
        let mut f = good.clone();
        put(&mut f, at, v);
        f
    };
    let dsp_off = u32::from_be_bytes(
        good[H_DSP_OFF as usize..H_DSP_OFF as usize + 4]
            .try_into()
            .unwrap(),
    ) as usize;
    let reg_off = HEADER as usize;
    // header
    assert_eq!(of(&edit(H_IMAGE_SIZE as usize, 0)), Err(Error::Sizes));
    assert_eq!(
        of(&edit(H_IMAGE_SIZE as usize, good.len() as u32 + 1)),
        Err(Error::Sizes)
    );
    assert_eq!(
        of(&edit(H_IMAGE_SIZE as usize, u32::MAX)),
        Err(Error::Sizes)
    );
    // image + bss overflows
    let mut f = edit(H_IMAGE_SIZE as usize, 16);
    put(&mut f, H_BSS as usize, u32::MAX);
    assert_eq!(of(&f), Err(Error::Sizes));
    // a bss that is not an overflow is a need, not an error: the device's arena decides
    put(&mut f, H_BSS as usize, 0x4000_0000);
    assert_eq!(of(&f).unwrap().arena, in_block(0x4000_0010) + ARENA_HDR);
    assert_eq!(of(&edit(H_ALIGN as usize, 0)), Err(Error::Sizes));
    assert_eq!(of(&edit(H_ALIGN as usize, 32)), Err(Error::Sizes));
    assert_eq!(of(&edit(H_ALIGN as usize, 12)), Err(Error::Sizes));
    assert_eq!(of(&edit(H_RELOC_N as usize, 4097)), Err(Error::Sizes));
    assert_eq!(of(&edit(H_RELOC_N as usize, u32::MAX)), Err(Error::Sizes));
    assert_eq!(of(&edit(H_IMPORT_N as usize, 65)), Err(Error::Sizes));
    assert_eq!(
        of(&edit(H_IMAGE_OFF as usize, u32::MAX - 15)),
        Err(Error::Sizes)
    );
    assert_eq!(of(&edit(H_REG_OFF as usize, u32::MAX)), Err(Error::Sizes));
    assert_eq!(of(&edit(H_REG_SIZE as usize, u32::MAX)), Err(Error::Sizes));
    assert_eq!(of(&edit(H_DSP_OFF as usize, u32::MAX)), Err(Error::Sizes));
    assert_eq!(of(&edit(H_DSP_SIZE as usize, u32::MAX)), Err(Error::Sizes));
    // a DSP section that runs past the file (truncated): its size field says more than the file has
    assert_eq!(
        of(&edit(H_DSP_SIZE as usize, good.len() as u32)),
        Err(Error::Sizes)
    );
    // keys table
    assert_eq!(of(&edit(reg_off, 0)), Err(Error::Register)); // no magic: the table of runtime 0.7
    assert_eq!(
        of(&edit(reg_off + crate::table::HEAD + 4, u32::MAX)),
        Err(Error::Register)
    ); // the first entry is longer than the table
    assert_eq!(of(&edit(H_REG_SIZE as usize, 8)), Err(Error::Register)); // too short for its head
                                                                         // DSP section
    let d = |at: usize, v: u32| edit(dsp_off + at, v);
    assert_eq!(of(&d(0, 0)), Err(Error::Dsp));
    assert_eq!(of(&d(4, 0)), Err(Error::Dsp));
    assert_eq!(of(&d(4, 5)), Err(Error::Dsp));
    assert_eq!(of(&d(0x0c, 0)), Err(Error::Dsp));
    assert_eq!(of(&d(0x0c, 10)), Err(Error::Dsp)); // not a multiple of 4
    assert_eq!(of(&d(0x0c, u32::MAX - 3)), Err(Error::Dsp));
    assert_eq!(of(&d(0x10, 6)), Err(Error::Dsp)); // bss
    assert_eq!(of(&d(0x14, 4)), Err(Error::Dsp));
    assert_eq!(of(&d(0x14, 128)), Err(Error::Dsp));
    assert_eq!(of(&d(0x14, 24)), Err(Error::Dsp));
    assert_eq!(of(&d(0x18, u32::MAX)), Err(Error::Dsp));
    assert_eq!(of(&d(0x20, MAX_RELOCS + 1)), Err(Error::Dsp));
    assert_eq!(of(&d(0x20, u32::MAX)), Err(Error::Dsp));
    assert_eq!(of(&d(0x28, MAX_IMPORTS + 1)), Err(Error::Dsp));
    assert_eq!(of(&d(0x2c, u32::MAX)), Err(Error::Dsp));
    assert_eq!(of(&d(0x30, MAX_VOICE_ROWS + 1)), Err(Error::Dsp));
    assert_eq!(of(&d(0x30, u32::MAX)), Err(Error::Dsp));
    assert_eq!(of(&d(0x30, 8)), Err(Error::Dsp)); // eight voice records do not fit this section
    let v = DSP_HEADER as usize;
    assert_eq!(of(&d(v + 12, MAX_STATE_BYTES + 1)), Err(Error::Dsp)); // state bytes
    assert_eq!(of(&d(v + 12, u32::MAX)), Err(Error::Dsp));
    assert_eq!(of(&d(v + 52, MAX_STATE_VOICES + 1)), Err(Error::Dsp)); // voices
    assert_eq!(of(&d(v + 52, u32::MAX)), Err(Error::Dsp));
    // the largest state and the most voices: a big range, not an error, and no overflow
    let mut f = d(v + 12, MAX_STATE_BYTES);
    put(&mut f, dsp_off + v + 52, MAX_STATE_VOICES);
    assert_eq!(
        of(&f).unwrap().dsp_area,
        MAX_STATE_BYTES * MAX_STATE_VOICES + GRANULE
    );
    // the ranges of several voice records add up past 32 bits
    let big = dsp_section(3, 8, 0, &[(MAX_STATE_BYTES, MAX_STATE_VOICES); 8]);
    assert_eq!(of(&dkm(4, 0, &[], &big)), Err(Error::Dsp));
}

#[test]
fn every_truncation_and_every_byte_edit_ends_in_a_value_or_an_error() {
    // not a proof: the file is cut at every length and each of its first 0x200 bytes takes a few other values; nothing panics, nothing reads past
    // the end, and a cut file is refused (its size field no longer matches)
    struct Probe<'a> {
        f: &'a [u8],
        past: bool,
    }
    impl Bytes for Probe<'_> {
        fn size(&self) -> u32 {
            self.f.len() as u32
        }
        fn read(&mut self, at: u32, out: &mut [u8]) -> bool {
            let end = at as usize + out.len();
            if end > self.f.len() {
                self.past = true;
                return false;
            }
            out.copy_from_slice(&self.f[at as usize..end]);
            true
        }
    }
    let reg = register(&[KIND_PARAM, KIND_MACHINE, KIND_PAGE]);
    let good = dkm(32, 8, &reg, &dsp_section(3, 24, 8, &[(16, 2), (8, 1)]));
    assert!(of(&good).is_ok());
    for cut in 0..good.len() {
        let mut p = Probe {
            f: &good[..cut],
            past: false,
        };
        assert!(needs_of(&mut p).is_err(), "cut at {cut}");
        assert!(!p.past, "a read past the end at {cut}");
    }
    let mut x = 0x2545_f491u32;
    for at in 0..0x200.min(good.len()) {
        for _ in 0..8 {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            let mut f = good.clone();
            f[at] = x as u8;
            let mut p = Probe { f: &f, past: false };
            let _ = needs_of(&mut p);
            assert!(!p.past, "a read past the end after editing byte {at}");
        }
    }
}

#[test]
fn a_source_that_cannot_be_read_is_unreadable() {
    struct Dead(u32);
    impl Bytes for Dead {
        fn size(&self) -> u32 {
            self.0
        }
        fn read(&mut self, _: u32, _: &mut [u8]) -> bool {
            false
        }
    }
    assert_eq!(needs_of(&mut Dead(1000)), Err(Error::Unreadable));
    // too short to be a file: refused before any read
    assert_eq!(needs_of(&mut Dead(10)), Err(Error::Header));
    assert_eq!(Error::Unreadable.text(), "the file cannot be read");
}

#[test]
fn the_reads_stay_in_the_tables_the_loader_reads() {
    // a card feeds the file by sectors: the answer needs the header, the register table's record heads and the DSP section's header and voice
    // table, not the image
    struct Log<'a> {
        f: &'a [u8],
        reads: Vec<(u32, usize)>,
    }
    impl Bytes for Log<'_> {
        fn size(&self) -> u32 {
            self.f.len() as u32
        }
        fn read(&mut self, at: u32, out: &mut [u8]) -> bool {
            self.reads.push((at, out.len()));
            out.copy_from_slice(&self.f[at as usize..at as usize + out.len()]);
            true
        }
    }
    let reg = register(&[KIND_PARAM, KIND_MACHINE]);
    let dsp = dsp_section(3, 4096, 0, &[(8, 1)]);
    let f = dkm(4096, 0, &reg, &dsp);
    let image_off = u32::from_be_bytes(
        f[H_IMAGE_OFF as usize..H_IMAGE_OFF as usize + 4]
            .try_into()
            .unwrap(),
    );
    let mut l = Log {
        f: &f,
        reads: vec![],
    };
    needs_of(&mut l).unwrap();
    assert!(
        l.reads
            .iter()
            .all(|&(at, n)| at as usize + n <= image_off as usize),
        "{:?}",
        l.reads
    );
    assert!(l.reads.len() < 60, "{} reads", l.reads.len());
}

#[test]
fn sample_track_record_v5_needs_kind_2_zero_blocks_and_no_overlap() {
    let mut dsp = dsp_section_v4(768, 0, &[8]);
    let record_off = DSP_HEADER as usize + FX_LEN as usize;
    dsp.splice(record_off..record_off, [0u8; 32]);
    put(&mut dsp, 4, 5);
    put(&mut dsp, 0x18, record_off as u32 + 32);
    put(&mut dsp, 0x3c, record_off as u32);
    for (i, w) in [2u32, 7, 0, 512, 0, 0, 0, 0].iter().enumerate() {
        dsp[record_off + i * 4..record_off + i * 4 + 4].copy_from_slice(&w.to_le_bytes());
    }
    assert_eq!(
        claimed(&of(&dkm(4, 0, &[], &dsp)).unwrap(), POOL_FX_SLOTS),
        1
    );
    for (word, value) in [
        (0, 1u32),
        (0, 3),
        (2, 2),
        (2, 520),
        (3, 4),
        (3, 520),
        (4, 1),
        (7, 1),
    ] {
        let mut bad = dsp.clone();
        bad[record_off + word * 4..record_off + word * 4 + 4].copy_from_slice(&value.to_le_bytes());
        assert_eq!(
            of(&dkm(4, 0, &[], &bad)),
            Err(Error::Dsp),
            "word {word}: {value}"
        );
    }
    let mut bad = dsp.clone();
    put(&mut bad, 0x3c, DSP_HEADER);
    assert_eq!(of(&dkm(4, 0, &[], &bad)), Err(Error::Dsp));
    let image_off = record_off + 32;
    dsp[image_off] = 1;
    assert_eq!(of(&dkm(4, 0, &[], &dsp)), Err(Error::Dsp));
}

/// The packed voice of the peer voice host: header words as peer/payload.h lists them.
fn voice_section(device: u32, key: u32, code: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for w in [
        peer_voice::MAGIC,
        peer_voice::ABI,
        device,
        key,
        0,
        2,
        1,
        0,
        1,
        0,
        0,
        code.len() as u32,
    ] {
        out.extend_from_slice(&w.to_be_bytes());
    }
    out.resize(peer_voice::HEADER_BYTES, 0);
    out.extend_from_slice(code);
    out
}

#[test]
fn a_peer_voice_is_keyed_to_one_machine_and_uses_no_sharc_rows() {
    let table = register(&[KIND_MACHINE]);
    let mut payload = voice_section(3, 0x100, &[0x70, 0x00, 0x4e, 0x75]);
    let voice = peer_voice::Voice::parse(&payload, &table).unwrap();
    assert_eq!(voice.header().device(), 3);
    assert_eq!(voice.header().machine_key(), 0x100);
    assert_eq!(voice.section(), &payload[..]);
    let file = dkm(32, 0, &table, &payload);
    let needs = needs_of(&mut &file[..]).unwrap();
    assert_eq!(claimed(&needs, POOL_MACHINE_ROWS), 1);
    assert_eq!(
        (
            claimed(&needs, POOL_VOICE_ROWS),
            needs.dsp_area,
            needs.arena_xfer
        ),
        (0, 0, 0)
    );

    let mut service = file;
    put(&mut service, H_ROLE as usize, 1);
    assert_eq!(needs_of(&mut &service[..]), Err(Error::PeerVoice));

    let two = register(&[KIND_MACHINE, KIND_MACHINE]);
    assert!(peer_voice::Voice::parse(&payload, &two).is_err());
    // an entry outside the code, an odd code length, a declared length that is not the section's, an ABI of another version (DKPV 2, whose header has no defaults)
    for (at, value) in [(19, 4u8), (47, 2), (47, 6), (7, 2)] {
        let saved = payload[at];
        payload[at] = value;
        assert!(peer_voice::Voice::parse(&payload, &table).is_err());
        assert_eq!(
            needs_of(&mut &dkm(32, 0, &table, &payload)[..]),
            Err(Error::PeerVoice)
        );
        payload[at] = saved;
    }
    assert!(peer_voice::Voice::parse(&payload[..peer_voice::HEADER_BYTES - 4], &table).is_err());
}

/// A module packed before the playhead (ABI 3, an 88-byte header) is a voice without one: it parses and its file passes the loader's checks, so a Syntakt module that was built earlier loads without a repack.
#[test]
fn a_peer_voice_of_abi_3_is_still_read() {
    let table = register(&[KIND_MACHINE]);
    let code = [0x70, 0x00, 0x4e, 0x75];
    let mut old = voice_section(3, 0x100, &code);
    old[4..8].copy_from_slice(&peer_voice::ABI_3.to_be_bytes());
    old.drain(peer_voice::HEADER_BYTES_ABI_3..peer_voice::HEADER_BYTES);
    assert_eq!(old.len(), peer_voice::HEADER_BYTES_ABI_3 + code.len());
    let voice = peer_voice::Voice::parse(&old, &table).unwrap();
    assert_eq!(voice.header().machine_key(), 0x100);
    assert!(peer_voice::section_len_fits(old.len()));
    needs_of(&mut &dkm(32, 0, &table, &old)[..]).unwrap();
    // the code of an ABI 3 voice does not start after an ABI 4 header
    let mut mixed = old.clone();
    mixed[4..8].copy_from_slice(&peer_voice::ABI.to_be_bytes());
    assert!(peer_voice::Voice::parse(&mixed, &table).is_err());
}

#[test]
fn a_module_that_registers_settings_takes_the_part_behind_its_record() {
    let plain = of(&with_imports(
        dkm(12, 20, &[], &[]),
        &["dk_machine_page_set_turn_scale"],
    ))
    .unwrap();
    let ui = of(&with_imports(
        dkm(12, 20, &[], &[]),
        &["dk_machine_page_set_turn_scale", "dk_workbench_register"],
    ))
    .unwrap();
    assert_eq!(plain.arena, in_block(32) + ARENA_HDR);
    assert_eq!(
        ui.arena,
        record_block_bytes(32, true).next_multiple_of(16) + ARENA_HDR
    );
    // the arena rounds each block to 16 bytes, so the part adds its bytes to within one round
    assert!(ui.arena + 16 > plain.arena + RECORD_UI_BYTES);
}

#[test]
fn a_service_file_takes_no_record() {
    let mut f = dkm(12, 20, &[], &[]);
    put(&mut f, H_ROLE as usize, 1);
    assert_eq!(of(&f).unwrap().arena, 32 + ARENA_HDR);
}

#[test]
fn a_listing_carries_the_declared_identity_and_the_version_of_the_header() {
    let mut keys = [0u8; 256];
    let id = Identity::new(module_type::MACHINE, category::MACHINES, "tom").unwrap();
    let size = write_table(
        &Table {
            identity: Some(id),
            ..Table::default()
        },
        &mut keys,
    )
    .unwrap();
    let mut f = dkm(4, 0, &keys[..size], &[]);
    put(&mut f, H_VERSION as usize, 0x0001_0203);
    let l = listing_of(&mut &f[..]).unwrap();
    assert_eq!((l.identity, l.version), (id, 0x0001_0203));
    assert_eq!(l.needs, of(&f).unwrap());
}

#[test]
fn a_listing_carries_the_name_of_a_file_that_has_one_and_an_empty_one_else() {
    for name in [DisplayName::new("Frequency shifter"), None] {
        let mut keys = [0u8; 256];
        let size = write_table(
            &Table {
                display_name: name,
                ..Table::default()
            },
            &mut keys,
        )
        .unwrap();
        let l = listing_of(&mut &dkm(4, 0, &keys[..size], &[])[..]).unwrap();
        assert_eq!(l.name, name.unwrap_or_default());
    }
}

#[test]
fn a_listing_of_a_file_without_the_entry_infers_the_identity_from_the_claims() {
    let t = {
        let mut t = [0u8; 256];
        let size = write_keys((1, 2, 1), 0, &[0x11], &[], &mut t).unwrap();
        t[..size].to_vec()
    };
    let l = listing_of(&mut &dkm(4, 0, &t, &[])[..]).unwrap();
    assert_eq!(
        (
            l.identity.kind(),
            l.identity.category(),
            l.identity.author()
        ),
        (module_type::MACHINE, category::MACHINES, "")
    );
}

#[test]
fn an_identity_entry_with_a_bad_item_makes_the_file_unreadable() {
    let mut keys = [0u8; 256];
    let id = Identity::new(module_type::TOOL, category::TOOLS, "x").unwrap();
    let size = write_table(
        &Table {
            identity: Some(id),
            ..Table::default()
        },
        &mut keys,
    )
    .unwrap();
    keys[table::HEAD + table::ENTRY_HEAD] = 0;
    assert_eq!(
        listing_of(&mut &dkm(4, 0, &keys[..size], &[])[..]).err(),
        Some(Error::Register)
    );
}

fn listing_with(needs: &[Need], platform_needs: &[Need]) -> Result<Listing, Error> {
    let mut keys = [0u8; 1024];
    let size = write_table(
        &Table {
            needs,
            platform_needs,
            ..Table::default()
        },
        &mut keys,
    )
    .unwrap();
    listing_of(&mut &dkm(4, 0, &keys[..size], &[])[..])
}

#[test]
fn a_listing_keeps_the_hard_needs_and_drops_the_soft_ones() {
    let need = |service, hard| Need {
        service,
        min_version: 0x0001_0000,
        hard,
    };
    let l = listing_with(
        &[need(1, true), need(2, false), need(3, true)],
        &[need(9, true), need(8, false)],
    )
    .unwrap();
    assert_eq!(l.hard_needs.services(), [need(1, true), need(3, true)]);
    assert_eq!(l.hard_needs.platform(), [need(9, true)]);
}

#[test]
fn more_hard_needs_than_a_package_may_have_make_the_file_unreadable() {
    let n = |i| Need {
        service: i,
        min_version: 0,
        hard: true,
    };
    let most: Vec<Need> = (0..PROVIDER_MAX).map(n).collect();
    assert!(listing_with(&most, &[]).is_ok());
    let over: Vec<Need> = (0..=PROVIDER_MAX).map(n).collect();
    assert_eq!(listing_with(&over, &[]).err(), Some(Error::Register));
}
