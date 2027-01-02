//! The link model against the real receiver: every recorded exchange of a peer CPU run (`*.exch`, one `Exchange::to_line` per line) is posted
//! to a `PeerWireModel` and each answer field is compared. The checked-in recordings hold only our own protocol words (no firmware bytes);
//! recordings of longer runs under `out/peer-wire/` (see docs/findings/ the Syntakt link mode) are replayed too when they exist.

use dkdevice_model::track::{DeviceTracks, Kind};
use periph::peer_wire::{Exchange, Geometry, PeerWireModel, WIRE_WORDS, WireWindow, word};
use std::path::{Path, PathBuf};

struct Window([u32; WIRE_WORDS]);

impl WireWindow for Window {
    fn word(&self, index: usize) -> u32 {
        self.0[index]
    }
    fn set_word(&mut self, index: usize, value: u32) {
        self.0[index] = value;
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// The geometry of devices/syntakt.toml: `[adapter.peer_audio]`, and the digital tracks of `[[track]]`.
fn geometry() -> Geometry {
    let text = std::fs::read_to_string(root().join("devices/syntakt.toml")).unwrap();
    let section = text
        .split("\n[adapter.peer_audio]\n")
        .nth(1)
        .unwrap()
        .split("\n[")
        .next()
        .unwrap();
    let value = |key: &str| -> u32 {
        let line = section
            .lines()
            .find(|l| l.split('=').next().is_some_and(|k| k.trim() == key))
            .unwrap_or_else(|| panic!("{key}"));
        let v = line
            .split('=')
            .nth(1)
            .unwrap()
            .split('#')
            .next()
            .unwrap()
            .trim()
            .replace('_', "");
        v.strip_prefix("0x").map_or_else(
            || v.parse().unwrap(),
            |h| u32::from_str_radix(h, 16).unwrap(),
        )
    };
    Geometry {
        tracks: u32::from(
            DeviceTracks::from_device_toml(&text)
                .unwrap()
                .tracks()
                .count_of(Kind::Digital),
        ),
        voice_types: value("voice_types"),
        voice_stride: value("voice_stride"),
        voice_code_bytes: value("voice_code_bytes"),
        pool_entries: value("pool_entries"),
        heap_bytes: value("heap_bytes"),
    }
}

/// Posts the exchanges of one recording; the mismatches, field by field.
fn replay(lines: &str) -> (usize, Vec<String>) {
    let mut model = PeerWireModel::new(geometry());
    let mut w = Window([0; WIRE_WORDS]);
    model.frame(&mut w).unwrap();
    let (mut n, mut bad) = (0, Vec::new());
    for (at, line) in lines.lines().filter(|l| !l.trim().is_empty()).enumerate() {
        let e = Exchange::parse(line).unwrap_or_else(|m| panic!("line {}: {m}", at + 1));
        for (i, v) in [
            (word::COMMAND, e.command),
            (word::BANK, e.bank),
            (word::GENERATION, e.generation),
            (word::OFFSET, e.offset),
            (word::COUNT, e.count),
        ] {
            w.set_word(i, v);
        }
        for i in 0..word::PCM_WORDS {
            w.set_word(word::PCM + i, e.pcm_in.get(i).copied().unwrap_or(0));
        }
        w.set_word(word::REQUEST, w.word(word::RESPONSE).wrapping_add(1));
        if let Err(error) = model.frame(&mut w) {
            bad.push(format!(
                "exchange {} (command {}): {error}",
                at + 1,
                e.command
            ));
            return (n, bad);
        }
        n += 1;
        let mut check = |field: &str, model: u32, real: u32| {
            if model != real {
                bad.push(format!(
                    "exchange {} command {} bank {:#x}: {field}: model {model:#x}, real {real:#x}",
                    at + 1,
                    e.command,
                    e.bank
                ));
            }
        };
        check("result", w.word(word::RESULT), e.result as u32);
        check("generation", w.word(word::GENERATION), e.generation_out);
        check("voice_types", w.word(word::VOICE_TYPES), e.voice_types);
        if e.command == 20 {
            for i in 0..word::PCM_WORDS {
                check(
                    &format!("stats word {i}"),
                    w.word(word::PCM + i),
                    e.pcm_out.get(i).copied().unwrap_or(0),
                );
            }
        }
    }
    (n, bad)
}

fn recordings() -> Vec<PathBuf> {
    let mut files = Vec::new();
    for dir in [
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/peer_wire"),
        root().join("out/peer-wire"),
    ] {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if entry.path().extension().is_some_and(|e| e == "exch") {
                files.push(entry.path());
            }
        }
    }
    files.sort();
    files
}

#[test]
fn the_model_answers_every_recorded_exchange_as_the_real_receiver_did() {
    let files = recordings();
    assert!(
        !files.is_empty(),
        "no recording under tests/fixtures/peer_wire"
    );
    let mut all = Vec::new();
    for file in &files {
        let (n, bad) = replay(&std::fs::read_to_string(file).unwrap());
        eprintln!(
            "{}: {n} exchanges, {} mismatches",
            file.display(),
            bad.len()
        );
        all.extend(bad.into_iter().map(|b| format!("{}: {b}", file.display())));
    }
    assert!(
        all.is_empty(),
        "{} mismatches:\n{}",
        all.len(),
        all.join("\n")
    );
}
