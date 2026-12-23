//! The identity of an effect: what its values belong to.
use super::kit_words::Words;
use super::part_bytes::Entry;
use crate::image::WORDS;

/// Whether an effect with `nknob` knobs has word `j`: its knobs and MIX (the last word). The one rule of which words exist; `Knobs` and the values both use it.
pub(crate) const fn has_word(nknob: usize, j: usize) -> bool {
    j == WORDS - 1 || j < nknob
}

/// An effect as the values know it: the full 32-bit FNV-1a of `<module id>:<effect id>`, its number of knobs and the defaults of its words. Values belong to the key, never to the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Identity {
    pub(crate) key: u32,
    pub(crate) nknob: u8,
    pub(crate) defaults: Words,
}

impl Identity {
    /// Word `w` exists in this effect.
    pub(crate) fn has(&self, w: usize) -> bool {
        has_word(usize::from(self.nknob), w)
    }

    /// The words of this effect, one bit each.
    pub(crate) fn words(&self) -> u8 {
        (0..WORDS)
            .filter(|w| self.has(*w))
            .fold(0, |m, w| m | 1 << w)
    }

    /// The defaults in force: the entry's for the words it knows (a project keeps the defaults it was saved with), else this effect's own.
    pub(crate) fn defaults_over(&self, entry: Option<&Entry>) -> Words {
        let mut d = self.defaults;
        if let Some(e) = entry {
            let saved = e.defaults();
            for (w, v) in d.iter_mut().enumerate() {
                if e.known() & (1 << w) != 0 {
                    *v = saved[w];
                }
            }
        }
        d
    }
}

/// The key of an effect in the part: the full 32-bit FNV-1a of `<module id>:<effect id>`, the effect id in decimal. Two effects of one module have two keys, and the same effect of the same
/// module has one key in every project and every row.
pub(crate) fn key_of(module: &[u8], effect: u32) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    let mut feed = |b: u8| h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
    module.iter().for_each(|b| feed(*b));
    feed(b':');
    let mut digits = [0u8; 10];
    let (mut n, mut at) = (effect, digits.len());
    loop {
        at -= 1;
        digits[at] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    digits[at..].iter().for_each(|b| feed(*b));
    h
}

#[cfg(test)]
mod tests {
    use super::key_of;

    #[test]
    fn the_key_is_the_fnv_1a_of_the_module_id_a_colon_and_the_effect_id_in_decimal() {
        // FNV-1a 32 of "a/b:12", computed by hand over the bytes
        let mut h: u32 = 0x811c_9dc5;
        for b in b"a/b:12" {
            h = (h ^ u32::from(*b)).wrapping_mul(0x0100_0193);
        }
        assert_eq!(key_of(b"a/b", 12), h);
        assert_ne!(key_of(b"a/b", 12), key_of(b"a/b", 13));
        assert_ne!(key_of(b"a/b", 0), key_of(b"a/c", 0));
    }
}
