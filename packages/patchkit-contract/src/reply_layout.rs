//! `[dsp.reply]` of `sdk/decl`: our words in the DSP's reply record, and their generated forms. The words are the least significant bytes of the
//! 24-bit samples of a few channels of the record's rows.

use std::fmt::Write as _;

use serde::Deserialize;

use crate::error::*;

/// The layout of `[dsp.reply]`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReplyLayout {
    header_bytes: u32,
    rows: u32,
    row_bytes: u32,
    sample_bytes: u32,
    first_channel: u32,
    channels: u32,
    marker_slot: u32,
    areas: Vec<Area>,
    before: Before,
}

/// One owner's run of words.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Area {
    name: String,
    words: u32,
}

/// Where a core from before this layout reads the diagnostic words.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    first_row: u32,
    row_offsets: [u32; 2],
}

/// An area with its place.
struct Placed {
    name: String,
    at: u32,
    words: u32,
}

impl ReplyLayout {
    fn words_per_row(&self) -> u32 {
        self.channels / 4
    }

    /// The record byte of the most significant byte of the first channel that is ours.
    fn first_sample(&self) -> u32 {
        self.header_bytes + self.first_channel * self.sample_bytes
    }

    /// The record byte of the lowest byte of word 0.
    fn first_byte(&self) -> u32 {
        self.first_sample() + self.sample_bytes - 1
    }

    /// The areas with their places, after the checks that the DSP writer relies on.
    fn areas(&self) -> Result<Vec<Placed>> {
        // `dk_reply.inc` writes 24-bit samples four at a time from a word-aligned DSP address.
        if self.sample_bytes != 3
            || !self.channels.is_multiple_of(4)
            || !self.first_sample().is_multiple_of(4)
            || !self.row_bytes.is_multiple_of(4)
            || (self.first_channel + self.channels) * self.sample_bytes > self.row_bytes
        {
            return Err(err!(
                "[dsp.reply]: the channels are not word-aligned 24-bit samples of a row"
            ));
        }
        let mut at = 0;
        let mut out = vec![];
        for a in &self.areas {
            out.push(Placed {
                name: a.name.to_uppercase(),
                at,
                words: a.words,
            });
            at += a.words;
        }
        if !at.is_multiple_of(self.words_per_row()) || at > self.rows * self.words_per_row() {
            return Err(err!(
                "[dsp.reply]: {at} words do not fill whole rows of the record"
            ));
        }
        Ok(out)
    }

    /// The word of the slot block that the marker is, checked against the slots `taken` of `[dsp.slots]` and its size `words`.
    pub fn check_marker(&self, taken: usize, words: u32) -> Result<()> {
        if (self.marker_slot as usize) < taken || self.marker_slot >= words {
            return Err(err!(
                "[dsp.reply] marker_slot: not a free word of [dsp.slots]"
            ));
        }
        Ok(())
    }

    /// The byte offset in the record of the first of the three DSP words that hold reply word `w`.
    fn dsp_offset(&self, w: u32) -> u32 {
        let n = self.words_per_row();
        self.first_sample() + self.row_bytes * (w / n) + 12 * (w % n)
    }

    /// The record byte where a core of before reads diagnostic word `j`.
    fn before_byte(&self, j: u32) -> u32 {
        self.header_bytes
            + self.row_bytes * (self.before.first_row + j / 2)
            + self.before.row_offsets[(j % 2) as usize]
    }

    pub fn inc(&self, header: &str) -> Result<String> {
        let areas = self.areas()?;
        let total: u32 = areas.iter().map(|a| a.words).sum();
        let mut s = format!(
            "// {header}\n// [dsp.reply]: our words in the reply record (dk_reply.inc writes them).\n// <AREA>: an owner's first word; <AREA>_BYTE: its byte in an array of all the words. DIAG_OFF_<j>: the byte offset in the record of the first\n// DSP word of diagnostic word j. DIAG_WHOLE_<j>: the record word (byte offset / 4) where a core of before reads it. MARKER: the byte in the slot\n// block that a core with this layout sets.\n#ifndef DK_REPLY_WORDS_INC\n#define DK_REPLY_WORDS_INC\n"
        );
        let mut c = |name: &str, v: u32| {
            let _ = writeln!(s, "#define DK_REPLY_{name} {v}");
        };
        c("BYTES", 4 * total);
        c("ROWS", total / self.words_per_row());
        c("FIRST_OFF", self.dsp_offset(0));
        c("WORD_STEP", 3);
        c(
            "ROW_STEP",
            self.row_bytes / 4 - 3 * (self.words_per_row() - 1),
        );
        c("MARKER", 4 * self.marker_slot);
        for a in &areas {
            c(&a.name, a.at);
            c(&format!("{}_BYTE", a.name), 4 * a.at);
            if a.name == "DIAG" {
                for j in 0..a.words {
                    c(&format!("DIAG_OFF_{j}"), self.dsp_offset(a.at + j));
                    c(&format!("DIAG_WHOLE_{j}"), self.before_byte(j) / 4);
                }
            }
        }
        s.push_str("#endif\n");
        Ok(s)
    }

    pub fn c_header(&self, header: &str) -> Result<String> {
        let mut s = format!(
            "/* {header} */\n/** @file\n * Where the words of digikit are in the DSP's reply record (`[dsp.reply]`). */\n#ifndef DK_PLATFORM_GEN_REPLY_WORDS_H\n#define DK_PLATFORM_GEN_REPLY_WORDS_H\n\n"
        );
        for a in self.areas()? {
            let _ = writeln!(
                s,
                "/** The first word of the `{}` words. */\n#define DK_REPLY_{} {}u",
                a.name.to_lowercase(),
                a.name,
                a.at
            );
        }
        let _ = writeln!(
            s,
            "/** The record byte that holds byte `i` (0 is the lowest) of word `w`. */\n#define DK_REPLY_BYTE(w, i) ({}u + {}u * ((w) / {n}u) + {}u * (4u * ((w) % {n}u) + (i)))",
            self.first_byte(),
            self.row_bytes,
            self.sample_bytes,
            n = self.words_per_row(),
        );
        let [even, odd] = self.before.row_offsets;
        let _ = writeln!(
            s,
            "/** The record byte of diagnostic word `j` on a core of before this layout. */\n#define DK_REPLY_BEFORE_DIAG_BYTE(j) ({}u + {}u * ({}u + (j) / 2u) + (((j) & 1u) ? {odd}u : {even}u))",
            self.header_bytes, self.row_bytes, self.before.first_row,
        );
        s.push_str("\n#endif\n");
        Ok(s)
    }

    /// The names and values that the Rust, TypeScript and Python forms share.
    fn values(&self) -> Result<Vec<(String, u32, String)>> {
        let mut out = vec![
            (
                "FIRST_BYTE".into(),
                self.first_byte(),
                "The record byte of the lowest byte of word 0.".into(),
            ),
            ("ROW_BYTES".into(), self.row_bytes, "Bytes of a row.".into()),
            (
                "SAMPLE_BYTES".into(),
                self.sample_bytes,
                "Bytes of a sample.".into(),
            ),
            (
                "WORDS_PER_ROW".into(),
                self.words_per_row(),
                "Words in a row.".into(),
            ),
            (
                "MARKER_SLOT".into(),
                self.marker_slot,
                "The word of the slot block that a core with this layout sets.".into(),
            ),
        ];
        for a in self.areas()? {
            out.push((
                a.name.clone(),
                a.at,
                format!("The first word of the `{}` words.", a.name.to_lowercase()),
            ));
            out.push((
                format!("{}_WORDS", a.name),
                a.words,
                format!("The number of `{}` words.", a.name.to_lowercase()),
            ));
        }
        Ok(out)
    }

    pub fn rust(&self, header: &str) -> Result<String> {
        let mut s = format!(
            "// {header}\n// [dsp.reply]: our words in the reply record (`crate::reply`).\n\n"
        );
        for (name, v, doc) in self.values()? {
            let _ = writeln!(s, "/// {doc}\npub const {name}: usize = {v};");
        }
        Ok(s)
    }

    pub fn typescript(&self, header: &str) -> Result<String> {
        let mut s =
            format!("// {header}\n// [dsp.reply]: our words in the reply record (reply.ts).\n\n");
        for (name, v, doc) in self.values()? {
            let _ = writeln!(s, "/** {doc} */\nexport const REPLY_{name} = {v};");
        }
        Ok(s)
    }
}
