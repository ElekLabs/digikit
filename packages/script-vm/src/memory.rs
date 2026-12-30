//! The arena of one run: the lists and random number generators a script makes. A list is `[len, cap, items...]` and its handle is
//! the index of `len`; a generator is one word and its handle is its index. The previous pass is the list at handle 0 and the
//! programmed trigs follow it; a script cannot change either.

use crate::error::Error;
use crate::inputs::Mask;
use crate::isa::{ARENA_WORDS, MAX_LIST};

pub(crate) struct Memory {
    words: [i32; ARENA_WORDS],
    top: usize,
    trigs: usize,
    /// Where the input lists end: nothing below may be written.
    inputs_end: usize,
}

fn step(mask: &Mask, s: usize) -> i32 {
    i32::from(mask[s >> 3] >> (s & 7) & 1)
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

    /// Empties the arena and puts the two input lists in it.
    pub(crate) fn start(
        &mut self,
        length: usize,
        previous: &Mask,
        trigs: &Mask,
    ) -> Result<(), Error> {
        // a forged handle can read a list's spare room: nothing of the run before may be left in what it used
        self.words[..self.top].fill(0);
        self.top = 0;
        for mask in [previous, trigs] {
            let h = self.new_list(length as i32, length as i32)? as usize;
            for s in 0..length {
                self.words[h + 2 + s] = step(mask, s);
            }
            self.trigs = h;
        }
        self.inputs_end = self.top;
        Ok(())
    }

    /// A new list with the items and the capacity of list `h`.
    pub(crate) fn copy(&mut self, h: i32) -> Result<i32, Error> {
        let (base, len) = self.list(h)?;
        let new = self.new_list(len as i32, self.words[base - 1])?;
        self.words.copy_within(base..base + len, new as usize + 2);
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
        self.words[h] = len;
        self.words[h + 1] = cap;
        self.words[h + 2..h + 2 + len as usize].fill(0);
        self.top = h + need;
        Ok(h as i32)
    }

    /// The first item and the length of the list `h`. A register can hold any number, so the header is checked.
    fn list(&self, h: i32) -> Result<(usize, usize), Error> {
        let h = usize::try_from(h).map_err(|_| Error::Index)?;
        if h + 2 > self.top {
            return Err(Error::Index);
        }
        let len = self.words[h] as usize;
        let cap = self.words[h + 1] as usize;
        // `cap` first: an arbitrary word as a capacity would otherwise overflow the sum
        if cap > MAX_LIST || len > cap || h + 2 + cap > self.top {
            return Err(Error::Index);
        }
        Ok((h + 2, len))
    }

    /// Refuses a handle in the input lists. A forged one can point between their items, so the whole range counts, not the two lists.
    fn not_an_input(&self, h: i32) -> Result<(), Error> {
        if h >= 0 && (h as usize) < self.inputs_end {
            return Err(Error::ReadOnly);
        }
        Ok(())
    }

    /// The list `h` if it may be changed.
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
        Ok(self.words[base + i as usize])
    }

    pub(crate) fn set(&mut self, h: i32, i: i32, value: i32) -> Result<(), Error> {
        let (base, len) = self.writable(h)?;
        if i as usize >= len {
            return Err(Error::Index);
        }
        self.words[base + i as usize] = value;
        Ok(())
    }

    pub(crate) fn push(&mut self, h: i32, value: i32) -> Result<(), Error> {
        let (base, len) = self.writable(h)?;
        if len as i32 >= self.words[base - 1] {
            return Err(Error::Index);
        }
        self.words[base + len] = value;
        self.words[base - 2] = len as i32 + 1;
        Ok(())
    }

    /// The mask of the steps below `length` that are not 0 in list `h`.
    pub(crate) fn mask(&self, h: i32, length: usize) -> Result<Mask, Error> {
        let (base, len) = self.list(h)?;
        let mut mask = Mask::default();
        for s in 0..len.min(length) {
            if self.words[base + s] != 0 {
                mask[s >> 3] |= 1 << (s & 7);
            }
        }
        Ok(mask)
    }

    pub(crate) fn new_random(&mut self, seed: i32) -> Result<i32, Error> {
        if self.top >= ARENA_WORDS {
            return Err(Error::Memory);
        }
        self.words[self.top] = lcg((seed as u32).wrapping_add(12345)) as i32;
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
        let state = lcg(self.words[h] as u32);
        self.words[h] = state as i32;
        Ok(((state >> 8) % n as u32) as i32)
    }
}

fn lcg(s: u32) -> u32 {
    s.wrapping_mul(1103515245).wrapping_add(12345) & 0x7fff_ffff
}
