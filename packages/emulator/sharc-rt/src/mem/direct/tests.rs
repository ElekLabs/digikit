use super::super::*;

const B: u32 = BLOCK_SIZE as u32;
/// A low page with no storage of its own.
const LOW: u32 = 0x0020_0000;
/// A page partly backed by the loader.
const PART: u32 = 0x2001_0000;
const DDR: u32 = 0x8001_0000;
/// A page in a normal-word range.
const NW: u32 = 0x000a_0000;

/// Where the random operations write; `LOW` itself stays without storage.
const WRITE: [u32; 5] = [LOW + ALIAS, PART, PART + ALIAS, DDR, NW];
const CHECK: [u32; 7] = [LOW, LOW + ALIAS, PART, PART + ALIAS, DDR, NW, NW + ALIAS];
const BLOCKS: u32 = 3;

fn watched(m: &Mem, a: u32) -> bool {
    let idx = (a >> PAGE_BITS) as usize;
    let code =
        m.watch[idx] & WATCH_CODE != 0 && m.code_spans.iter().any(|&(lo, hi)| lo <= a && a < hi);
    let unit = (a as usize & (PAGE_SIZE - 1)) >> 1;
    code || m.dec_bits[idx]
        .as_deref()
        .is_some_and(|bits| bits[unit >> 6] >> (unit & 63) & 1 != 0)
}

fn special(m: &Mem, a: u32) -> bool {
    let idx = a >> PAGE_BITS;
    m.mmr[idx as usize]
        || m.ddr_range
            .is_some_and(|(lo, hi)| idx >= lo >> PAGE_BITS && idx <= (hi - 1) >> PAGE_BITS)
}

/// The entries of the block at START are exactly what the rules allow.
fn check(m: &Mem, start: u32) {
    let own = (0..B).any(|k| m.present(start + k));
    let home = if !own && start < ALIAS {
        start + ALIAS
    } else {
        start
    };
    let load = !crate::addressing::nw_band(start)
        && !special(m, start)
        && !special(m, home)
        && (0..B).all(|k| m.present(home + k));
    let store = load
        && (0..B).all(|k| m.dirty(home + k) && !watched(m, start + k) && !watched(m, home + k));
    for k in 0..B {
        let a = start + k;
        for (what, got, want) in [
            ("load", m.direct.load(a), load),
            ("store", m.direct.store(a), store),
        ] {
            if want {
                assert_eq!(m.home_of(a), home + k, "home of {a:#x}");
                let host = m.bytes_in_page(home + k, 1).unwrap().as_ptr();
                assert_eq!(got as *const u8, host, "{what} {a:#x}");
            } else {
                assert!(got.is_null(), "{what} {a:#x} has an entry");
            }
        }
    }
}

#[test]
fn entries_follow_the_rules_through_random_operations() {
    random_operations(false);
}

#[test]
fn entries_follow_the_rules_with_whole_blocks_marked() {
    random_operations(true);
}

fn random_operations(whole_blocks: bool) {
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = move |n: u32| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 32) as u32 % n
    };
    let mut m = Mem::new();
    m.mark_whole_blocks(whole_blocks);
    let mut journal: Vec<(u32, u8, u8)> = Vec::new();
    for _ in 0..3000 {
        let base = WRITE[next(WRITE.len() as u32) as usize];
        let block = base + next(BLOCKS) * B;
        // Half of the addresses hit the block edges.
        let off = match next(4) {
            0 => 0,
            1 => B - 4,
            _ => next(B - 4),
        };
        let a = block + off;
        // None: the operation may change any block.
        let mut at = Some(a);
        match next(16) {
            0 => {
                let len = match next(3) {
                    0 => B,
                    1 => B - 1,
                    _ => next(B) + 1,
                };
                m.load(block, &vec![next(256) as u8; len as usize]);
                m.reset();
                journal.clear();
                at = None;
            }
            1 | 2 => {
                for k in 0..B {
                    m.write_byte(block + k, k as u8);
                }
            }
            3 | 4 => {
                let (old, flags) = m.write_byte(a, next(256) as u8);
                journal.push((a, old, flags));
            }
            5 | 6 => {
                if let Some((a, old, flags)) = journal.pop() {
                    m.restore(a, old, flags);
                    at = Some(a);
                }
            }
            7 => {
                m.fast_write(a, [1, 2, 4][next(3) as usize], next(u32::MAX));
            }
            8 => {
                // The short-word address of A, or of its L2 form.
                if (0x2800_0000..0x2a00_0000).contains(&a) {
                    m.watch_sw((a - 0x2800_0000) / 2);
                } else if (PART..PART + 0x1_0000).contains(&a) {
                    m.watch_sw(0xb8_0000 + (a - 0x2000_0000) / 2);
                }
                at = None;
            }
            9 => {
                m.watch_code(a, a + 1 + next(8));
                at = None;
            }
            10 => {
                m.unwatch_code();
                at = None;
            }
            11 => {
                let mut mmr = vec![false; NPAGES];
                if next(2) == 0 {
                    mmr[(base >> PAGE_BITS) as usize] = true;
                }
                m.set_mmr_pages(mmr);
                at = None;
            }
            12 => {
                let range = (next(2) == 0).then_some((DDR, DDR + 4));
                m.set_ddr_monitor(range).unwrap();
                at = None;
            }
            _ => {
                m.write_byte(a, next(256) as u8);
            }
        }
        match at {
            Some(a) => {
                let start = a & !(B - 1);
                check(&m, start);
                check(&m, start.wrapping_add(ALIAS));
                if start >= ALIAS {
                    check(&m, start - ALIAS);
                }
            }
            None => {
                for base in CHECK {
                    for k in 0..BLOCKS {
                        check(&m, base + k * B);
                    }
                }
            }
        }
    }
}

const A: u32 = 0x2820_0000;

fn fill(m: &mut Mem, start: u32) {
    for k in 0..B {
        m.write_byte(start + k, 0x55);
    }
}

#[test]
fn one_absent_byte_keeps_the_block_on_the_rules() {
    let mut m = Mem::new();
    for k in (0..B).filter(|&k| k != 100) {
        m.write_byte(A + k, 1);
    }
    for k in (0..B).step_by(4) {
        assert_eq!(m.direct_read(A + k, 4), None);
    }
    m.write_byte(A + 100, 1);
    assert_eq!(m.direct_read(A, 4), Some(0x0101_0101));
}

#[test]
fn undoing_the_write_that_completed_a_block_withdraws_the_entry() {
    let mut m = Mem::new();
    for k in 0..B - 1 {
        m.write_byte(A + k, 1);
    }
    let (old, flags) = m.write_byte(A + B - 1, 1);
    assert!(m.direct_read(A, 4).is_some());
    m.restore(A + B - 1, old, flags);
    assert_eq!(m.direct_read(A, 4), None);
    assert_eq!(m.direct_write(A, 4, 0), None);
}

#[test]
fn a_direct_store_never_skips_a_watch_bump() {
    let mut m = Mem::new();
    for block in 0..3 {
        fill(&mut m, A + block * B);
    }
    assert!(m.direct_write(A, 4, 1).is_some());
    m.watch_sw((A - 0x2800_0000) / 2);
    m.watch_code(A + B, A + B + 4);
    for a in [A, A + B, A - ALIAS, A - ALIAS + B] {
        assert_eq!(m.direct_write(a, 4, 2), None, "{a:#x}");
    }
    let gens = (m.code_gen, m.dec_gen);
    assert!(m.direct_write(A + 2 * B, 4, 3).is_some());
    assert_eq!((m.code_gen, m.dec_gen), gens);
    m.unwatch_code();
    assert!(m.direct_write(A + B, 4, 4).is_some());
}

#[test]
fn the_store_that_completes_a_block_marks_it_dirty_and_changes_no_value() {
    let mut m = Mem::new();
    m.mark_whole_blocks(true);
    let image: Vec<u8> = (0..B).map(|k| (k * 7) as u8).collect();
    m.load(A, &image);
    m.reset();
    assert!(!m.dirty(A));
    assert_eq!(m.direct_write(A, 4, 0), None);
    m.write_byte(A + 10, 0xee);
    for k in 0..B {
        assert!(m.dirty(A + k));
        let want = if k == 10 { 0xee } else { image[k as usize] };
        assert_eq!(m.byte(A + k), want);
    }
    assert_eq!(m.dirty_bytes().len(), BLOCK_SIZE);
    assert!(m.direct_write(A, 4, 0).is_some());
}

#[test]
fn without_whole_blocks_a_store_marks_only_its_own_bytes() {
    let mut m = Mem::new();
    m.load(A, &vec![7; BLOCK_SIZE]);
    m.reset();
    m.write_byte(A + 10, 0xee);
    assert_eq!(m.dirty_bytes(), vec![(A + 10, 0xee)]);
    assert_eq!(m.direct_write(A, 4, 0), None);
    fill(&mut m, A);
    assert!(m.direct_write(A, 4, 0).is_some());
}
