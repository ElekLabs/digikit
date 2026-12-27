//! Writing one effect's entry into the part: the values of a row, as the kits hold them now.
use super::identity::Identity;
use super::kit_words::{KitWords, Words, PROJECT_KITS};
use super::part_bytes::{Entry, PartBytes, HEAD, VERSION};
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

/// The bits of the words of `row` in kit `kit` that differ from `defaults`, over the words the effect has.
fn mask<K: KitWords>(id: &Identity, defaults: &Words, kits: &K, kit: usize, row: usize) -> u8 {
    (0..WORDS)
        .filter(|w| id.has(*w) && kits.get(kit, row, *w) != defaults[*w])
        .fold(0, |m, w| m | 1 << w)
}

/// Replace the entry of `id` by the values of kits 0 to 127 in `row`, as the differences from the entry's defaults (the entry's own for the words it knows, else `id`'s). An entry that
/// does not exist is made when a kit differs, or when `placed` (so a module update that changes the defaults does not change a saved project). The entry knows the words the effect has now:
/// the values of a word the effect lost are forgotten, and a word it gained starts at the effect's default. All or nothing: on a refusal the part is as it was. Repeating it gives the same
/// bytes. One call to the window changes the part, so a refusal can come only before anything changed.
pub(crate) fn fold<W: PartWindow, K: KitWords>(
    win: &mut W,
    id: &Identity,
    row: usize,
    kits: &K,
    placed: bool,
) -> Result<(), Refusal> {
    write(win, id, row, kits, placed, |old| id.defaults_over(old))
}

/// As `fold`, but the entry's defaults are the values most kits have (each word on its own), so that only a kit that differs takes a line, and the entry is written also when no
/// kit differs: it is what says that the project has values of its own.
pub(crate) fn fold_common<W: PartWindow, K: KitWords>(
    win: &mut W,
    id: &Identity,
    row: usize,
    kits: &K,
) -> Result<(), Refusal> {
    let mut common = [0; WORDS];
    for (w, c) in common.iter_mut().enumerate() {
        let mut of_kits = [0u16; PROJECT_KITS];
        for (kit, v) in of_kits.iter_mut().enumerate() {
            *v = kits.get(kit, row, w);
        }
        let mut most = 0;
        for v in of_kits {
            let n = of_kits.iter().filter(|o| **o == v).count();
            if n > most {
                (most, *c) = (n, v);
            }
        }
    }
    write(win, id, row, kits, true, |_| common)
}

fn write<W: PartWindow, K: KitWords>(
    win: &mut W,
    id: &Identity,
    row: usize,
    kits: &K,
    placed: bool,
    defaults: impl FnOnce(Option<&Entry>) -> Words,
) -> Result<(), Refusal> {
    let part = PartBytes::parse(win.bytes()).map_err(|_| Refusal::Foreign)?;
    let (at, old) = part.find(id.key);
    let defaults = defaults(old.as_ref());
    let (old_len, first) = (old.map_or(0, |e| e.len()), part.is_empty());
    let mut masks = [0u8; PROJECT_KITS];
    let (mut n, mut size) = (0usize, 0usize);
    for (kit, m) in masks.iter_mut().enumerate() {
        *m = mask(id, &defaults, kits, kit, row);
        if *m != 0 {
            n += 1;
            size += 2 + 2 * m.count_ones() as usize;
        }
    }
    if old.is_none() && n == 0 && !placed {
        return Ok(());
    }
    let version = usize::from(first);
    let new = win
        .replace(at, old_len, version + HEAD + size)
        .map_err(|Full| Refusal::Full)?;
    if first {
        new[0] = VERSION;
    }
    let h = &mut new[version..][..HEAD];
    h[..4].copy_from_slice(&id.key.to_be_bytes());
    h[4] = id.words();
    h[5] = n as u8;
    for (w, d) in defaults.iter().enumerate() {
        h[6 + 2 * w..8 + 2 * w].copy_from_slice(&d.to_be_bytes());
    }
    let mut p = version + HEAD;
    for (kit, m) in masks.iter().enumerate().filter(|(_, m)| **m != 0) {
        new[p] = kit as u8;
        new[p + 1] = *m;
        p += 2;
        for w in (0..WORDS).filter(|w| m & (1 << w) != 0) {
            new[p..p + 2].copy_from_slice(&kits.get(kit, row, w).to_be_bytes());
            p += 2;
        }
    }
    Ok(())
}
