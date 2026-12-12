//! `TailBuild`: the tail of a hook site, built from the live firmware by a [`TailRecipe`] (docs/plans/site-relay.md, "Tail recipe").
//!
//! The port file holds no firmware bytes: a relay site's tail is a recipe of offsets and addresses, and the runtime writes the bytes into the pool entry at claim, after the stock check of
//! the live site. This is the only code that interprets the three steps (`Copy`, `JsrAbs`, `JmpAbs`); it knows no instruction. `patchkit` (`Relocator`) decided the steps.
//!
//! A plain tail site (kind tail or stock, not relay) has no recipe in the file: its tail is the displaced bytes as they are and `jmp.l` behind the site, which is the recipe
//! `[Copy { 0, len }]` ([`TailBuild::plain`]), so one builder writes both.

use crate::package::loader::cf_code::JMP_L;
use dkheader::{TailRecipe, TailStep};
use dkrt_sdk::{E_FORMAT, E_RANGE};

/// `jsr abs.l`.
const JSR_L: u16 = 0x4eb9;

/// The builder of one site's tail.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TailBuild {
    recipe: TailRecipe,
}

impl TailBuild {
    /// The builder of `recipe`, the `TAILS` item of a relay site.
    pub fn new(recipe: TailRecipe) -> TailBuild {
        TailBuild { recipe }
    }

    /// The builder of a plain tail site of `len` displaced bytes (1 to 255): a copy of them and `jmp.l` behind the site. `None` for a length that is not.
    pub fn plain(len: u8) -> Option<TailBuild> {
        TailRecipe::new(&[TailStep::Copy { offset: 0, len }], 0)
            .ok()
            .map(TailBuild::new)
    }

    /// The offset in the built tail where a `Consumed` action resumes.
    pub fn resume(&self) -> u32 {
        u32::from(self.recipe.resume())
    }

    /// The bytes the tail takes.
    pub fn len(&self) -> usize {
        self.recipe.built_len()
    }

    /// Build the tail into `out` and return its length. `site` is the live displaced bytes of the site and `ret` the first address behind them (what the jump back goes to).
    /// `E_FORMAT` when a copy reads past `site`, `E_RANGE` when the tail does not fit `out`; nothing is written then.
    pub fn build(&self, site: &[u8], ret: u32, out: &mut [u8]) -> Result<usize, i32> {
        if self.recipe.reads() > site.len() {
            return Err(E_FORMAT);
        }
        if self.len() > out.len() {
            return Err(E_RANGE);
        }
        let mut w = Writer { out, at: 0 };
        for step in self.recipe.steps() {
            match *step {
                TailStep::Copy { offset, len } => {
                    let from = usize::from(offset);
                    w.put(&site[from..from + usize::from(len)]);
                }
                TailStep::JsrAbs(t) => w.jump(JSR_L, t),
                TailStep::JmpAbs(t) => w.jump(JMP_L, t),
            }
        }
        if self.recipe.falls_through() {
            w.jump(JMP_L, ret);
        }
        Ok(w.at)
    }
}

/// The output being filled: its bytes and how many are written.
struct Writer<'a> {
    out: &'a mut [u8],
    at: usize,
}

impl Writer<'_> {
    fn put(&mut self, bytes: &[u8]) {
        self.out[self.at..self.at + bytes.len()].copy_from_slice(bytes);
        self.at += bytes.len();
    }

    fn jump(&mut self, op: u16, target: u32) {
        self.put(&op.to_be_bytes());
        self.put(&target.to_be_bytes());
    }
}

#[cfg(test)]
mod tests;
