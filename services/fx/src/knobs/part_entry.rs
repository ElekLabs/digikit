//! Writing one effect's entry into the part: the values of a row, as the kits hold them now.
use super::identity::Identity;
use super::kit_words::{KitWords, Words, PROJECT_KITS};
use super::part_bytes::{Entry, PartBytes, HEAD, VERSION};
use super::part_window::{Full, PartWindow, Window};
use crate::image::WORDS;

/// Why the part was not changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// The image cannot take the bytes.
    Full,
    /// The part is malformed or newer than this code: it is kept as it is.
    Foreign,
}

/// The words of one kit as the entry will hold them: what the kits have for the words the effect has, what the old entry has for the words the effect lacks (they keep their saved value).
struct Merge<'a, K> {
    id: &'a Identity,
    row: usize,
    kits: &'a K,
    defaults: Words,
    known: u8,
}

impl<K: KitWords> Merge<'_, K> {
    fn words(&self, kit: usize, old: Option<&Entry>) -> Words {
        let (mask, values) = old.and_then(|e| e.kit(kit)).unwrap_or((0, &[]));
        let mut out = Entry::values(mask, values, &self.defaults);
        for (w, v) in out.iter_mut().enumerate() {
            if self.id.has(w) {
                *v = self.kits.get(kit, self.row, w);
            }
        }
        out
    }

    /// The bits of the known words of `words` that differ from the defaults.
    fn mask(&self, words: &Words) -> u8 {
        let mut m = 0u8;
        for (w, v) in words.iter().enumerate() {
            if self.known & (1 << w) != 0 && *v != self.defaults[w] {
                m |= 1 << w;
            }
        }
        m
    }
}

/// Replace the entry of `id` by the values of kits 0 to 127 in `row`, as the differences from the entry's defaults (the entry's own for the words it knows, else `id`'s). An entry that
/// does not exist is made when a kit differs, or when `placed` (so a module update that changes the defaults does not change a saved project). Words the effect lacks keep their saved
/// values and defaults; words the entry never knew get the effect's. All or nothing: on a refusal the part is as it was. Repeating it gives the same bytes.
///
/// One call asks for the whole entry and fills that one slice, so a refusal can come only before anything changed. When words it holds are not in the effect any more, the old entry stays
/// behind the new one while that is filled, and a second call removes it (which shrinks the part: never refused).
pub(crate) fn fold<W: PartWindow, K: KitWords>(
    win: &mut W,
    id: &Identity,
    row: usize,
    kits: &K,
    placed: bool,
) -> Result<(), Refusal> {
    let (at, old_len, first, merge, n, size) = {
        let part = PartBytes::parse(win.bytes()).map_err(|_| Refusal::Foreign)?;
        let (at, old) = part.find(id.key);
        let merge = Merge {
            id,
            row,
            kits,
            defaults: id.defaults_over(old.as_ref()),
            known: id.words() | old.map_or(0, |e| e.known()),
        };
        let (mut n, mut size) = (0usize, 0usize);
        for kit in 0..PROJECT_KITS {
            let m = merge.mask(&merge.words(kit, old.as_ref()));
            if m != 0 {
                n += 1;
                size += 2 + 2 * m.count_ones() as usize;
            }
        }
        if old.is_none() && n == 0 && !placed {
            return Ok(());
        }
        (
            at,
            old.map_or(0, |e| e.len()),
            part.is_empty(),
            merge,
            n,
            size,
        )
    };
    let version = usize::from(first);
    let total = version + HEAD + size;
    // Words the effect lacks keep their saved values, which are read from the old entry while the new one is written: that entry stays behind the new one until the end (the part
    // needs the room for both).
    let keep = merge.known & !id.words() != 0 && old_len > 0;
    // The one call that can be refused, and the only one that changes anything but the end.
    let Window { new, behind } = win
        .replace(at, if keep { 0 } else { old_len }, total)
        .map_err(|Full| Refusal::Full)?;
    let old = keep.then(|| Entry::parse(behind, 0)).and_then(Result::ok);
    if first {
        new[0] = VERSION;
    }
    let h = &mut new[version..][..HEAD];
    h[..4].copy_from_slice(&id.key.to_be_bytes());
    h[4] = merge.known;
    h[5] = n as u8;
    for (w, d) in merge.defaults.iter().enumerate() {
        h[6 + 2 * w..8 + 2 * w].copy_from_slice(&d.to_be_bytes());
    }
    let mut p = version + HEAD;
    for kit in 0..PROJECT_KITS {
        let words = merge.words(kit, old.as_ref());
        let m = merge.mask(&words);
        if m == 0 {
            continue;
        }
        new[p] = kit as u8;
        new[p + 1] = m;
        p += 2;
        for (_, v) in words.iter().enumerate().filter(|(w, _)| m & (1 << w) != 0) {
            new[p..p + 2].copy_from_slice(&v.to_be_bytes());
            p += 2;
        }
    }
    if keep {
        // the old entry goes: a replacement that does not grow the part is never refused; were it refused, the part would hold the key twice, which a read refuses as foreign
        win.replace(at + total, old_len, 0)
            .map_err(|Full| Refusal::Foreign)?;
    }
    Ok(())
}
