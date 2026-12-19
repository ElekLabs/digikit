//! The numbers of the peer audio wire (`runtime/platform/peer-audio/src/wire.h`): the version word, the command numbers, the reply codes and the
//! sizes of a chunk. One table here; `patchkit gen` writes it as `PA_*` defines into the layout header that `wire.h` includes, and as the Rust module
//! `wire_numbers.rs` of the emulator's peer wire model (`packages/emulator/periph`), so the C receiver and the model cannot differ.

/// A command: its name (`WRITE_RENDERER`), its name in the C header and its number. The numbers 1 to 4, 8, 9 and 12 are unused (see `wire.h`).
pub(crate) const COMMANDS: [(&str, &str, i64); 13] = [
    ("WRITE_RENDERER", "PA_CMD_WRITE_RENDERER", 5),
    ("ACTIVATE_RENDERER", "PA_CMD_ACTIVATE_RENDERER", 6),
    ("RETIRE_RENDERER", "PA_CMD_RETIRE_RENDERER", 7),
    ("VOICE_WRITE", "PA_CMD_VOICE_WRITE", 10),
    ("VOICE_INSTALL", "PA_CMD_VOICE_INSTALL", 11),
    ("VOICE_RETIRE", "PA_CMD_VOICE_RETIRE", 13),
    ("VOICE_COUNT", "PA_CMD_VOICE_COUNT", 14),
    ("POOL_RESERVE", "PA_CMD_POOL_RESERVE", 15),
    ("POOL_WRITE", "PA_CMD_POOL_WRITE", 16),
    ("POOL_PUBLISH", "PA_CMD_POOL_PUBLISH", 17),
    ("POOL_CLEAR", "PA_CMD_POOL_CLEAR", 18),
    ("POOL_FREE", "PA_CMD_POOL_FREE", 19),
    ("STATS", "PA_CMD_STATS", 20),
];

/// The answers of the peer: `OK` and the three refusals.
pub(crate) const REPLIES: [(&str, &str, i64); 4] = [
    ("OK", "PA_REPLY_OK", 0),
    ("INVALID", "PA_REPLY_INVALID", -1),
    ("IN_USE", "PA_REPLY_IN_USE", -2),
    ("NO_SPACE", "PA_REPLY_NO_SPACE", -3),
];

/// The version word: 'DPA' in the high three bytes, the wire version in the low byte.
pub(crate) const VERSION: i64 = 0x4450_4109;
/// Frames in a chunk of `pcm[]`.
pub(crate) const CHUNK_FRAMES: i64 = 224;
/// The parameter ranges (minimum and maximum) that a voice install carries.
pub(crate) const VOICE_RANGES: i64 = 8;

/// `PA_*` names and values of the table, for the C header.
pub(crate) fn defines() -> Vec<(&'static str, i64)> {
    let mut out = vec![
        ("PA_WIRE_VERSION", VERSION),
        ("PA_CHUNK_FRAMES", CHUNK_FRAMES),
        ("PA_VOICE_RANGES", VOICE_RANGES),
    ];
    out.extend(COMMANDS.iter().map(|(_, c, v)| (*c, *v)));
    out.extend(REPLIES.iter().map(|(_, c, v)| (*c, *v)));
    out
}

fn camel(name: &str) -> String {
    name.split('_')
        .map(|w| w[..1].to_string() + &w[1..].to_lowercase())
        .collect()
}

/// The Rust module of the model: the constants and `enum Command`.
pub(crate) fn rust(module: &str, note: &str) -> String {
    let mut s = format!("// {module}: {note}.\n\n");
    s.push_str(&format!(
        "/// The version word the receiver writes at boot.\npub const VERSION: u32 = 0x{VERSION:08x};\n"
    ));
    s.push_str(&format!(
        "/// Frames in a chunk of `pcm`.\npub const CHUNK_FRAMES: u32 = {CHUNK_FRAMES};\n"
    ));
    s.push_str(&format!(
        "/// Parameter ranges of a voice install.\npub const VOICE_RANGES: usize = {VOICE_RANGES};\n\n"
    ));
    for (name, _, value) in REPLIES {
        s.push_str(&format!("pub const REPLY_{name}: i32 = {value};\n"));
    }
    s.push_str("\n/// The commands of the wire.\n#[derive(Clone, Copy, Debug, PartialEq, Eq)]\n#[repr(u32)]\npub enum Command {\n");
    for (name, _, value) in COMMANDS {
        s.push_str(&format!("    {} = {value},\n", camel(name)));
    }
    s.push_str("}\n\nimpl Command {\n");
    s.push_str(&format!(
        "    pub const ALL: [Command; {}] = [\n",
        COMMANDS.len()
    ));
    for (name, _, _) in COMMANDS {
        s.push_str(&format!("        Self::{},\n", camel(name)));
    }
    s.push_str("    ];\n\n    pub fn from_number(n: u32) -> Option<Self> {\n        Self::ALL.into_iter().find(|c| *c as u32 == n)\n    }\n}\n");
    s
}
