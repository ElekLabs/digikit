//! The memory of one run: its lists and random generators.
//! A list is `[len, cap, items...]`; its handle is the index of `len`. A generator is one word.
//! The previous pass is the list at handle 0, then the trigs. A script cannot change them.

use crate::error::Error;
use crate::inputs::Mask;
use crate::isa::{ARENA_WORDS, MASK_BYTES, MAX_LIST};

pub(crate) struct Memory {
    words: [i32; ARENA_WORDS],
    top: usize,
    trigs: usize,
    /// The end of the input lists. No write goes below it.
    inputs_end: usize,
}

fn step(mask: &Mask, s: usize) -> i32 {
    i32::from(mask[(s >> 3) % MASK_BYTES] >> (s & 7) & 1)
}

impl Memory {
    pub(crate) const fn new() -> Memory {
        Memory {
            words: [0; ARENA_WORDS],
            top: 0,
            trigs: 0,
            inputs_end: 0,
        }
    }

    /// Word `i`. Callers check indices; the remainder avoids panic code.
    fn word(&self, i: usize) -> i32 {
        self.words[i % ARENA_WORDS]
    }

    fn set_word(&mut self, i: usize, value: i32) {
        self.words[i % ARENA_WORDS] = value;
    }

    /// Sets `len` words from `from` to zero.
    fn clear(&mut self, from: usize, len: usize) {
        for word in self.words.iter_mut().skip(from).take(len) {
            *word = 0;
        }
    }

    /// Empties the memory and adds the two input lists.
    pub(crate) fn start(
        &mut self,
        length: usize,
        previous: &Mask,
        trigs: &Mask,
    ) -> Result<(), Error> {
        // a forged handle can read spare list space, so clear all words of the last run
        self.clear(0, self.top);
        self.top = 0;
        // `previous` is first: its handle is 0
        self.input_list(length, previous)?;
        self.trigs = self.input_list(length, trigs)?;
        self.inputs_end = self.top;
        Ok(())
    }

    /// A new list of the `length` steps of `mask`.
    fn input_list(&mut self, length: usize, mask: &Mask) -> Result<usize, Error> {
        let h = self.new_list(length as i32, length as i32)? as usize;
        for s in 0..length {
            self.set_word(h + 2 + s, step(mask, s));
        }
        Ok(h)
    }

    /// A new list with the items and the capacity of list `h`.
    pub(crate) fn copy(&mut self, h: i32) -> Result<i32, Error> {
        let (base, len) = self.list(h)?;
        let new = self.new_list(len as i32, self.word(base - 1))?;
        // the new list is above the old one
        for i in 0..len {
            self.set_word(new as usize + 2 + i, self.word(base + i));
        }
        Ok(new)
    }

    pub(crate) fn previous(&self) -> i32 {
        0
    }

    pub(crate) fn trigs(&self) -> i32 {
        self.trigs as i32
    }

    /// A list of `len` zeros that can hold `cap`.
    pub(crate) fn new_list(&mut self, len: i32, cap: i32) -> Result<i32, Error> {
        if cap < 0 || len > cap || cap as usize > MAX_LIST {
            return Err(Error::Index);
        }
        let h = self.top;
        let need = 2 + cap as usize;
        if h + need > ARENA_WORDS {
            return Err(Error::Memory);
        }
        self.set_word(h, len);
        self.set_word(h + 1, cap);
        self.clear(h + 2, len as usize);
        self.top = h + need;
        Ok(h as i32)
    }

    /// The first item and the length of the list `h`. A register can hold any number, so the header is checked.
    fn list(&self, h: i32) -> Result<(usize, usize), Error> {
        let h = usize::try_from(h).map_err(|_| Error::Index)?;
        if h + 2 > self.top {
            return Err(Error::Index);
        }
        let len = self.word(h) as usize;
        let cap = self.word(h + 1) as usize;
        // check `cap` first: a random large value would overflow the sum
        if cap > MAX_LIST || len > cap || h + 2 + cap > self.top {
            return Err(Error::Index);
        }
        Ok((h + 2, len))
    }

    /// Refuses a handle inside the input lists. A forged handle can point between items.
    fn not_an_input(&self, h: i32) -> Result<(), Error> {
        if h >= 0 && (h as usize) < self.inputs_end {
            return Err(Error::ReadOnly);
        }
        Ok(())
    }

    /// The list `h`, when a script can change it.
    fn writable(&self, h: i32) -> Result<(usize, usize), Error> {
        self.not_an_input(h)?;
        self.list(h)
    }

    pub(crate) fn len(&self, h: i32) -> Result<i32, Error> {
        Ok(self.list(h)?.1 as i32)
    }

    pub(crate) fn get(&self, h: i32, i: i32) -> Result<i32, Error> {
        let (base, len) = self.list(h)?;
        if i as usize >= len {
            return Err(Error::Index);
        }
        Ok(self.word(base + i as usize))
    }

    pub(crate) fn set(&mut self, h: i32, i: i32, value: i32) -> Result<(), Error> {
        let (base, len) = self.writable(h)?;
        if i as usize >= len {
            return Err(Error::Index);
        }
        self.set_word(base + i as usize, value);
        Ok(())
    }

    pub(crate) fn push(&mut self, h: i32, value: i32) -> Result<(), Error> {
        let (base, len) = self.writable(h)?;
        if len as i32 >= self.word(base - 1) {
            return Err(Error::Index);
        }
        self.set_word(base + len, value);
        self.set_word(base - 2, len as i32 + 1);
        Ok(())
    }

    /// The mask of the steps below `length` that are not 0 in list `h`.
    pub(crate) fn mask(&self, h: i32, length: usize) -> Result<Mask, Error> {
        let (base, len) = self.list(h)?;
        let mut mask = Mask::default();
        for s in 0..len.min(length) {
            if self.word(base + s) != 0 {
                mask[(s >> 3) % MASK_BYTES] |= 1 << (s & 7);
            }
        }
        Ok(mask)
    }

    /// A new list as long as `among`. Sets the `count` items of `among` with the highest scores.
    /// Equal scores: the lower index wins. `scores` is at least as long as `among`.
    pub(crate) fn highest(&mut self, scores: i32, among: i32, count: i32) -> Result<i32, Error> {
        let (score_at, scored) = self.list(scores)?;
        let (among_at, length) = self.list(among)?;
        if scored < length {
            return Err(Error::Index);
        }
        let out = self.new_list(length as i32, length as i32)?;
        let keep = usize::try_from(count).unwrap_or(0).min(length);
        // the best indices so far, best first; a later item goes after equal or higher scores
        let mut best = [0u8; MAX_LIST];
        let mut kept = 0;
        for i in 0..length {
            if self.word(among_at + i) == 0 {
                continue;
            }
            let score = self.word(score_at + i);
            let so_far = best.get(..kept).unwrap_or_default();
            let at = so_far.partition_point(|&b| self.word(score_at + usize::from(b)) >= score);
            if at == keep {
                continue;
            }
            kept = (kept + 1).min(keep);
            for p in (at + 1..kept).rev() {
                best[p % MAX_LIST] = best[(p - 1) % MAX_LIST];
            }
            best[at % MAX_LIST] = i as u8;
        }
        for &b in best.iter().take(kept) {
            self.set_word(out as usize + 2 + usize::from(b), 1);
        }
        Ok(out)
    }

    pub(crate) fn new_random(&mut self, seed: i32) -> Result<i32, Error> {
        if self.top >= ARENA_WORDS {
            return Err(Error::Memory);
        }
        self.set_word(self.top, lcg((seed as u32).wrapping_add(12345)) as i32);
        self.top += 1;
        Ok(self.top as i32 - 1)
    }

    /// The next number of generator `h`, from 0 to `n - 1`.
    pub(crate) fn random(&mut self, h: i32, n: i32) -> Result<i32, Error> {
        self.not_an_input(h)?;
        let h = usize::try_from(h).map_err(|_| Error::Index)?;
        if h >= self.top {
            return Err(Error::Index);
        }
        if n <= 0 {
            return Err(Error::DivideByZero);
        }
        let state = lcg(self.word(h) as u32);
        self.set_word(h, state as i32);
        Ok(((state >> 8) % n as u32) as i32)
    }
}

fn lcg(s: u32) -> u32 {
    s.wrapping_mul(1103515245).wrapping_add(12345) & 0x7fff_ffff
}
