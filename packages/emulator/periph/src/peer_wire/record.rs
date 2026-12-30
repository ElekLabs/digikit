//! One mailbox exchange of the real receiver, in a text line that holds only our own protocol words (no firmware bytes).
//!
//! The recorder watches a real peer CPU's mailbox around each slice of the peer's run: a request pending before the slice and answered after
//! it is one [`Exchange`]. `tests/peer_wire_replay.rs` feeds the commands of a recording to a [`PeerWireModel`](super::PeerWireModel) and compares each
//! answer with the recorded one.

use super::layout::*;
use super::voice::HEADER_HALVES;

/// A command as MAIN posted it, and what the receiver answered.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Exchange {
    pub command: u32,
    pub bank: u32,
    pub generation: u32,
    pub offset: u32,
    pub count: u32,
    /// The `pcm` words the answer depends on (`Recorder::kept_pcm`; trailing zero words dropped).
    pub pcm_in: Vec<u32>,
    pub result: i32,
    /// `generation` after the answer (the token of a reserve, the free run of POOL_FREE).
    pub generation_out: u32,
    pub voice_types: u32,
    /// The `pcm` words after the answer, kept for STATS only (the block the receiver copies in).
    pub pcm_out: Vec<u32>,
}

fn pcm_words(w: &dyn WireWindow) -> Vec<u32> {
    let mut words: Vec<u32> = (0..word::PCM_WORDS)
        .map(|i| w.word(word::PCM + i))
        .collect();
    while words.last() == Some(&0) {
        words.pop();
    }
    words
}

fn list(words: &[u32]) -> String {
    words
        .iter()
        .map(|w| format!("{w:x}"))
        .collect::<Vec<_>>()
        .join(",")
}

fn parse_list(text: &str) -> Result<Vec<u32>, String> {
    text.split(',')
        .filter(|s| !s.is_empty())
        .map(|s| u32::from_str_radix(s, 16).map_err(|e| format!("{s}: {e}")))
        .collect()
}

impl Exchange {
    /// `command bank generation offset count result generation_out voice_types | pcm_in | pcm_out` (decimal numbers, hex word lists).
    pub fn to_line(&self) -> String {
        format!(
            "{} {} {} {} {} {} {} {} | {} | {}",
            self.command,
            self.bank,
            self.generation,
            self.offset,
            self.count,
            self.result,
            self.generation_out,
            self.voice_types,
            list(&self.pcm_in),
            list(&self.pcm_out)
        )
    }

    pub fn parse(line: &str) -> Result<Self, String> {
        let parts: Vec<&str> = line.split('|').map(str::trim).collect();
        let [head, pcm_in, pcm_out] = parts[..] else {
            return Err(format!("not an exchange line: {line}"));
        };
        let n: Vec<&str> = head.split_whitespace().collect();
        if n.len() != 8 {
            return Err(format!("an exchange has 8 numbers: {line}"));
        }
        let u = |i: usize| n[i].parse::<u32>().map_err(|e| format!("{}: {e}", n[i]));
        Ok(Self {
            command: u(0)?,
            bank: u(1)?,
            generation: u(2)?,
            offset: u(3)?,
            count: u(4)?,
            result: n[5].parse::<i32>().map_err(|e| format!("{}: {e}", n[5]))?,
            generation_out: u(6)?,
            voice_types: u(7)?,
            pcm_in: parse_list(pcm_in)?,
            pcm_out: parse_list(pcm_out)?,
        })
    }
}

/// Pairs a request pending before a slice with its answer after it.
#[derive(Default)]
pub struct Recorder {
    pending: Option<Exchange>,
    request: u32,
}

impl Recorder {
    /// The `pcm` words a command's answer depends on: the header of a staged voice (its code and a pool write's samples are not kept: the
    /// receiver keeps no more of them than the model) and the range words of an install.
    fn kept_pcm(w: &dyn WireWindow) -> Vec<u32> {
        let mut words = pcm_words(w);
        let (command, offset) = (w.word(word::COMMAND), w.word(word::OFFSET) as usize);
        if command == Command::VoiceInstall as u32 {
            words.truncate(VOICE_RANGES);
        } else if command == Command::VoiceWrite as u32 && offset < HEADER_HALVES {
            words.truncate((HEADER_HALVES - offset).div_ceil(2));
        } else {
            words.clear();
        }
        words
    }

    /// Before the peer runs: the request MAIN has posted and the peer has not answered, if any.
    pub fn before(&mut self, w: &dyn WireWindow) {
        self.pending = (w.word(word::REQUEST) != w.word(word::RESPONSE)).then(|| Exchange {
            command: w.word(word::COMMAND),
            bank: w.word(word::BANK),
            generation: w.word(word::GENERATION),
            offset: w.word(word::OFFSET),
            count: w.word(word::COUNT),
            pcm_in: Self::kept_pcm(w),
            ..Exchange::default()
        });
        self.request = w.word(word::REQUEST);
    }

    /// After the peer ran: the exchange, when the peer answered the request seen before.
    pub fn after(&mut self, w: &dyn WireWindow) -> Option<Exchange> {
        if w.word(word::RESPONSE) != self.request {
            return None;
        }
        let mut e = self.pending.take()?;
        e.result = w.word(word::RESULT) as i32;
        e.generation_out = w.word(word::GENERATION);
        e.voice_types = w.word(word::VOICE_TYPES);
        if e.command == Command::Stats as u32 {
            e.pcm_out = pcm_words(w);
        }
        Some(e)
    }
}
