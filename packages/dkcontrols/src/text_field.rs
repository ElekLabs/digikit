use crate::char_set::{char_step, BLANK};
use crate::{checked_chords, Chord, Control, ControlEvent, EventFlags, TextAction};

/// The name editor (stock NameView, finding 202 section 4, **[V]** unless marked): `N` is the maximum length. Owns the bytes (Latin-1 codes of
/// [`CHAR_SET_A`](crate::CHAR_SET_A)), the length and the cursor.
///
/// - UP +1 and DOWN -1 on the character at the cursor, on any down (repeats too), wrapping at both ends. LEFT/RIGHT move the cursor, clamped to `0 ..= min(len, N-1)`.
/// - YES tap: trim trailing blanks and finish; `call_done` only when non-empty or `allow_empty`. FUNC + YES tap inserts a blank. NO tap cancels. FUNC + NO on any down
///   deletes the character at the cursor.
/// - SETTINGS tap (FUNC clear): a random name from a caller-supplied seed ([`random_name`](TextField::random_name)); the stock generator is a switch over 8 word
///   strings **[O]**, so the words here are ours.
/// - FUNC down: open the character picker.
///
/// Inserting and deleting shift the text and keep the length within `N`; the stock shift details are **[O]**.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextField<const N: usize> {
    text: [u8; N],
    len: usize,
    cursor: usize,
    allow_empty: bool,
}

impl<const N: usize> TextField<N> {
    /// The chords this behaviour acts on (the contract of design-system.md section 15; a test walks the key space against it).
    pub const CHORDS: &'static [Chord] = checked_chords(&[
        Chord::new(Control::Up, 0, 0),
        Chord::new(Control::Down, 0, 0),
        Chord::new(Control::Left, 0, 0),
        Chord::new(Control::Right, 0, 0),
        Chord::new(Control::Yes, 0, 0),
        Chord::new(Control::No, 0, 0),
        Chord::new(Control::Settings, 0, EventFlags::FUNC),
        Chord::new(Control::Func, 0, 0),
    ]);

    const NONEMPTY: () = assert!(N > 0, "a text field needs room for one character");

    /// A field holding `initial` (cut to `N`), cursor at 0.
    pub fn new(initial: &[u8], allow_empty: bool) -> TextField<N> {
        let () = Self::NONEMPTY;
        let mut text = [BLANK; N];
        let len = initial.len().min(N);
        text[..len].copy_from_slice(&initial[..len]);
        TextField {
            text,
            len,
            cursor: 0,
            allow_empty,
        }
    }

    /// The text so far, `len` bytes.
    pub fn text(&self) -> &[u8] {
        &self.text[..self.len]
    }

    pub const fn cursor(&self) -> usize {
        self.cursor
    }

    fn max_cursor(&self) -> usize {
        self.len.min(N.saturating_sub(1))
    }

    fn trim(&mut self) {
        while self.len > 0 && self.text[self.len - 1] == BLANK {
            self.len -= 1;
        }
    }

    /// Replace the text by a random name: 4 to 8 letters (never more than `N`) alternating consonant and vowel, derived from `seed` alone.
    pub fn random_name(&mut self, seed: u32) {
        const CONSONANTS: &[u8; 16] = b"BDFGKLMNPRSTVXZH";
        const VOWELS: &[u8; 8] = b"AEIOUYAE";
        let mut state = seed | 1;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state
        };
        let len = (4 + next() as usize % 5).min(N);
        self.text = [BLANK; N];
        for i in 0..len {
            let r = next() as usize;
            self.text[i] = if i % 2 == 0 {
                CONSONANTS[r % CONSONANTS.len()]
            } else {
                VOWELS[r % VOWELS.len()]
            };
        }
        self.len = len;
        self.cursor = self.cursor.min(self.max_cursor());
    }

    /// Apply one event; `seed` feeds the random name of SETTINGS.
    pub fn handle(&mut self, event: &ControlEvent, seed: u32) -> TextAction {
        let func = event.func();
        // if-chains, not a `match`: a match on a control becomes a PC-relative jump table, which is not ColdFire code
        let control = event.control();
        if matches!(control, Control::Up | Control::Down) && event.down() {
            let delta = if control == Control::Up { 1 } else { -1 };
            self.text[self.cursor] = char_step(self.text[self.cursor], delta);
            self.len = self.len.max(self.cursor + 1);
            TextAction::Edited
        } else if control == Control::Left && event.down() {
            self.cursor = self.cursor.saturating_sub(1);
            TextAction::Edited
        } else if control == Control::Right && event.down() {
            self.cursor = (self.cursor + 1).min(self.max_cursor());
            TextAction::Edited
        // the press of a key that acts on its release is taken too (the contract of `Chord`)
        } else if control == Control::Yes && event.down() {
            TextAction::Ignored
        } else if control == Control::Yes && event.tap() && func {
            self.text.copy_within(self.cursor..N - 1, self.cursor + 1);
            self.text[self.cursor] = BLANK;
            self.len = (self.len + 1).min(N);
            TextAction::Edited
        } else if control == Control::Yes && event.tap() {
            self.trim();
            TextAction::Finished {
                call_done: self.len > 0 || self.allow_empty,
            }
        } else if control == Control::No && event.down() && func {
            if self.cursor < self.len {
                self.text.copy_within(self.cursor + 1..N, self.cursor);
                self.text[N - 1] = BLANK;
                self.len -= 1;
                self.cursor = self.cursor.min(self.max_cursor());
            }
            TextAction::Edited
        } else if control == Control::No && event.down() {
            TextAction::Ignored
        } else if control == Control::No && event.tap() && !func {
            TextAction::Cancelled
        } else if control == Control::Settings && event.down() && !func {
            TextAction::Ignored
        } else if control == Control::Settings && event.tap() && !func {
            self.random_name(seed);
            TextAction::Edited
        } else if control == Control::Func && event.first_press() {
            TextAction::OpenPicker
        // the repeats and the release of a key taken on its press are consumed with it
        } else if matches!(
            control,
            Control::Up
                | Control::Down
                | Control::Left
                | Control::Right
                | Control::Yes
                | Control::No
                | Control::Func
        ) || control == Control::Settings && !func
        {
            TextAction::Ignored
        } else {
            TextAction::Unhandled
        }
    }
}

#[cfg(test)]
mod tests;
