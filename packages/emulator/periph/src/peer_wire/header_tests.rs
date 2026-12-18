//! The Rust wire against the C headers of the receiver: a change of `wire.h`, `payload.h` or the machine constants that this model does
//! not follow fails here (the lane that moves the wire to version 10 must move the model with it).

use super::layout::*;
use super::voice;
use std::collections::HashMap;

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

fn number(text: &str) -> Option<i64> {
    let text = text.trim().trim_end_matches('u').trim_end_matches('U');
    match text.strip_prefix("0x") {
        Some(hex) => i64::from_str_radix(hex, 16).ok(),
        None => text.parse().ok(),
    }
}

/// Every `NAME = number` of an enum and `#define NAME number` of a header.
fn constants(text: &str) -> HashMap<String, i64> {
    let mut found = HashMap::new();
    for statement in without_comments(text).split([',', '\n', '{', '}']) {
        let statement = statement.trim();
        if let Some(rest) = statement.strip_prefix("#define ") {
            if let Some((name, value)) = rest.split_once(char::is_whitespace)
                && let Some(n) = number(value)
            {
                found.insert(name.to_string(), n);
            }
        } else if let Some((name, value)) = statement.split_once('=')
            && let Some(n) = number(value)
        {
            found.insert(name.trim().to_string(), n);
        }
    }
    found
}

const WIRE: &str = "runtime/platform/peer-audio/src/wire.h";

#[test]
fn the_version_commands_and_replies_are_those_of_wire_h() {
    let c = constants(&read(WIRE));
    let newest = c
        .keys()
        .filter_map(|k| k.strip_prefix("PEER_AUDIO_V")?.parse::<u32>().ok())
        .max()
        .unwrap();
    assert_eq!(
        c[&format!("PEER_AUDIO_V{newest}")],
        i64::from(VERSION),
        "wire.h is at version {newest}: the model answers version 9"
    );
    assert_eq!(newest, 9);
    let enum_text = read(WIRE);
    let body = enum_text
        .split("enum PeerAudioCommand {")
        .nth(1)
        .unwrap()
        .split('}')
        .next()
        .unwrap();
    let commands = constants(body);
    assert_eq!(
        commands.len(),
        Command::ALL.len(),
        "wire.h has other commands than the model: {commands:?}"
    );
    for command in Command::ALL {
        assert!(
            commands.values().any(|n| *n == command as i64),
            "{command:?} is not in wire.h"
        );
    }
    assert_eq!(c["PEER_AUDIO_OK"], 0);
    assert_eq!(c["PEER_AUDIO_INVALID"], i64::from(REPLY_INVALID));
    assert_eq!(c["PEER_AUDIO_IN_USE"], i64::from(REPLY_IN_USE));
    assert_eq!(c["PEER_AUDIO_NO_SPACE"], i64::from(REPLY_NO_SPACE));
    assert_eq!(c["PEER_AUDIO_CHUNK_FRAMES"], i64::from(CHUNK_FRAMES));
    assert_eq!(c["PEER_AUDIO_VOICE_RANGES"], VOICE_RANGES as i64);
}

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
        "reserved[2]" => 2,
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
        ("reserved", word::RESERVED),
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
fn the_voice_header_and_machine_constants_are_those_of_the_sdk_and_payload_h() {
    let p = constants(&read("runtime/platform/peer-audio/src/peer/payload.h"));
    let pairs = [
        ("PEER_VOICE_MAGIC", i64::from(voice::MAGIC)),
        ("PEER_VOICE_ABI", i64::from(voice::ABI)),
        ("PEER_VOICE_HEADER_BYTES", i64::from(voice::HEADER_BYTES)),
        ("PEER_VOICE_W_ABI", voice::W_ABI as i64),
        ("PEER_VOICE_W_NOTE_ON", voice::W_NOTE_ON as i64),
        ("PEER_VOICE_W_RENDER", voice::W_RENDER as i64),
        ("PEER_VOICE_W_CONTRACT", voice::W_CONTRACT as i64),
        ("PEER_VOICE_W_N_PARAMS", voice::W_N_PARAMS as i64),
        ("PEER_VOICE_W_VOICES", voice::W_VOICES as i64),
        ("PEER_VOICE_W_STATE_BYTES", voice::W_STATE_BYTES as i64),
        (
            "PEER_VOICE_W_STATE_CLEAR_BYTES",
            voice::W_STATE_CLEAR_BYTES as i64,
        ),
        ("PEER_VOICE_W_CODE_BYTES", voice::W_CODE_BYTES as i64),
        ("PEER_VOICE_W_POOL_OFFSET", voice::W_POOL_OFFSET as i64),
        ("PEER_VOICE_W_POOL_ENTRIES", voice::W_POOL_ENTRIES as i64),
        ("PEER_VOICE_W_DEFAULT", voice::W_DEFAULT as i64),
        ("PEER_VOICE_DEFAULTS", voice::DEFAULTS as i64),
        ("PEER_VOICE_WORDS", i64::from(voice::HEADER_WORDS)),
    ];
    for (name, value) in pairs {
        assert_eq!(p[name], value, "{name}");
    }
    assert_eq!(p["PEER_VOICE_NO_DEFAULT"], 0xffff_ffff, "{p:?}");
    let m = constants(&read("sdk/include/dk/gen/machine_consts.h"));
    assert_eq!(m["DK_MACHINE_V1"], i64::from(voice::MACHINE_V1));
    assert_eq!(m["DK_MACHINE_STEREO"], i64::from(voice::MACHINE_STEREO));
    assert_eq!(m["DK_MACHINE_GATE"], i64::from(voice::MACHINE_GATE));
    assert_eq!(m["DK_MAX_PARAMS"], i64::from(voice::MAX_PARAMS));
    assert_eq!(
        constants(&read("sdk/include/dk/gen/sample.h"))["DK_SAMPLE_POOL_ENTRY_WORDS"] * 4,
        i64::from(voice::POOL_ENTRY_BYTES)
    );
}

#[test]
fn the_renderer_abi_is_that_of_the_sdk_header() {
    let c = constants(&read("sdk/include/dk/sample/pcm_render.h"));
    assert_eq!(
        c["DK_PCM_RENDER_ABI"],
        i64::from(super::renderer::RENDER_ABI)
    );
}
