//! The ColdFire end of the DSP's link port 0: one frame (a tag word and 4 KiB), every wait bounded.
//!
//! It does what the stock sender `0x400cfb0e` does between its mutex and its timer wait (finding 92): for each word, write 0x0080 to the
//! command half, poll bit 0 of the status half, then write the bytes of the word as it lies in memory in the order b3 b2 b1 b0, each byte
//! as two halves (`byte << 8 | 0x80`, then `byte << 8`). No stock mutex or timer wait (the acknowledgement replaces it), and a poll that
//! does not end gives the frame up, so no task hangs on the port.

/// Readiness reads per word before the frame is given up.
const POLLS: u32 = 8192;

/// The two port halves.
pub trait Lp0Port {
    fn command(&mut self, value: u16);
    fn status(&mut self) -> u16;
    fn data(&mut self, value: u16);
}

/// One word given as its bytes in memory order; `false` when the port was not ready in time.
fn send_word(port: &mut impl Lp0Port, word: [u8; 4]) -> bool {
    port.command(0x80);
    let mut polls = 0;
    while port.status() & 1 == 0 {
        polls += 1;
        if polls >= POLLS {
            return false;
        }
    }
    for byte in word.into_iter().rev() {
        port.data(u16::from(byte) << 8 | 0x80);
        port.data(u16::from(byte) << 8);
    }
    true
}

/// `tag` and the page to the DSP; `false` when the frame was given up (the acknowledgement then times out).
pub fn send_frame(port: &mut impl Lp0Port, tag: u32, page: &[u8]) -> bool {
    // in the ColdFire's memory a word is most significant byte first; the DSP gets its least significant byte first
    send_word(port, tag.to_be_bytes())
        && page
            .chunks_exact(4)
            .all(|w| send_word(port, [w[0], w[1], w[2], w[3]]))
}

#[cfg(test)]
mod tests;
