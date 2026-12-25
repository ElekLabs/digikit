//! The mailbox of `wire.h` as the runtime and the emulator share it: the runtime reads and writes the same window, so a field that moves in the C struct
//! fails here. So does a word of the packed voice's header (`peer/payload.h`), which patchkit writes and both receivers read. The numbers of the wire (version, commands, replies) are not compared: they are generated from one table (`patchkit-gen/src/peer_wire.rs`).

use super::layout::*;
use super::voice;

fn read(relative: &str) -> String {
    let path = format!("{}/../../../{relative}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn without_comments(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("/*") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 2..];
        rest = after.find("*/").map_or("", |end| &after[end + 2..]);
    }
    out.push_str(rest);
    out.lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

const WIRE: &str = "runtime/platform/peer-audio/src/wire.h";

#[test]
fn the_fields_of_the_mailbox_are_at_the_word_indices_of_the_model() {
    let text = without_comments(&read(WIRE));
    let body = text
        .split("typedef struct PeerAudioWire {")
        .nth(1)
        .unwrap()
        .split("} PeerAudioWire;")
        .next()
        .unwrap();
    let words = |name: &str| match name {
        "pcm[PEER_AUDIO_CHUNK_FRAMES]" => CHUNK_FRAMES as usize / 2,
        _ => 1,
    };
    let (mut index, mut seen) = (0, Vec::new());
    for field in body.split(';').map(str::trim).filter(|f| !f.is_empty()) {
        let name = field.split_whitespace().last().unwrap();
        seen.push((name.split('[').next().unwrap().to_string(), index));
        index += words(name);
    }
    assert_eq!(index, WIRE_WORDS, "sizeof(PeerAudioWire) is 512");
    let expected = [
        ("version", word::VERSION),
        ("request", word::REQUEST),
        ("response", word::RESPONSE),
        ("command", word::COMMAND),
        ("bank", word::BANK),
        ("generation", word::GENERATION),
        ("offset", word::OFFSET),
        ("count", word::COUNT),
        ("result", word::RESULT),
        ("epoch", word::EPOCH),
        ("heartbeat", word::HEARTBEAT),
        ("playhead_select", word::PLAYHEAD_SELECT),
        ("playhead", word::PLAYHEAD),
        ("pcm", word::PCM),
        ("voice_types", word::VOICE_TYPES),
        ("voice_starts", word::VOICE_STARTS),
        ("renderer_generation", word::RENDERER_GENERATION),
    ];
    let expected: Vec<(String, usize)> =
        expected.iter().map(|(n, i)| (n.to_string(), *i)).collect();
    assert_eq!(seen, expected);
    assert_eq!(word::PCM_WORDS, CHUNK_FRAMES as usize / 2);
}

#[test]
fn the_words_of_the_voice_header_are_at_the_indices_of_the_model() {
    let text = without_comments(&read("runtime/platform/peer-audio/src/peer/payload.h"));
    let value = |name: &str| -> usize {
        let line = text
            .lines()
            .map(str::trim)
            .find(|l| l.split_whitespace().next() == Some(name))
            .unwrap_or_else(|| panic!("{name}"));
        let number = line.split('=').nth(1).unwrap().trim();
        number.trim_end_matches(',').parse().unwrap()
    };
    let words = [
        ("PEER_VOICE_W_MAGIC", 0),
        ("PEER_VOICE_W_ABI", voice::W_ABI),
        ("PEER_VOICE_W_NOTE_ON", voice::W_NOTE_ON),
        ("PEER_VOICE_W_RENDER", voice::W_RENDER),
        ("PEER_VOICE_W_CONTRACT", voice::W_CONTRACT),
        ("PEER_VOICE_W_N_PARAMS", voice::W_N_PARAMS),
        ("PEER_VOICE_W_VOICES", voice::W_VOICES),
        ("PEER_VOICE_W_STATE_BYTES", voice::W_STATE_BYTES),
        ("PEER_VOICE_W_STATE_CLEAR_BYTES", voice::W_STATE_CLEAR_BYTES),
        ("PEER_VOICE_W_CODE_BYTES", voice::W_CODE_BYTES),
        ("PEER_VOICE_W_POOL_OFFSET", voice::W_POOL_OFFSET),
        ("PEER_VOICE_W_POOL_ENTRIES", voice::W_POOL_ENTRIES),
        ("PEER_VOICE_W_DEFAULT", voice::W_DEFAULT),
        ("PEER_VOICE_DEFAULTS", voice::DEFAULTS),
        ("PEER_VOICE_W_PLAYHEAD_OFFSET", voice::W_PLAYHEAD_OFFSET),
        // a new ABI: the model has to learn its words
        ("PEER_VOICE_WORDS", voice::W_PLAYHEAD_OFFSET + 1),
    ];
    for (name, index) in words {
        assert_eq!(value(name), index, "{name}");
    }
}
