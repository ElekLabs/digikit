//! Writing one effect's entry into the part: the values of a row, as the kits hold them now.
use super::identity::Identity;
use super::kit_words::{KitWords, Words, PROJECT_KITS};
use super::part_bytes::{PartBytes, HEAD, VERSION};
use super::part_window::{Full, PartWindow};
use crate::image::WORDS;

/// Why the part was not changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// The image cannot take the bytes.
    Full,
    /// The part is malformed or newer than this code: it is kept as it is.
    Foreign,
}

/// The bits of the words of `kit` in `row` that differ from `defaults`.
fn mask_of<K: KitWords>(kits: &K, kit: usize, row: usize, defaults: &Words) -> u8 {
    let mut m = 0u8;
    for (w, d) in defaults.iter().enumerate() {
        if kits.get(kit, row, w) != *d {
            m |= 1 << w;
        }
    }
    m
}

/// Replace the entry of `id` by the values of kits 0 to 127 in `row`, as the differences from the entry's defaults (the entry's own when it exists, else `id`'s). An entry that does not
/// exist is made only when a kit differs. All or nothing: on a refusal the part is as it was. Repeating it gives the same bytes.
pub(crate) fn fold<W: PartWindow, K: KitWords>(
    win: &mut W,
    id: &Identity,
    row: usize,
    kits: &K,
) -> Result<(), Refusal> {
    let (at, remove, defaults, first) = {
        let part = PartBytes::parse(win.bytes()).map_err(|_| Refusal::Foreign)?;
        match part.find(id.key) {
            (at, Some(e)) => (at, e.len(), e.defaults(), false),
            (at, None) => (at, 0, id.defaults, part.is_empty()),
        }
    };
    let (mut n, mut size) = (0usize, 0usize);
    for kit in 0..PROJECT_KITS {
        let m = mask_of(kits, kit, row, &defaults);
        if m != 0 {
            n += 1;
            size += 2 + 2 * m.count_ones() as usize;
        }
    }
    if remove == 0 && n == 0 {
        return Ok(());
    }
    let w = win
        .replace(at, remove, usize::from(first) + HEAD + size)
        .map_err(|Full| Refusal::Full)?;
    let mut out = w.iter_mut();
    let mut put = |b: u8| {
        if let Some(x) = out.next() {
            *x = b;
        }
    };
    if first {
        put(VERSION);
    }
    id.key.to_be_bytes().into_iter().for_each(&mut put);
    put(n as u8);
    for d in defaults {
        d.to_be_bytes().into_iter().for_each(&mut put);
    }
    for kit in 0..PROJECT_KITS {
        let m = mask_of(kits, kit, row, &defaults);
        if m != 0 {
            put(kit as u8);
            put(m);
            for word in 0..WORDS {
                if m & (1 << word) != 0 {
                    kits.get(kit, row, word)
                        .to_be_bytes()
                        .into_iter()
                        .for_each(&mut put);
                }
            }
        }
    }
    Ok(())
}
