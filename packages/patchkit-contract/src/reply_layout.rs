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
    crumb_slot: u32,
    ask: u32,
    state_magic: u32,
    header: Header,
    areas: Vec<Area>,
    before: Before,
}

/// The header words that are ours.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    beat: u32,
    crumb: u32,
    state: u32,
    ack: u32,
}

impl Header {
    fn words(&self) -> [(&'static str, u32); 4] {
        [("BEAT", self.beat), ("CRUMB", self.crumb), ("STATE", self.state), ("ACK", self.ack)]
    }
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
        let n = self.words_per_row();
        if out.iter().any(|a| !a.at.is_multiple_of(n) || !a.words.is_multiple_of(n)) || at > self.rows * n {
            return Err(err!("[dsp.reply]: an owner does not fill whole rows of the record"));
        }
        if self.header.words().iter().any(|(_, w)| 4 * w >= self.header_bytes) {
            return Err(err!("[dsp.reply]: a header word lies outside the header"));
        }
        Ok(out)
    }

    /// The word of the slot block that the breadcrumb targets go into, checked against the slots `taken` of `[dsp.slots]` and its size `words`.
    pub fn check_slot(&self, taken: usize, words: u32) -> Result<()> {
        if (self.crumb_slot as usize) < taken || self.crumb_slot >= words {
            return Err(err!("[dsp.reply] crumb_slot: not a free word of [dsp.slots]"));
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
            "// {header}\n// [dsp.reply]: our words in the reply record (dk_reply.inc). <AREA>_BYTE: an owner's first byte in an array of all the words; <AREA>_OFF:\n// the byte offset in the record of the first DSP word of its first word; <AREA>_ROWS: its rows. HDR_<WORD>: a record word (byte offset / 4) of\n// the header. SLOT: the byte in the slot block that a core with this layout fills.\n#ifndef DK_REPLY_WORDS_INC\n#define DK_REPLY_WORDS_INC\n"
        );
        let mut c = |name: &str, v: u32| {
            let _ = writeln!(s, "#define DK_REPLY_{name} {v}");
        };
        c("BYTES", 4 * total);
        c("WORD_STEP", 3);
        c("ROW_STEP", self.row_bytes / 4 - 3 * (self.words_per_row() - 1));
        c("SLOT", 4 * self.crumb_slot);
        c("ASK", self.ask);
        c("STATE_MAGIC", self.state_magic);
        c("SCRATCH_BYTES", self.scratch_bytes()?);
        for (name, w) in self.header.words() {
            c(&format!("HDR_{name}"), w);
        }
        c("HDR_CRUMB_BYTE", 4 * self.header.crumb);
        for a in &areas {
            c(&format!("{}_BYTE", a.name), 4 * a.at);
            c(&format!("{}_OFF", a.name), self.dsp_offset(a.at));
            c(&format!("{}_ROWS", a.name), a.words / self.words_per_row());
        }
        s.push_str("#endif\n");
        Ok(s)
    }

    /// Bytes of the scratch area that takes what a service file from before this layout writes: up to the last diagnostic word of that layout.
    fn scratch_bytes(&self) -> Result<u32> {
        let diag = self.areas()?.into_iter().find(|a| a.name == "DIAG");
        let diag = diag.ok_or_else(|| err!("[dsp.reply]: no `diag` area"))?;
        Ok((self.before_byte(diag.words - 1) + 4).next_multiple_of(16))
    }

    pub fn c_header(&self, header: &str) -> Result<String> {
        let mut s = format!(
            "/* {header} */\n/** @file\n * Where the words of digikit are in the DSP's reply record (`[dsp.reply]`). */\n#ifndef DK_PLATFORM_GEN_REPLY_WORDS_H\n#define DK_PLATFORM_GEN_REPLY_WORDS_H\n\n"
        );
        let mut c = |doc: String, name: &str, v: String| {
            let _ = writeln!(s, "/** {doc} */\n#define DK_REPLY_{name} {v}");
        };
        for a in self.areas()? {
            c(format!("The first word of the `{}` words of the rows.", a.name.to_lowercase()), &a.name, format!("{}u", a.at));
        }
        for (name, w) in self.header.words() {
            c(format!("The header word `{}`.", name.to_lowercase()), &format!("HDR_{name}"), format!("{w}u"));
        }
        c("The word of the frame tail that asks the DSP for the fault table.".into(), "ASK", format!("{:#010x}u", self.ask));
        c("The low half of the state word when no transfer is acknowledged.".into(), "STATE_MAGIC", format!("{:#06x}u", self.state_magic));
        c(
            "The record byte that holds byte `i` (0 is the lowest) of row word `w`.".into(),
            "BYTE(w, i)",
            format!(
                "({}u + {}u * ((w) / {n}u) + {}u * (4u * ((w) % {n}u) + (i)))",
                self.first_byte(),
                self.row_bytes,
                self.sample_bytes,
                n = self.words_per_row(),
            ),
        );
        let [even, odd] = self.before.row_offsets;
        c(
            "The record byte of diagnostic word `j` on a core of before this layout.".into(),
            "BEFORE_DIAG_BYTE(j)",
            format!(
                "({}u + {}u * ({}u + (j) / 2u) + (((j) & 1u) ? {odd}u : {even}u))",
                self.header_bytes, self.row_bytes, self.before.first_row,
            ),
        );
        s.push_str("\n#endif\n");
        Ok(s)
    }

    /// The names and values that the Rust and TypeScript forms share.
    fn values(&self) -> Result<Vec<(String, u32, String)>> {
        let mut out: Vec<(String, u32, String)> = [
            ("HEADER_BYTES", self.header_bytes, "Bytes of the header."),
            ("ROWS", self.rows, "Rows of a record."),
            ("FIRST_BYTE", self.first_byte(), "The record byte of the lowest byte of row word 0."),
            ("ROW_BYTES", self.row_bytes, "Bytes of a row."),
            ("SAMPLE_BYTES", self.sample_bytes, "Bytes of a sample."),
            ("WORDS_PER_ROW", self.words_per_row(), "Words in a row."),
            ("CRUMB_SLOT", self.crumb_slot, "The word of the slot block that a core with this layout fills."),
            ("ASK", self.ask, "The word of the frame tail that asks for the fault table."),
            ("STATE_MAGIC", self.state_magic, "The low half of the state word outside a transfer."),
        ]
        .map(|(n, v, d)| (n.to_string(), v, d.to_string()))
        .into();
        out.push((
            "SCRATCH_BYTES".into(),
            self.scratch_bytes()?,
            "Bytes of the area a service file from before this layout writes into.".into(),
        ));
        for (name, w) in self.header.words() {
            out.push((format!("HDR_{name}"), w, format!("The header word `{}`.", name.to_lowercase())));
        }
        for a in self.areas()? {
            out.push((a.name.clone(), a.at, format!("The first row word of `{}`.", a.name.to_lowercase())));
            out.push((format!("{}_WORDS", a.name), a.words, format!("The number of `{}` words.", a.name.to_lowercase())));
        }
        Ok(out)
    }

    pub fn rust(&self, header: &str) -> Result<String> {
        let mut s = format!("// {header}\n// [dsp.reply]: our words in the reply record (`crate::reply`).\n\n");
        for (name, v, doc) in self.values()? {
            let ty = if name == "ASK" || name == "STATE_MAGIC" { "u32" } else { "usize" };
            let _ = writeln!(s, "/// {doc}\npub const {name}: {ty} = {v};");
        }
        Ok(s)
    }

    pub fn typescript(&self, header: &str) -> Result<String> {
        let mut s = format!("// {header}\n// [dsp.reply]: our words in the reply record (reply.ts).\n\n");
        for (name, v, doc) in self.values()? {
            let _ = writeln!(s, "/** {doc} */\nexport const REPLY_{name} = {v};");
        }
        Ok(s)
    }

    /// For the Python tools: the record bytes of each row word, and the header words.
    pub fn json(&self) -> Result<String> {
        let mut areas = serde_json::Map::new();
        for a in self.areas()? {
            let bytes: Vec<Vec<u32>> = (a.at..a.at + a.words)
                .map(|w| {
                    let first = self.first_byte() + self.row_bytes * (w / self.words_per_row());
                    (0..4).map(|i| first + self.sample_bytes * (4 * (w % self.words_per_row()) + i)).collect()
                })
                .collect();
            areas.insert(a.name.to_lowercase(), serde_json::json!(bytes));
        }
        let header: serde_json::Map<String, serde_json::Value> = self
            .header
            .words()
            .iter()
            .map(|(n, w)| (n.to_lowercase(), serde_json::json!(w)))
            .collect();
        let all = serde_json::json!({
            "ask": self.ask,
            "state_magic": self.state_magic,
            "header": header,
            "rows": areas,
        });
        Ok(format!("{}\n", serde_json::to_string_pretty(&all).map_err(|e| err!("[dsp.reply]: {e}"))?))
    }
}
