//! The text of a [`TailRecipe`] in a port file (`ports/*.toml`, `tail = [...]` and `resume = N` of a relay `[[hook]]`).
//!
//! One string per step: `copy <offset> <len>`, `jsr <address>` or `jmp <address>`: offsets and addresses, never firmware bytes (docs/PATCHING.md, "What is never stored in the repository").

use crate::error::*;
use dkheader::{TailRecipe, TailStep};

/// The strings of the steps of `r`: `["jsr 0x400d6982", "jmp 0x400d821e"]`.
pub fn steps_text(r: &TailRecipe) -> Vec<String> {
    r.steps()
        .iter()
        .map(|s| match *s {
            TailStep::Copy { offset, len } => format!("copy {offset} {len}"),
            TailStep::JsrAbs(t) => format!("jsr {t:#010x}"),
            TailStep::JmpAbs(t) => format!("jmp {t:#010x}"),
        })
        .collect()
}

/// The recipe of `steps` (the strings of [`steps_text`]) that resumes at byte `resume`.
pub fn recipe_of_text(steps: &[String], resume: u16) -> Result<TailRecipe> {
    let one = |s: &String| -> Result<TailStep> {
        let w: Vec<&str> = s.split_whitespace().collect();
        let num = |t: &str| -> Result<u64> {
            let (digits, radix) = t.strip_prefix("0x").map_or((t, 10), |h| (h, 16));
            u64::from_str_radix(digits, radix)
                .map_err(|_| err!("tail step {s:?}: {t:?} is not a number"))
        };
        match w.as_slice() {
            ["copy", o, n] => Ok(TailStep::Copy {
                offset: u8::try_from(num(o)?)
                    .map_err(|_| err!("tail step {s:?}: offset above 255"))?,
                len: u8::try_from(num(n)?)
                    .map_err(|_| err!("tail step {s:?}: length above 255"))?,
            }),
            ["jsr", t] | ["jmp", t] => {
                let t = u32::try_from(num(t)?)
                    .map_err(|_| err!("tail step {s:?}: not a 32-bit address"))?;
                Ok(if w[0] == "jsr" {
                    TailStep::JsrAbs(t)
                } else {
                    TailStep::JmpAbs(t)
                })
            }
            _ => Err(err!(
                "tail step {s:?} is not `copy <offset> <len>`, `jsr <address>` or `jmp <address>`"
            )),
        }
    };
    let steps = steps.iter().map(one).collect::<Result<Vec<_>>>()?;
    TailRecipe::new(&steps, resume)
        .map_err(|_| err!("the tail recipe has {} step(s) and resumes at {resume}: it is empty, too long, or does not fit a pool entry", steps.len()))
}

#[cfg(test)]
mod tests;
