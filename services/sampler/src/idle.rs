//! Whether an address is in a loop that only waits for an interrupt, told by its code: no task and no firmware address is needed.

/// `bra.s` to itself: the end of the firmware's boot thread.
const BRANCH_TO_SELF: u16 = 0x60fe;
/// `addq.l #1,(xxx).l` and the `bra.s` back to it: the counting idle loop of core/health.
const COUNT_UP: u16 = 0x52b9;
const BACK_TO_COUNT: u16 = 0x60f8;

/// `code` reads the word at an address near `pc`.
#[inline(always)]
pub fn is_idle_loop(pc: u32, code: impl Fn(u32) -> u16) -> bool {
    match code(pc) {
        BRANCH_TO_SELF => true,
        COUNT_UP => code(pc + 6) == BACK_TO_COUNT,
        BACK_TO_COUNT => code(pc - 6) == COUNT_UP,
        _ => false,
    }
}

#[cfg(test)]
mod tests;
