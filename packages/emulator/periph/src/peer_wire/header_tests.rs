//! The mailbox of `wire.h` as the runtime and the emulator share it: the runtime reads and writes the same window, so a field that moves in the C struct
//! fails here. The numbers of the wire (version, commands, replies) are not compared: they are generated from one table (`patchkit-gen/src/peer_wire.rs`).

use super::layout::*;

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
