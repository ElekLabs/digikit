use super::*;

/// What the loader leaves at `addr ..`: the entries applied in order to zeroed memory.
fn boot(segs: &[Seg], len: usize, base: u64) -> Vec<u8> {
    let mut mem = vec![0xeeu8; len]; // memory the loader has not touched
    for s in segs {
        match s {
            Seg::Data { dest, payload, bss } => {
                let o = (dest - base) as usize;
                mem[o..o + payload.len()].copy_from_slice(payload);
                let b = o + payload.len();
                mem[b..b + *bss as usize].fill(0);
            }
            Seg::Fill { dest, row, bytes } => {
                let o = (dest - base) as usize;
                let (row, bytes) = (*row as usize, *bytes as usize);
                let tail = &mut mem[o - row..o + bytes];
                fill_in_place(tail, row, bytes);
            }
        }
    }
    mem
}

fn image(stock: usize, rows: &[[u8; 8]]) -> Vec<u8> {
    let mut v: Vec<u8> = (0..stock).map(|i| i as u8 ^ 0x5a).collect();
    for r in rows {
        v.extend_from_slice(r);
    }
    v
}

#[test]
fn a_long_run_is_one_row_and_a_fill() {
    let free = [1, 2, 3, 4, 5, 6, 7, 8];
    let real = [9, 9, 9, 9, 0, 0, 0, 1];
    let mut rows = vec![real];
    rows.extend([free; 20]);
    rows.push(real);
    let img = image(16, &rows);
    let segs = split(0x1000, &img, 16, 8);
    assert!(segs.iter().any(|s| matches!(
        s,
        Seg::Fill {
            row: 8,
            bytes: 152,
            ..
        }
    )));
    let stored: usize = segs
        .iter()
        .map(|s| {
            if let Seg::Data { payload, .. } = s {
                payload.len()
            } else {
                0
            }
        })
        .sum();
    assert_eq!(stored, img.len() - 152);
    assert_eq!(boot(&segs, img.len(), 0x1000), img);
}

#[test]
fn a_short_run_stays_whole() {
    let rows = [[7u8; 8]; 3];
    let img = image(8, &rows);
    let segs = split(0x2000, &img, 8, 8);
    assert_eq!(segs.len(), 1);
    assert!(matches!(&segs[0], Seg::Data { payload, bss: 0, .. } if *payload == img));
}

#[test]
fn rows_off_the_word_grid_stay_whole() {
    let img = vec![5u8; 1000];
    assert_eq!(split(0x2000, &img, 0, 6).len(), 1);
    assert_eq!(split(0x2002, &img, 0, 8).len(), 1);
}

#[test]
fn two_runs_each_get_a_hole_and_the_tail_survives() {
    let a = [1u8; 8];
    let b = [2u8; 8];
    let c = [3u8; 8];
    let mut rows = vec![];
    rows.extend([a; 12]);
    rows.extend([b; 12]);
    rows.push(c);
    let img = image(0, &rows);
    let segs = split(0x4000, &img, 0, 8);
    assert_eq!(
        segs.iter()
            .filter(|s| matches!(s, Seg::Fill { .. }))
            .count(),
        2
    );
    assert_eq!(boot(&segs, img.len(), 0x4000), img);
}

#[test]
fn encode_is_the_chain_the_loader_reads() {
    let mut out = vec![];
    Seg::Fill {
        dest: 0x10,
        row: 8,
        bytes: 16,
    }
    .encode(&mut out);
    assert_eq!(
        out,
        [
            0xff, 0xff, 0xff, 0xfe, 0, 0, 0, 0x10, 0, 0, 0, 8, 0, 0, 0, 16
        ]
    );
    let mut out = vec![];
    Seg::data(0x20, vec![1, 2, 3, 4], 8).encode(&mut out);
    assert_eq!(out, [0, 0, 0, 4, 0, 0, 0, 0x20, 0, 0, 0, 8, 1, 2, 3, 4]);
}
