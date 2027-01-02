//! The voice rows of the collected machines: their declared ranges and whether a module has one.
use super::*;
use crate::type_numbers::TypeNumbers;
use crate::voices::Voices;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::keys::KeysCopy;

/// The range the voice reads parameter `q` in (raw): the declared one, and for a parameter on the tune slot, which has no knob of its own, the default only, so the voice reads the
/// neutral value and the stock TUNE word, folded into the pitch, is the offset.
fn voice_range(q: &CParam, p: &Profile) -> (i32, i32) {
    if on_tune_slot(q, p) {
        (q.def, q.def)
    } else {
        (q.min, q.max)
    }
}

/// The range of each word of machine `m` as the voice reads it, in word order (a word past the machine's parameters is as wide as the host takes, 0 to 0xffff). The peer-CPU voice host
/// clamps by word, where the voice row of the other devices clamps by knob position (`voice_declared`).
pub fn voice_word_ranges(b: &Collection, p: &Profile, plan: &Plan, m: usize) -> [(i32, i32); 8] {
    let mut ranges = [(0, 0xffff); 8];
    let mut i = 0;
    while i < b.nparam {
        let w = plan.word[i] as usize;
        if plan.file[i] != u8::MAX && plan.machine[i] as usize == m && w < 8 {
            let (lo, hi) = voice_range(&b.params[i], p);
            if lo >= 0 && hi <= 0xffff && lo <= hi {
                ranges[w] = (lo, hi);
            }
        }
        i += 1;
    }
    ranges
}

/// The eight knob ranges and the latch mask of machine `m` for its voice row: knob position j holds `min | max << 16` of the param on it (0: none or out of range);
/// bit w of the mask is the machine's word w.
pub fn voice_declared(b: &Collection, p: &Profile, plan: &Plan, m: usize) -> ([u32; 8], u32) {
    let mut rng = [0u32; 8];
    let mut latched = 0u32;
    let mut i = 0;
    while i < b.nparam {
        if plan.file[i] != u8::MAX && plan.machine[i] as usize == m {
            let q = &b.params[i];
            let j = plan.vpos[i] as usize;
            let (lo, hi) = voice_range(q, p);
            if lo >= 0 && hi <= 0xffff && lo <= hi && j < 8 {
                rng[j] = (lo as u32) | (hi as u32) << 16;
            }
            if q.latched {
                latched |= 1 << plan.word[i];
            }
        }
        i += 1;
    }
    (rng, latched)
}

/// Where the voice reads each of its words, for the voice row: nibble `w` holds the place of word `w`: a knob position (0 to 7), or 8 and up for the words of the
/// sound that no knob holds, whose halfwords the DSP frame keeps in the first gap between knob halfwords; 0xf: the machine has no such word. The adapter reads
/// each parameter from this and from nothing else.
pub fn voice_places(b: &Collection, p: &Profile, plan: &Plan, m: usize) -> u32 {
    let (base, group, _) = p.mirror;
    let mut places = u32::MAX;
    let mut i = 0;
    while i < b.nparam {
        let w = plan.word[i] as usize;
        if plan.file[i] != u8::MAX && plan.machine[i] as usize == m && w < 8 {
            let at = if plan.native[i] != 0 {
                8 + u32::from(plan.native[i]) - base - group
            } else {
                u32::from(plan.vpos[i])
            };
            places = places & !(0xf << (4 * w)) | (at & 0xf) << (4 * w);
        }
        i += 1;
    }
    places
}

/// Does module record `rec` have a voice row for machine `m` of the collection? Its type is the number the sticky assignment gave the machine's key.
pub(super) unsafe fn machines_with_rows<C: CoreApi>(
    core: &C,
    numbers: &TypeNumbers,
    voices: &Voices,
    rec: usize,
    b: &Collection,
    keys: &KeysCopy,
) -> [bool; MAX_M] {
    let mut voice = [false; MAX_M];
    let mut m = 0;
    while m < b.nm {
        let t = numbers.resolve(core, machine_key(keys, &b.machines[m]));
        voice[m] = voices.row_of(rec, t).is_some();
        m += 1;
    }
    voice
}
