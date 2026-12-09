/// Pixel pitch between page dots (the stock routine's argument, 7 at every caller).
const PITCH: i32 = 7;

/// The page dots of the stock firmware (finding 188 lists its addresses), in bottom-origin bitmap coordinates: nothing for one page or fewer, else a
/// vertical column at x 125..127 from the top: page `i` is at `y = count * 7 / 2 - 7 + 30 - 7 * i`; the current page is a 3x3 square around it, every other page one pixel at
/// x 126. All in color 1.
pub fn dots(current: u32, count: u32, mut rect: impl FnMut(i32, i32, i32, i32, i32)) {
    if count <= 1 {
        return;
    }
    let top = count as i32 * PITCH / 2 - PITCH + 0x1e;
    for page in 0..count {
        let y = top - PITCH * page as i32;
        if page == current {
            rect(0x7d, y - 1, 0x7f, y + 1, 1);
        } else {
            rect(0x7e, y, 0x7e, y, 1);
        }
    }
}

#[cfg(test)]
mod tests;
