//! Constants from device data, for code that cannot read a file: `patchkit gen` writes them, `gen --check` keeps them current.
//!
//! The sources are the device files (`devices/*.toml`: `[board]`, `[digikit]`, `[card.store]`) and the run-time type range of
//! `core/rows` (`types.toml`). A module asks for a file with a `[[gen]]` entry in its `module.toml` (`module::GenDef`):
//!
//! - `gas-dkdv`: the runtime's per-device data object `dkrt_dev` (struct `DkrtDevice` of `core/runtime/abi.toml`) as ColdFire assembly
//!   data, one file per device. The runtime is one image for all devices: what differs between devices is data that it reads from this
//!   object (`.include` it in the device object's `.rodata`). `gas-dkdv-offsets`: the field offsets as `.equ DKDV_<FIELD>, n` for
//!   assembly that reads the object (one file, the same for all devices).
//! - `gas`: `.equ NAME, value` lines for ColdFire assembly, one file per device (`#include "device-<dev>.inc"` in a source of
//!   the module; `patchkit build` expands it, `.include` also works).
//! - `sharc`: `#define NAME value` lines for SHARC+ assembly, one file per device (decimal values: the assembler upper-cases
//!   macro text, which breaks `0x` literals after `+`).
//! - `sharc-adapter`: `#define ADM_*` lines for the machine adapter's SHARC+ assembly, one file per device, from `[adapter.machine]`
//!   and `[modules.frame]` of the device file (docs/design/module-sdk.md 5.2). Only those names, no other constant.
//! - `gas-sample-pool`: `.equ SP_SLOT_FLOOR` for the stock pool adapter's ColdFire assembly, one file per device, from `[adapter.sample_pool]`
//!   (docs/design/sample-api-1.5.md 2.3). Only that name.
//! - `header-dsp-memory`: `#define DSP_MEMORY_BASE` and `DSP_MEMORY_BYTES`, the DDR range of the DSP that `[adapter.sample_pool]`
//!   reserves, for the ColdFire table of the memory port, one file per device.
//! - `gas-card-guard`: `.equ CG_*` lines for the card guard's ColdFire assembly, one file per device, from `[card.guard]` (the allow-list rows; docs/plans/card-write-guard.md). Only those names.
//! - `gas-peer-audio` / `header-peer-audio`: the adapter's shared mailbox and private PCM bank layout.
//! - `rust-peer-wire`: the wire's numbers (`peer_wire.rs`) as the Rust module of the emulator's peer wire model; `header-peer-audio` carries the same numbers as `PA_WIRE_*`, `PA_CMD_*` and `PA_REPLY_*`.
//! - `sharc-dsp-memory`: `#define DSP_MEMORY_BASE_NW32` and `DSP_MEMORY_PAGES`, the same range as the DSP sees it, for the port block, one file
//!   per device that owns a range (a device that borrows the stock pool gets no file; docs/design/dn2-sample-pool.md 2.7).
//!
//! The files carry no firmware bytes, only numbers of the device files.

use crate::error::*;
use crate::module::Library;
pub use crate::module::check_needed_when;
use patchkit_contract::resource::DeviceLimits;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt::Write;

/// One generated file: path relative to the module directory, and its text.
pub type GenFile = (String, String);

#[derive(Deserialize)]
struct Doc {
    device: Dev,
    board: Option<Board>,
    digikit: Option<Digikit>,
    capabilities: Option<Capabilities>,
    card: Option<Card>,
    limits: Option<std::collections::BTreeMap<String, u64>>,
    adapter: Option<AdapterDoc>,
    modules: Option<ModulesDoc>,
    input: Option<InputDoc>,
    panel: Option<PanelDoc>,
    fx: Option<FxDoc>,
    rows: Option<RowsDoc>,
    machines: Option<MachinesDoc>,
    sound_knobs: Option<SoundKnobsDoc>,
    #[serde(default)]
    patch_sets: BTreeMap<String, Vec<String>>,
}
/// `[machines]`: facts of the device that only the machines service reads.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MachinesDoc {
    /// The words of a track's sound with no knob position that a machine can use (finding 253).
    #[serde(default)]
    native_words: Vec<u64>,
    mirror: Option<MirrorDoc>,
}
/// `[machines] mirror`: the rows of words that the firmware's frame builder smooths once a block, one row for each track.
#[derive(Debug, Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct MirrorDoc {
    /// Words of one row, and how many of them stand before the words of the sound.
    row_words: u64,
    header_words: u64,
    /// Where the machine type of a track is: one byte each `type_stride` bytes from `type_at`; 0: in the sounds behind the kit pointer.
    #[serde(default)]
    type_at: u64,
    #[serde(default)]
    type_stride: u64,
}
/// `[sound_knobs]`: the knobs of the device's own sound tracks, by the owners of their stock parameter rows (the device-knobs service).
#[derive(Deserialize, Debug, Default, Clone)]
#[serde(deny_unknown_fields)]
struct SoundKnobsDoc {
    /// The owners below this are the machine types.
    machine_owners: u64,
    /// The owners that every sound track has.
    common: Vec<u64>,
    /// Where the first sound's record lies in a kit's record.
    sounds_off: u64,
    /// The owner of the knobs of filter type 0, the number of types with knobs and the byte of the type in a sound (all 0: no owner per filter type).
    #[serde(default)]
    filter_owner_first: u64,
    #[serde(default)]
    filter_types: u64,
    #[serde(default)]
    filter_type_off: u64,
}
/// `[rows]`: the reservation of the parameter table (`runtime/platform/rows`): `ROWS_BLOCKS` numbered blocks, the recipe of a row (`ROWS_RECIPE_WORDS`
/// words) and the `[limits]` keys whose values are the capacity words of the table (`caps`, the words at the end of `rows_info`).
/// The platform knows no owner: a block's owner is a number, its size a `[limits]` key times `per`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RowsDoc {
    recipe: Vec<u64>,
    caps: Vec<String>,
    #[serde(default)]
    reservation: BTreeMap<String, u64>,
    block: Vec<RowsBlockDoc>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RowsBlockDoc {
    owner: u64,
    limit: String,
    #[serde(default = "one")]
    per: u64,
    template: u64,
}
fn one() -> u64 {
    1
}
/// The shape of the platform's table: three blocks, a recipe of 15 words, four capacity words.
const ROWS_BLOCKS: usize = 3;
const ROWS_RECIPE_WORDS: usize = 15;
const ROWS_CAPS: usize = 4;
/// `[fx]`: the facts of the effect pages of run-time effects (services/fx, docs/design/digikit-registry.md "Effect pages"): where the kit keeps its
/// effect values, which of them the firmware does not use (effect row k owns `value_indices[8k .. 8k + 8]`), the page numbering and the stock
/// parameter rows whose display an effect knob copies.
#[derive(Deserialize)]
struct FxDoc {
    /// The address of the firmware's pointer to the live kit object (an SRAM global), and the byte offset of the kit's array of s16 effect values in it.
    kit_ptr: u64,
    array_off: u64,
    /// The page number of the first effect page (the number of stock pages).
    page_first: u64,
    /// Indices of the effect value array that no stock parameter uses, in the order the effect rows take them (a multiple of 8, at most `FX_VALUES_MAX`).
    value_indices: Vec<u64>,
    /// Stock parameter codes: a 0 .. 127 knob, a -64 .. +63 knob, and the level slot (MIX).
    template_percent: u64,
    template_bipolar: u64,
    template_mix: u64,
    /// How far into the kit object the address of the port anchor `cf.project.value.kit_base` lies (the anchor is the start of the Sound objects on a device whose reload
    /// counts from there): kit `k` is at `data + kit_base - kit_skew + k * kit_stride`.
    kit_skew: u64,
    /// The byte offset of the u32 after the array's halfwords (the stock loader and saver move it with `move.l (0x98,record),(tail,array)`).
    tail_off: u64,
    /// The send page (FX routing): the stock page it copies its title and level slot from, the address of the table of the 16 Sound object pointers, the stock send row
    /// whose owner and key words a send knob copies, and the Sound array indices the send knobs use (the first `[limits] send_slots` of them). All 0 / empty where the
    /// device has no send page yet.
    #[serde(default)]
    track_page: u64,
    #[serde(default)]
    sound_off: u64,
    #[serde(default)]
    sound_stride: u64,
    /// The number of s16 parameter words in a Sound object's array (at +0x14): the debug log's parameter watch reads that many.
    #[serde(default)]
    sound_words: u64,
    #[serde(default)]
    send_template: u64,
    #[serde(default)]
    send_indices: Vec<u64>,
}
/// `[input]`: which input backend the device uses (a name of `INPUT_BACKENDS`); the profile chooses, the code of core/input has one backend each.
#[derive(Deserialize)]
struct InputDoc {
    backend: String,
    /// `[input.keys]`: logical key name = the key's id in the firmware's key events (the id at +0xc of the event). The one source of the C names (`dk_key`), the
    /// profile's key map and `DkrtDevice.key_codes`. These are firmware key indices: they equal the panel code on some devices and differ
    /// on others (finding 153), and they are not the wire codes (channel, bit) that `dk_input_key` injects.
    #[serde(default)]
    keys: BTreeMap<String, u64>,
    /// `[input.key_labels]`: what the panel prints on a key, only where that is not the logical name (the name need not be in `[input.keys]`): `dk_key_label` of
    /// <dk/shared/key_labels.h>.
    #[serde(default)]
    key_labels: BTreeMap<String, String>,
    /// `[input.key_flags]`: the bits of the key event's flags word (+0x10), named by meaning.
    #[serde(default)]
    key_flags: Option<KeyFlagsDoc>,
    /// `[input.click]`: the encoder push ids (the machines service reads them from its own generated table).
    #[serde(default)]
    click: Option<ClickDoc>,
    /// `[input.swallowed_release]`: the FUNC chord whose release a stock view swallows (finding 220).
    #[serde(default)]
    swallowed_release: Option<SwallowedReleaseDoc>,
}
/// `[input.swallowed_release]`: `held` is the key held first (FUNC) and `key` the key pressed and released under it, whose release a stock view swallows (the button decoder
/// then drops it, finding 220). Both are names of `[input.keys]`. Measured per device; read by the device test of the dropped releases.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SwallowedReleaseDoc {
    held: String,
    key: String,
}
/// `[input.click]`: `first_encoder` is the id of encoder A's push in the firmware's key events; B to H follow (the ids are consecutive).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClickDoc {
    first_encoder: u64,
}
/// `[input.key_flags]`: bit numbers (0 to 31) of the flags word of a key event: `press` is set on a press and clear on a release, `func` is set while FUNC is held,
/// `repeat` marks a held key repeating, `release` is set on a release (the stock list handler acts on it).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeyFlagsDoc {
    press: u64,
    func: u64,
    repeat: u64,
    release: u64,
}
/// The value of `UI_KEY_YES2` is the id of `LEVEL_PUSH`: a second key that acts as YES (the stock handler treats it like YES).
/// core/ui's four keys, by the names of `[input.keys]`: the constant they generate, and the key name. A device file without one of them is refused.
const UI_KEY_NOTES: [&str; 4] = [
    "[input.keys] YES (the key id of YES in a key event)",
    "[input.keys] LEVEL_PUSH (a second YES key)",
    "[input.keys] NO (the key id of NO)",
    "[input.keys] RIGHT (the key id of RIGHT)",
];
const UI_KEYS: [(&str, &str); 4] = [
    ("UI_KEY_YES", "YES"),
    ("UI_KEY_YES2", "LEVEL_PUSH"),
    ("UI_KEY_NO", "NO"),
    ("UI_KEY_RIGHT", "RIGHT"),
];

/// `[panel]`: the key codes: codes 1 to 8 * `linear_channels` are linear (code = channel * 8 + bit + 1), `[panel.exceptions]` lists the others as
/// code = [channel, bit]. Only these numbers are generated; the groups are for hosts that draw the panel.
#[derive(Deserialize)]
struct PanelDoc {
    linear_channels: u64,
    /// The channels the firmware's button decoder has tables for (it has no bounds check; docs/findings/58-panel-input-path.md): a key channel is below it.
    button_channels: u64,
    encoders: u64,
    #[serde(default)]
    exceptions: BTreeMap<String, [u64; 2]>,
}
#[derive(Deserialize)]
struct AdapterDoc {
    machine: Option<AdapterMachine>,
    sample_pool: Option<AdapterSamplePool>,
    peer_audio: Option<AdapterPeerAudio>,
}
/// `[adapter.peer_audio]`: the peer memory ranges, the mailbox window and the facts of the voice host (the stock frame address, the voice arena, the
/// statistics block, the knob words that MAIN inverts). The knob position of a parameter comes from `[modules.frame]` of the same device.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AdapterPeerAudio {
    renderer_base: u32,
    receiver_base: u32,
    state_base: u32,
    /// The voice arena: `voice_types` slots of `voice_stride` bytes. A slot holds the packed voice (header and at most `voice_code_bytes` of code) and its voice states.
    voice_base: u32,
    voice_types: u32,
    voice_stride: u32,
    voice_code_bytes: u32,
    /// The DSP cost the voice host admits for one install (`cost * voices`, instructions per block, as `core.dsp_cost`). Provisional on the peer until the
    /// voice counters have been read on hardware.
    voice_budget: u32,
    pcm_base: u32,
    /// The SampleStore heap at `pcm_base`, shared by all voice types (it covers the two banks of the old sample commands, `bank_frames`).
    heap_bytes: u32,
    /// Sample pool entries of each voice type.
    pool_entries: u32,
    ddr_end: u32,
    peer_mailbox: u32,
    main_mailbox: u32,
    /// MAIN's copy of the MAIN-to-peer frame (the peer's copy is `stock_frame`).
    main_frame: u32,
    /// The peer event record area in the link window (the peer's address, MAIN's address of the same bytes, and its size in bytes).
    events_base: u32,
    main_events: u32,
    events_bytes: u32,
    /// Where the peer holds its copy of the MAIN-to-peer frame (the layout is `PeerFrame` of ports/fw/peer.toml).
    stock_frame: u32,
    /// The peer's free-running counter that the voice counters read.
    timer: u32,
    bank_frames: u32,
    renderer_slot_bytes: u32,
    digital_tracks: u32,
    /// The frame halfword that MAIN sends as `knob_invert_top - value`, and the machine types (below 64) for which it sends the value itself.
    knob_invert_word: u32,
    knob_invert_top: u32,
    knob_invert_skip: Vec<u32>,
    /// The level word that the stock gain stage reads from the record of a track (`PeerRecord.level` of ports/fw/peer.toml): the top of the stock knob range, which the
    /// stage maps to unity. A digikit voice has no stock level knob, so the voice host writes this word into the record of every track it plays.
    record_level: u32,
    /// Knob position of the stock TUNE: its frame word is folded into the pitch and is no parameter. `tune_center` is that word at rest.
    tune_slot: u32,
    tune_center: u32,
    #[serde(skip)]
    frame: Option<FrameDoc>,
    /// `[modules.knobs] param_slots`: the knob position of each digikit parameter (consecutive positions).
    #[serde(skip)]
    param_slots: Vec<u64>,
}

/// The smallest peer event area: the header, the boot record, the ring head and one record (`PeerAudioEvents` of runtime/platform/peer-audio/src/wire.h).
const PEER_EVENTS_MIN: u32 = 64;

impl AdapterPeerAudio {
    fn constants(&self, device: &str, device_id: u64, dyn_types: (i64, i64)) -> Result<Vec<C>> {
        let addresses = [
            self.renderer_base,
            self.receiver_base,
            self.state_base,
            self.voice_base,
            self.pcm_base,
            self.ddr_end,
        ];
        let renderer_end = u64::from(self.renderer_base) + 2 * u64::from(self.renderer_slot_bytes);
        let voice_end =
            u64::from(self.voice_base) + u64::from(self.voice_types) * u64::from(self.voice_stride);
        let pcm_end = u64::from(self.pcm_base)
            + u64::from(self.heap_bytes).max(4 * u64::from(self.bank_frames));
        let slot_used =
            dkheader::peer_voice::HEADER_BYTES as u64 + u64::from(self.voice_code_bytes);
        if addresses.iter().any(|a| a % 16 != 0)
            || addresses.windows(2).any(|r| r[0] >= r[1])
            || self.renderer_slot_bytes == 0
            || self.renderer_slot_bytes % 16 != 0
            || renderer_end > u64::from(self.receiver_base)
            || self.bank_frames == 0
            || self.heap_bytes == 0
            || self.heap_bytes % 16 != 0
            || !(1..=32).contains(&self.pool_entries)
            || pcm_end > u64::from(self.ddr_end)
            || voice_end > u64::from(self.pcm_base)
            || !(1..=16).contains(&self.voice_types)
            || self.voice_stride % 16 != 0
            || self.voice_code_bytes == 0
            || self.voice_code_bytes % 16 != 0
            || self.voice_budget == 0
            || slot_used >= u64::from(self.voice_stride)
            || self.peer_mailbox % 512 != 0
            || self.main_mailbox % 512 != 0
            || !self.events_base.is_multiple_of(16)
            || u64::from(self.main_events).wrapping_sub(u64::from(self.events_base))
                != u64::from(self.main_mailbox).wrapping_sub(u64::from(self.peer_mailbox))
            || self.events_bytes < PEER_EVENTS_MIN
            || !self.events_bytes.is_multiple_of(16)
            || u64::from(self.events_base) + u64::from(self.events_bytes)
                > u64::from(self.peer_mailbox)
            || !(1..=32).contains(&self.digital_tracks)
            || self.stock_frame % 16 != 0
            || self.main_frame % 16 != 0
        {
            return Err(err!(
                "{device}: [adapter.peer_audio] has overlapping or unaligned reservations"
            ));
        }
        if self.knob_invert_skip.iter().any(|t| *t >= 64) {
            return Err(err!(
                "{device}: [adapter.peer_audio] knob_invert_skip lists machine types below 64"
            ));
        }
        let frame = self
            .frame
            .as_ref()
            .ok_or_else(|| err!("{device}: [adapter.peer_audio] needs [modules.frame]"))?;
        let first = self.param_slots.first().copied().unwrap_or(0);
        if self.param_slots.is_empty()
            || self.param_slots.len() > 8
            || self
                .param_slots
                .iter()
                .enumerate()
                .any(|(n, p)| *p != first + n as u64)
            || (first..first + self.param_slots.len() as u64).contains(&u64::from(self.tune_slot))
            || self.tune_center > 0xffff
        {
            return Err(err!(
                "{device}: [adapter.peer_audio] needs consecutive [modules.knobs] param_slots (at most 8) that leave out tune_slot"
            ));
        }
        let skip = |low: bool| {
            self.knob_invert_skip
                .iter()
                .filter(|t| (**t < 32) == low)
                .fold(0u64, |mask, t| mask | 1 << (t % 32))
        };
        let words = [
            ("PA_RENDERERS", u64::from(self.renderer_base)),
            ("PA_RECEIVER", self.receiver_base.into()),
            ("PA_STATE", self.state_base.into()),
            (
                "PA_STATE_BYTES",
                u64::from(self.voice_base - self.state_base),
            ),
            ("PA_VOICE_BASE", self.voice_base.into()),
            ("PA_VOICE_TYPES", self.voice_types.into()),
            ("PA_VOICE_STRIDE", self.voice_stride.into()),
            ("PA_VOICE_CODE_BYTES", self.voice_code_bytes.into()),
            ("PA_VOICE_BUDGET", self.voice_budget.into()),
            ("PA_DEVICE_ID", device_id),
            ("PA_PCM", self.pcm_base.into()),
            ("PA_PEER_MAILBOX", self.peer_mailbox.into()),
            ("PA_MAIN_MAILBOX", self.main_mailbox.into()),
            ("PA_EVENTS", self.events_base.into()),
            ("PA_MAIN_EVENTS", self.main_events.into()),
            ("PA_EVENTS_BYTES", self.events_bytes.into()),
            // the format of the record area (`PeerAudioEvents`): 'PEVT', version 1, the peer's cpu id
            ("PA_EVENTS_MAGIC", 0x5045_5654),
            ("PA_EVENTS_VERSION", 1),
            ("PA_EVENTS_CPU_PEER", 1),
            ("PA_STOCK_FRAME", self.stock_frame.into()),
            ("PA_MAIN_FRAME", self.main_frame.into()),
            ("PA_TIMER", self.timer.into()),
            ("PA_BANK_FRAMES", self.bank_frames.into()),
            ("PA_HEAP_BYTES", self.heap_bytes.into()),
            ("PA_POOL_ENTRIES", self.pool_entries.into()),
            ("PA_RENDERER_SLOT_BYTES", self.renderer_slot_bytes.into()),
            ("PA_DIGITAL_TRACKS", self.digital_tracks.into()),
            ("PA_KNOB_BASE", frame.base),
            ("PA_KNOB_STRIDE", frame.stride),
            ("PA_KNOB_GROUP", frame.group.unwrap_or(0)),
            ("PA_KNOB_GAP", frame.gap.unwrap_or(0)),
            ("PA_TUNE_SLOT", self.tune_slot.into()),
            ("PA_TUNE_CENTER", self.tune_center.into()),
            ("PA_PARAM_FIRST", first),
            ("PA_PARAM_COUNT", self.param_slots.len() as u64),
            ("PA_KNOB_INVERT_WORD", self.knob_invert_word.into()),
            ("PA_KNOB_INVERT_TOP", self.knob_invert_top.into()),
            ("PA_RECORD_LEVEL", self.record_level.into()),
            ("PA_KNOB_SKIP_LO", skip(true)),
            ("PA_KNOB_SKIP_HI", skip(false)),
            // the run-time machine types (`core/rows` types.toml): a track of one of them plays silence until a voice is installed for it
            ("PA_DYN_TYPE_FIRST", dyn_types.0 as u64),
            ("PA_DYN_TYPE_LAST", dyn_types.1 as u64),
        ];
        Ok(words
            .into_iter()
            .map(|(name, value)| c(name, value, "[adapter.peer_audio]"))
            .collect())
    }
}
/// `[adapter.sample_pool]`: where the sample pool adapter puts samples. A device borrows the stock pool (a slot floor) or owns a DDR range
/// (base and bytes); the unused fields are 0.
#[derive(Deserialize)]
struct AdapterSamplePool {
    /// The lowest stock sample slot the adapter may take (it takes slots from 0x3ff down; 0: not used).
    slot_floor: u64,
    /// The reserved DDR range of an own allocator (base is a physical byte address; 0, 0: not used).
    ddr_base: u64,
    ddr_bytes: u64,
    /// The base of the 16 R rings of the stereo machines (16 x 32 KiB of the DSP's DDR; 0: no stereo rings). Outside the pool range, in DDR the stock never writes.
    #[serde(default)]
    ring_r_base: u64,
}
/// `[adapter.machine]`: the machine adapter's device facts. The strings are checked, the numbers become `ADM_*` defines.
#[derive(Deserialize)]
struct AdapterMachine {
    voices: u64,
    voice_unit: String,
    pitch_hw: u64,
    velocity_hw: u64,
    type_source: String,
    type_hw: Option<u64>,
    record_active: Option<u64>,
    record_mark: Option<u64>,
    note_on: String,
    trig_hw: Option<u64>,
    pair: String,
    tune_slot: Option<u64>,
    param_slots: Vec<u64>,
    reserved_slots: Vec<u64>,
}
#[derive(Deserialize)]
struct ModulesDoc {
    frame: Option<FrameDoc>,
    knobs: Option<KnobsDoc>,
}
#[derive(Deserialize)]
struct KnobsDoc {
    #[serde(default)]
    param_slots: Vec<u64>,
}
#[derive(Clone, Debug, Deserialize)]
struct FrameDoc {
    base: u64,
    stride: u64,
    group: Option<u64>,
    gap: Option<u64>,
}
/// The numbers of the device `short`: `[limits]` of its file and the chain's.
fn device_limits(
    short: &str,
    mut numbers: std::collections::BTreeMap<String, u64>,
) -> Result<DeviceLimits> {
    let file = crate::devdata::device_file(short).unwrap_or_else(|| format!("{short}.toml"));
    crate::devdata::add_chain_numbers(&file, short, &mut numbers)?;
    Ok(DeviceLimits::new(short, &file, numbers))
}
#[derive(Deserialize)]
struct Dev {
    short: String,
}
#[derive(Deserialize)]
struct Board {
    console_uart_base: u64,
    ddr_cached_base: u64,
    ddr_bytes: u64,
    ddr_uncached_alias: u64,
    /// Absent: the device has no eSDHC the runtime may poll (`DEV_HAS_SDHC` clear).
    esdhc_base: Option<u64>,
    /// The three DSP facts are present when `[capabilities] dsp = "sharc"` and absent otherwise.
    dsp_clock_hz: Option<u64>,
    dsp_blocks_per_second: Option<u64>,
}
/// `[capabilities]`: the DSP backend (`sharc`, `peer`, `none`) and the card mode.
#[derive(Deserialize)]
struct Capabilities {
    dsp: String,
    card: String,
}
#[derive(Deserialize)]
struct Digikit {
    id: u64,
    name: String,
    /// Absent: no key starts safe mode (`DEV_HAS_SAFE_KEY` clear).
    safe_key: Option<u64>,
    dsp_area_bytes: Option<u64>,
    dsp_tail_off: Option<u64>,
    dsp_tail_words: Option<u64>,
    keep_base: u64,
    keep_bytes: u64,
    sample_path_max: u64,
    peek: Vec<[u64; 2]>,
    /// The tracks of the device (0: not given).
    #[serde(default)]
    tracks: u64,
    /// The track that holds the effects; absent: no effect value may be read or written.
    #[serde(default)]
    fx_track: Option<u64>,
    #[serde(default)]
    span_clock: u64,
    #[serde(default)]
    span_clock_hz: u64,
}
#[derive(Deserialize)]
struct Card {
    store: Option<Store>,
    guard: Option<GuardDoc>,
    header_sector: Option<u64>,
    table_sector: Option<u64>,
    #[serde(default)]
    pools: BTreeMap<String, PoolDoc>,
    #[serde(default)]
    regions: Vec<RegionDoc>,
    path_fs: Option<PathFsDoc>,
}
/// `[card.guard]`: the eMMC write guard (core/card-guard). `enabled` is the switch. `row`: which sectors each class of writer may write or erase, as
/// `{ who, first, end }` in sectors (`end` exclusive); absent, the rows are the defaults `stock = [0, store.first)` and `runtime = [store.first, store.end)`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GuardDoc {
    enabled: bool,
    #[serde(default)]
    row: Vec<GuardRowDoc>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GuardRowDoc {
    who: String,
    first: u64,
    end: u64,
}
#[derive(Deserialize)]
struct PoolDoc {
    base_sector: u64,
    stride_sectors: u64,
    slots: u64,
}
#[derive(Deserialize)]
struct RegionDoc {
    sector: u64,
    sectors: u64,
}
#[derive(Deserialize)]
struct PathFsDoc {
    superblock_sector: u64,
    end_sector: u64,
}
#[derive(Deserialize)]
struct Store {
    first_sector: u64,
    end_sector: u64,
    selection_sectors: u64,
    settings_sectors: u64,
    header_b_sector: u64,
}

/// The device files that describe a digikit device, by short name.
#[derive(Debug, Default)]
pub struct Facts {
    docs: BTreeMap<String, Entry>,
    /// Every device file (a runtime target or not): the tables a module's `needs_device` can name, and the patch sets.
    devices: BTreeMap<String, DeviceTables>,
}

#[derive(Debug)]
struct DeviceTables {
    /// The tables of the device file as dotted paths (`input`, `input.keys`).
    tables: std::collections::BTreeSet<String>,
    /// `[patch_sets]`: the root modules of each named set.
    patch_sets: BTreeMap<String, Vec<String>>,
    /// The booleans of the file's nested tables (`card.guard.enabled`): what a module's `needed_when` reads.
    switches: BTreeMap<String, bool>,
}

#[derive(Debug)]
struct Entry {
    /// The `[capabilities] dsp` word as the generated `DspKind` variant.
    dsp_kind: &'static str,
    peer_layout: Option<AdapterPeerAudio>,
    board: BoardF,
    digikit: DigikitF,
    /// `None`: no `[card.store]` (`DEV_HAS_STORE` clear).
    store: Option<StoreF>,
    /// `DEV_HAS_*` bits of `core/runtime/abi.toml`, derived from `[capabilities]` and the tables present.
    caps: u64,
    limits: DeviceLimits,
    adapter: Option<AdapterF>,
    sample_pool: Option<SamplePoolF>,
    /// `None`: no `[card.guard]`.
    guard: Option<GuardF>,
    input: InputF,
    /// `[input.keys]`: logical key name to the key's id in the firmware's key events (empty: the device has no key names).
    keys: BTreeMap<String, u64>,
    /// `[input.key_labels]`: logical key name to what the panel prints on it.
    key_labels: BTreeMap<String, String>,
    /// The key id of encoder A's push (`[input.click] first_encoder`); 0: the device names none.
    click_first: u64,
    /// The panel code of each key, by the name of `[keys] order`: what `dk_input_key` takes, from the key table of the device (`<device>-leds.toml`). The ids of
    /// `[input.keys]` are those of the firmware's key events and need not match. Empty without the table.
    panel_codes: BTreeMap<String, u64>,
    /// The names of `[keys] order` of the keys that have a light, from the same table.
    lit_keys: Vec<String>,
    /// The id the firmware's LED calls take for NO, from the same table; 0: it has none.
    no_led: u64,
    /// `[machines] native_words`.
    native_words: Vec<u64>,
    /// `[machines] mirror`.
    mirror: Option<MirrorDoc>,
    fx: FxF,
    rows: RowsF,
    sound_knobs: Option<SoundKnobsDoc>,
    profile: ProfileF,
    /// DSP instructions per block left for modules (`dkprof::budget`: the block at the default margin, less the stock firmware's load). 0 where `devices/cycle-factors.json`
    /// has no entry for the device, and in the wasm build (which has no `dkprof`).
    dsp_headroom: u64,
    /// The voice terms of the selection rule (the adapter's cost of one voice, the credit for the stock voice it replaces); 0 where `dsp_headroom` is.
    voice_terms: [u64; 2],
}

impl Entry {
    /// How many tracks, from the first, can hold one of our machines. On a peer device that is the digital tracks (`[adapter.peer_audio] digital_tracks`: the
    /// others are analog and nothing of ours writes to them), else `[digikit] tracks` (0: not given).
    fn machine_tracks(&self) -> u64 {
        self.peer_layout
            .as_ref()
            .map_or(self.digikit.tracks, |p| u64::from(p.digital_tracks))
    }
}

/// The DSP budget of a device: see `Entry::dsp_headroom` and `Entry::voice_terms`.
#[cfg(not(target_arch = "wasm32"))]
fn dsp_budget(short: &str, b: &Board, voices: u64) -> (u64, [u64; 2]) {
    match (b.dsp_clock_hz, b.dsp_blocks_per_second) {
        (Some(clock), Some(blocks)) => {
            crate::budget_cli::profile_budget(short, clock, blocks, voices)
                .map_or((0, [0; 2]), |p| {
                    (p.headroom, [p.voice_adapter, p.replaced_voice])
                })
        }
        _ => (0, [0; 2]), // a device without a DSP has no headroom
    }
}
#[cfg(target_arch = "wasm32")]
fn dsp_budget(_short: &str, _b: &Board, _voices: u64) -> (u64, [u64; 2]) {
    (0, [0; 2])
}
/// The device facts of the builder commit (the services read them from `rows_info`): what the packer took from `[modules]` and
/// `[adapter.machine]` before modules declared their machines themselves. All 0 on a device without `[modules]`.
#[derive(Debug, Default)]
struct ProfileF {
    knobs: u64,
    slot_base: u64,
    clone_of: u64,
    level: u64,
    own_dsp: u64,
    tune_code: u64,
    tune_slot: u64,
    level_code: u64,
    level_knob: u64,
    /// `[modules.frame]` `mirror_base`, `group`, `gap`: the parameter table index of knob position `j` is `mirror_base + j + (j / group) * gap`
    /// (all 0 on a device without a frame).
    mirror: [u64; 3],
    slots: Vec<u64>,
    /// encoder, fader, pan, onoff, tune, play
    templates: [u64; 6],
    /// The feel of each stock row a template names (`[modules.feel]`), by row code.
    feel: Vec<FeelRowF>,
}

/// The turn rule of one role: its class, the factors of the counts and the module words of one stock unit.
#[derive(Debug)]
struct FeelRowF {
    class: patchkit_module::feel_model::FeelClass,
    mult: i64,
    coarse_mult: i64,
    word_scale: i64,
}
/// The roles a module parameter's feel is chosen by, in the order of the `DK_ROW_*` values: the templates of `PROFILE_GLYPHS`, then the sample slot (it stores through the
/// `encoder` template).
const FEEL_ROLES: [&str; 7] = ["encoder", "fader", "pan", "onoff", "tune", "play", "slot"];
/// The glyph templates a profile carries, in the order of the runtime's `Profile::tpl` (`dk_glyph` names of `[modules.templates]`).
const PROFILE_GLYPHS: [&str; 6] = ["encoder", "fader", "pan", "onoff", "tune", "play"];
/// The most knob positions a profile carries (`dk_machine` params per machine).
const PROFILE_SLOTS_MAX: usize = 8;

fn profile_facts(short: &str, model: Option<&crate::typed::DeviceModel>) -> Result<ProfileF> {
    let Some(m) = model else {
        return Ok(ProfileF::default());
    };
    let kn = &m.knobs;
    let to_machine = kn.to == "machine";
    if m.param_slots.len() > PROFILE_SLOTS_MAX {
        return Err(err!(
            "{short}: param_slots lists {}, a profile carries at most {PROFILE_SLOTS_MAX}",
            m.param_slots.len()
        ));
    }
    if m.param_slots.iter().enumerate().any(|(i, slot)| {
        *slot >= kn.count || *slot >= PROFILE_SLOTS_MAX || m.param_slots[..i].contains(slot)
    }) {
        return Err(err!(
            "{short}: param_slots must be distinct positions in the knob layout"
        ));
    }
    let mut templates = [0u64; 6];
    for (t, g) in templates.iter_mut().zip(PROFILE_GLYPHS) {
        *t = match m.templates.get(g) {
            Some(code) => *code as u64,
            None if m.frame.is_none() => 0, // this glyph has no template on the adapter
            None => return Err(err!("{short}: [modules.templates] has no `{g}`")),
        };
    }
    let feel = feel_rows(short, m)?;
    Ok(ProfileF {
        knobs: kn.count as u64,
        slot_base: kn.slot_base as u64,
        clone_of: kn.clone_of as u64,
        level: kn.level_default as u64,
        own_dsp: u64::from(kn.own_dsp),
        tune_code: if to_machine {
            kn.tune.unwrap_or(0) as u64
        } else {
            0
        },
        tune_slot: m.tune_slot.unwrap_or(0) as u64,
        level_code: if to_machine {
            kn.level.unwrap_or(0) as u64
        } else {
            0
        },
        level_knob: kn.level_knob.unwrap_or(0) as u64,
        mirror: m.frame.as_ref().map_or([0; 3], |f| {
            [f.mirror_base as u64, f.group as u64, f.gap as u64]
        }),
        slots: m.param_slots.iter().map(|&x| x as u64).collect(),
        templates,
        feel,
    })
}

/// The feel of every role a module parameter can take (`[modules.feel.roles]`), one entry for each `FEEL_ROLES` name, in that order (the order of the `DK_ROW_*` values). A
/// device with module parameters has to give each role an entry and each entry an existing class; a name that is no role is refused.
fn feel_rows(short: &str, m: &crate::typed::DeviceModel) -> Result<Vec<FeelRowF>> {
    if m.frame.is_none() {
        return Ok(vec![]);
    }
    let Some(f) = &m.feel else {
        return Err(err!("{short}: [modules.feel] is missing"));
    };
    feel_roles(short, f)
}

/// The rows of a device's `[modules.feel]`, one for each role, or the first thing wrong with it.
fn feel_roles(short: &str, f: &patchkit_module::feel_model::FeelModel) -> Result<Vec<FeelRowF>> {
    for name in f.roles.keys() {
        if !FEEL_ROLES.contains(&name.as_str()) {
            return Err(err!(
                "{short}: [modules.feel.roles.{name}] is not a role ({})",
                FEEL_ROLES.join(", ")
            ));
        }
    }
    let mut rows: Vec<FeelRowF> = vec![];
    for role in FEEL_ROLES {
        let Some(row) = f.roles.get(role) else {
            return Err(err!("{short}: [modules.feel.roles.{role}] is missing"));
        };
        let Some(class) = patchkit_module::feel_model::stock_class(&row.class) else {
            return Err(err!(
                "{short}: [modules.feel.roles.{role}] names class `{}`, which is no stock class (A, B, D, X3)",
                row.class
            ));
        };
        if [row.mult, row.coarse_mult, row.word_scale]
            .iter()
            .any(|v| i32::try_from(*v).is_err())
            || row.word_scale < 1
        {
            return Err(err!(
                "{short}: [modules.feel.roles.{role}] mult, coarse_mult and word_scale need 32-bit numbers, word_scale 1 or more"
            ));
        }
        rows.push(FeelRowF {
            class,
            mult: row.mult,
            coarse_mult: row.coarse_mult,
            word_scale: row.word_scale,
        });
    }
    Ok(rows)
}
/// A device's effect page facts (all 0 / empty on a device without run-time effect pages).
#[derive(Debug, Default)]
struct FxF {
    kit_ptr: u64,
    array_off: u64,
    page_first: u64,
    value_indices: Vec<u64>,
    template_percent: u64,
    template_bipolar: u64,
    template_mix: u64,
    kit_skew: u64,
    tail_off: u64,
    track_page: u64,
    sound_off: u64,
    sound_stride: u64,
    sound_words: u64,
    send_template: u64,
    send_indices: Vec<u64>,
}
/// A device's input facts: the backend (index into `INPUT_BACKENDS` plus 1; 0 none) and the panel's key code layout.
#[derive(Debug, Default)]
struct InputF {
    backend: u64,
    linear_channels: u64,
    button_channels: u64,
    encoders: u64,
    /// (code, channel, bit)
    exceptions: Vec<[u64; 3]>,
    /// The ids of the keys core/ui compares (`UI_KEYS` order: yes, yes2, no, right), from `[input.keys]`.
    ui_keys: [u64; 4],
    /// The flag bits of a key event (`[input.key_flags]`: press, func, repeat, release).
    key_flags: [u64; 4],
}
#[derive(Debug)]
struct SamplePoolF {
    slot_floor: u64,
    ddr_base: u64,
    ddr_bytes: u64,
    ring_r_base: u64,
}
#[derive(Debug)]
struct AdapterF {
    voices: u64,
    pitch_hw: u64,
    velocity_hw: u64,
    type_hw: Option<u64>,
    trig_hw: Option<u64>,
    record_active: Option<u64>,
    record_mark: Option<u64>,
    tune_slot: Option<u64>,
    param_slots: Vec<u64>,
    base: u64,
    stride: u64,
    group: u64,
    gap: u64,
    block_cycles: u64,
}
/// `[rows]` resolved: per block the owner, the row count and the template; the recipe; the capacity words.
#[derive(Debug, Default)]
struct RowsF {
    blocks: Vec<[u64; 3]>,
    recipe: Vec<u64>,
    caps: Vec<u64>,
}

fn rows_facts(short: &str, rows: Option<RowsDoc>, l: &DeviceLimits) -> Result<RowsF> {
    let Some(r) = rows else {
        return Ok(RowsF::default());
    };
    let device_limit = |key: &str| -> Result<u64> {
        l.find(key)
            .ok_or_else(|| err!("{short}: [rows] names {key:?}, which is no key of [limits]"))
    };
    for key in r.reservation.keys() {
        device_limit(key)?;
    }
    let limit = |key: &str| -> Result<u64> {
        let base = device_limit(key)?;
        Ok(r.reservation.get(key).copied().unwrap_or(base))
    };
    if r.block.len() != ROWS_BLOCKS
        || !(7..=ROWS_RECIPE_WORDS).contains(&r.recipe.len())
        || r.caps.len() != ROWS_CAPS
    {
        return Err(err!(
            "{short}: [rows] holds {ROWS_BLOCKS} [[rows.block]] entries, a recipe of 7 to {ROWS_RECIPE_WORDS} words and {ROWS_CAPS} caps (the platform's table has that shape)"
        ));
    }
    let blocks = r
        .block
        .iter()
        .map(|b| Ok([b.owner, b.per * limit(&b.limit)?, b.template]))
        .collect::<Result<Vec<_>>>()?;
    let caps = r
        .caps
        .iter()
        .map(|k| limit(k))
        .collect::<Result<Vec<_>>>()?;
    Ok(RowsF {
        blocks,
        recipe: r.recipe,
        caps,
    })
}

#[derive(Debug)]
struct BoardF {
    console_uart_base: u64,
    ddr_cached_base: u64,
    ddr_bytes: u64,
    ddr_uncached_alias: u64,
    esdhc_base: u64,
    dsp_clock_hz: u64,
    dsp_blocks_per_second: u64,
}
#[derive(Debug)]
struct DigikitF {
    id: u64,
    name: String,
    safe_key: u64,
    dsp_area_bytes: u64,
    dsp_tail_off: u64,
    dsp_tail_words: u64,
    keep_base: u64,
    keep_bytes: u64,
    sample_path_max: u64,
    samples_in_store: bool,
    peek: Vec<[u64; 2]>,
    tracks: u64,
    fx_track: Option<u64>,
    span_clock: u64,
    span_clock_hz: u64,
}
#[derive(Debug)]
struct StoreF {
    first: u64,
    end: u64,
    selection_sectors: u64,
    settings_sectors: u64,
    header_b: u64,
}

impl Facts {
    pub fn from_texts<'a>(texts: impl IntoIterator<Item = &'a str>) -> Result<Facts> {
        let mut docs = BTreeMap::new();
        let mut devices = BTreeMap::new();
        let texts: Vec<&str> = texts.into_iter().collect();
        let models = crate::typed::Models::from_texts(texts.iter().copied())?;
        for t in texts {
            // a sidecar file (the LED maps) has no [device]
            let table: toml::Table = toml::from_str(t)?;
            if !table.contains_key("device") {
                continue;
            }
            let d: Doc = toml::from_str(t)?;
            let short = d.device.short.clone();
            if devices
                .insert(
                    short.clone(),
                    DeviceTables {
                        tables: table_paths(&table),
                        patch_sets: d.patch_sets.clone(),
                        switches: crate::devdata::bool_switches(&table),
                    },
                )
                .is_some()
            {
                return Err(err!("two device files describe {short}"));
            }
            // only a runtime target (a file with [digikit]) has shared constants; an identity-only or patch-only device is skipped
            let Some(k) = d.digikit else {
                continue;
            };
            let (Some(b), Some(numbers), Some(cap)) = (d.board, d.limits, d.capabilities) else {
                return Err(err!(
                    "{short}: [digikit] needs [board], [limits] and [capabilities] (a runtime target)"
                ));
            };
            let l = device_limits(&short, numbers)?;
            let guard = d
                .card
                .as_ref()
                .map(|c| guard_facts(&short, c))
                .transpose()?
                .flatten();
            let s = d.card.and_then(|c| c.store);
            let dsp = cap.dsp == "sharc";
            let dsp_facts = [
                b.dsp_clock_hz,
                b.dsp_blocks_per_second,
                k.dsp_area_bytes,
                k.dsp_tail_off,
                k.dsp_tail_words,
            ];
            if dsp && dsp_facts.iter().any(|f| f.is_none()) {
                return Err(err!(
                    "{short}: [capabilities] dsp = \"sharc\" needs [board] dsp_clock_hz and dsp_blocks_per_second, and [digikit] dsp_area_bytes, dsp_tail_off and dsp_tail_words"
                ));
            }
            if !dsp && dsp_facts.iter().any(|f| f.is_some()) {
                return Err(err!(
                    "{short}: [capabilities] dsp = \"none\" forbids [board] dsp_* and [digikit] dsp_* facts"
                ));
            }
            let cap_bits = (u64::from(dsp) * DEV_HAS_DSP)
                | (u64::from(s.is_some()) * DEV_HAS_STORE)
                | (u64::from(b.esdhc_base.is_some()) * DEV_HAS_SDHC)
                | (u64::from(k.safe_key.is_some()) * DEV_HAS_SAFE_KEY);
            let samples_in_store = match cap.card.as_str() {
                "slots" => true,
                "path-fs" => false,
                other => {
                    return Err(err!(
                        "{short}: [capabilities] card = {other:?}: a digikit device is \"slots\" (samples in the store) or \"path-fs\" (the firmware's folder filesystem)"
                    ));
                }
            };
            if k.sample_path_max == 0 || k.sample_path_max > 254 {
                return Err(err!("{short}: [digikit] sample_path_max is 1 to 254"));
            }
            if k.peek.len() > PEEK_MAX {
                return Err(err!(
                    "{short}: [digikit] peek lists at most {PEEK_MAX} ranges"
                ));
            }
            if k.peek
                .iter()
                .any(|r| r[0] >= r[1] || r[0] & 3 != 0 || r[1] & 3 != 0)
            {
                return Err(err!(
                    "{short}: [digikit] peek ranges are [lo, hi) with lo < hi, both multiples of 4"
                ));
            }
            if k.keep_base & 0xfff != 0 || k.keep_bytes == 0 || k.keep_bytes & 0xfff != 0 {
                return Err(err!(
                    "{short}: [digikit] keep_base and keep_bytes must be multiples of 4 KiB"
                ));
            }
            if k.name.len() > 3 || k.name.is_empty() || !k.name.is_ascii() {
                return Err(err!(
                    "{short}: [digikit] name must be 1 to 3 ASCII characters"
                ));
            }
            check_limits(
                &short,
                &l,
                k.dsp_area_bytes.unwrap_or(0),
                &crate::sdkgen::limits_max(),
            )?;
            let keys = key_facts(&short, d.input.as_ref().map(|i| &i.keys))?;
            let click_first = click_facts(&short, d.input.as_ref())?;
            let key_labels = key_label_facts(&short, d.input.as_ref())?;
            swallowed_release_facts(&short, d.input.as_ref())?;
            let input = input_facts(&short, d.input, d.panel, &keys)?;
            let fx = fx_facts(&short, d.fx, l.get("fx_slots")?, l.get("send_slots")?)?;
            let rows = rows_facts(&short, d.rows, &l)?;
            let (adapter_machine, sample_pool, peer_layout) = match d.adapter {
                Some(a) => (a.machine, a.sample_pool, a.peer_audio),
                None => (None, None, None),
            };
            let sample_pool = sample_pool_facts(&short, sample_pool)?;
            let param_slots = d
                .modules
                .as_ref()
                .and_then(|m| m.knobs.as_ref())
                .map(|k| k.param_slots.clone())
                .unwrap_or_default();
            let frame = d.modules.and_then(|m| m.frame);
            let peer_layout = peer_layout.map(|mut p| {
                p.frame = frame.clone();
                p.param_slots = param_slots;
                p
            });
            let adapter = adapter_facts(&short, adapter_machine, frame, &b)?;
            let (dsp_headroom, voice_terms) =
                dsp_budget(&short, &b, adapter.as_ref().map_or(0, |a| a.voices));
            if docs
                .insert(
                    short.clone(),
                    Entry {
                        dsp_kind: match cap.dsp.as_str() {
                            "sharc" => "Sharc",
                            "peer" => "Peer",
                            _ => "None",
                        },
                        peer_layout,
                        board: BoardF {
                            console_uart_base: b.console_uart_base,
                            ddr_cached_base: b.ddr_cached_base,
                            ddr_bytes: b.ddr_bytes,
                            ddr_uncached_alias: b.ddr_uncached_alias,
                            esdhc_base: b.esdhc_base.unwrap_or(0),
                            dsp_clock_hz: b.dsp_clock_hz.unwrap_or(0),
                            dsp_blocks_per_second: b.dsp_blocks_per_second.unwrap_or(0),
                        },
                        digikit: DigikitF {
                            id: k.id,
                            name: k.name,
                            safe_key: k.safe_key.unwrap_or(0),
                            dsp_area_bytes: k.dsp_area_bytes.unwrap_or(0),
                            dsp_tail_off: k.dsp_tail_off.unwrap_or(0),
                            dsp_tail_words: k.dsp_tail_words.unwrap_or(0),
                            keep_base: k.keep_base,
                            keep_bytes: k.keep_bytes,
                            sample_path_max: k.sample_path_max,
                            samples_in_store,
                            peek: k.peek,
                            tracks: k.tracks,
                            fx_track: k.fx_track,
                            span_clock: k.span_clock,
                            span_clock_hz: k.span_clock_hz,
                        },
                        store: s.map(|s| StoreF {
                            first: s.first_sector,
                            end: s.end_sector,
                            selection_sectors: s.selection_sectors,
                            settings_sectors: s.settings_sectors,
                            header_b: s.header_b_sector,
                        }),
                        caps: cap_bits,
                        limits: l,
                        adapter,
                        sample_pool,
                        guard,
                        input,
                        keys,
                        click_first,
                        no_led: 0,
                        lit_keys: Vec::new(),
                        mirror: d.machines.as_ref().and_then(|m| m.mirror),
                        native_words: d.machines.map_or_else(Vec::new, |m| m.native_words),
                        key_labels,
                        panel_codes: BTreeMap::new(),
                        fx,
                        rows,
                        sound_knobs: d.sound_knobs,
                        profile: profile_facts(&short, models.by_device.get(&short))?,
                        dsp_headroom,
                        voice_terms,
                    },
                )
                .is_some()
            {
                return Err(err!("two device files describe {short}"));
            }
        }
        Ok(Facts { docs, devices })
    }

    /// The logical key names in the order of their numbers: `[keys] order` of sdk/decl (`DK_KEY_NONE` is 0, the names follow from 1). A device file may use only
    /// these names; the list is the ABI and never renumbers.
    pub fn key_names(&self) -> Result<Vec<String>> {
        let names = crate::sdkgen::key_order();
        for (dev, e) in &self.docs {
            if let Some(n) = e.keys.keys().find(|n| !names.contains(n)) {
                return Err(err!(
                    "{dev}: [input.keys] {n}: not a name of [keys] order in sdk/decl (add it at the end of that list)"
                ));
            }
        }
        let slots = key_slots()?;
        if names.len() >= slots {
            return Err(err!(
                "[keys] order of sdk/decl lists {} names, the tables hold {} (DEV_KEYS of core/runtime/abi.toml)",
                names.len(),
                slots - 1
            ));
        }
        Ok(names)
    }

    /// The panel code of each logical key of `dev`, indexed by the key's number (`DEV_KEYS` entries; a key the device lacks is 0).
    fn key_codes(&self, dev: &str) -> Result<Vec<u64>> {
        let mut out = vec![0; key_slots()?];
        if let Some(e) = self.docs.get(dev) {
            for (i, n) in self.key_names()?.iter().enumerate() {
                out[i + 1] = e.keys.get(n).copied().unwrap_or(0);
            }
        }
        Ok(out)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn from_dir(dir: &std::path::Path) -> Result<Facts> {
        let mut texts = vec![];
        let mut paths = vec![];
        if let Ok(rd) = std::fs::read_dir(dir) {
            paths = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
            paths.sort();
        }
        paths.retain(|p| p.extension().is_some_and(|e| e == "toml"));
        for p in &paths {
            texts.push(std::fs::read_to_string(p).map_err(|e| err!("{}: {e}", p.display()))?);
        }
        let mut facts = Facts::from_texts(texts.iter().map(|s| s.as_str()))?;
        // a device file's LED table is its sidecar `<name>-leds.toml`, which names no device itself
        for (path, text) in paths.iter().zip(&texts) {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            let Some(at) = paths.iter().position(|p| {
                p.file_stem()
                    .is_some_and(|s| *s.to_string_lossy() == format!("{stem}-leds"))
            }) else {
                continue;
            };
            let table: toml::Table = toml::from_str(text)?;
            let short = table
                .get("device")
                .and_then(|d| d.get("short"))
                .and_then(|s| s.as_str());
            if let Some(device) = short.and_then(|short| facts.docs.get_mut(short)) {
                device.no_led = crate::led_table::led_id(&texts[at], "NO")?;
                let keys = crate::led_table::panel_keys(&texts[at])?;
                device.panel_codes = keys.codes;
                device.lit_keys = keys.lit;
            }
        }
        Ok(facts)
    }
}

/// A device's capacity limits against the contract maxima of `sdk/decl` `[limits.max]`: a value above its maximum is refused, and no
/// limit is 0 where the runtime needs at least one (a device without page rows says `page_rows = 0`).
fn check_limits(
    short: &str,
    l: &DeviceLimits,
    dsp_area_bytes: u64,
    max: &crate::sdkgen::LimitsMax,
) -> Result<()> {
    let numbers = l.iter().map(|(name, v)| (name, name, v)).chain([(
        "[digikit] dsp_area_bytes",
        "dsp_area_bytes",
        dsp_area_bytes,
    )]);
    for (shown, name, v) in numbers {
        let Some(m) = crate::sdkgen::limits_max_value(max, name) else {
            continue;
        };
        if v > m {
            let shown = match shown.starts_with('[') {
                true => shown.to_string(),
                false => format!("[limits] {shown}"),
            };
            return Err(err!(
                "{short}: {shown} is {v}, above the contract maximum {m} of sdk/decl [limits.max]"
            ));
        }
    }
    if l.get("modules")? == 0 {
        return Err(err!("{short}: [limits] modules must be at least 1"));
    }
    let (rows, slots) = (l.get("send_rows")?, l.get("send_slots")?);
    if rows < slots {
        return Err(err!(
            "{short}: [limits] send_rows ({rows}) is below send_slots ({slots}): a send cell needs a parameter row"
        ));
    }
    Ok(())
}

/// Parameter slots a machine can have (the contract's `DK_MAX_PARAMS`).
const ADM_SLOTS: usize = 8;
/// The `ADM_PARAM_SLOT*` value of a parameter without a slot.
const ADM_NO_SLOT: i64 = 255;

/// The input backends core/input has code for. A device file names one in `[input] backend`; a new device with the same panel path needs
/// only that line, a different path adds a backend here and in core/input.
pub const INPUT_BACKENDS: [&str; 1] = ["panel-uart"];
/// The most exceptions to the linear key codes a device file may list.
const PANEL_EXC_MAX: usize = 8;
/// Entries of `[fx] send_indices` the generated files carry (the cells of the send page; the contract maximum of `send_slots`).
const FX_SEND_MAX: usize = 2;
/// Entries of `[fx] value_indices` the generated files carry (`DK_FX_MAX` effects of 8 values).
const FX_VALUES_MAX: usize = 32;

/// Check `[fx]`: a multiple of 8 distinct indices (below 256), enough for the device's effect slots.
fn fx_facts(short: &str, f: Option<FxDoc>, fx_slots: u64, send_slots: u64) -> Result<FxF> {
    let Some(f) = f else {
        return Ok(FxF::default());
    };
    let n = f.value_indices.len();
    if n % 8 != 0 || n > FX_VALUES_MAX || (n as u64) < 8 * fx_slots {
        return Err(err!(
            "{short}: [fx] value_indices must list a multiple of 8 indices, at least 8 for each of the {fx_slots} effect slots, at most {FX_VALUES_MAX}"
        ));
    }
    // the send page: a device that has one lists an index (a Sound array index below 256, distinct) for each of its send slots
    if f.track_page != 0 {
        let mut seen = std::collections::BTreeSet::new();
        if (f.send_indices.len() as u64) < send_slots
            || f.send_indices.len() > FX_SEND_MAX
            || f.send_indices.iter().any(|i| *i > 255 || !seen.insert(*i))
            || f.sound_stride == 0
            || f.sound_off + 16 * f.sound_stride > f.array_off
            || f.send_template > 0xffff
        {
            return Err(err!(
                "{short}: [fx] send_indices must list at least [limits] send_slots ({send_slots}) and at most {FX_SEND_MAX} distinct numbers below 256; send_template a parameter code; the 16 Sound objects (sound_off, sound_stride) end before array_off"
            ));
        }
    } else if !f.send_indices.is_empty() {
        return Err(err!("{short}: [fx] send_indices needs track_page"));
    }
    let mut seen = std::collections::BTreeSet::new();
    if f.value_indices.iter().any(|i| *i > 255 || !seen.insert(*i)) {
        return Err(err!(
            "{short}: [fx] value_indices are distinct numbers below 256"
        ));
    }
    if f.page_first == 0 || f.page_first > 255 || f.array_off & 1 != 0 || f.kit_ptr & 3 != 0 {
        return Err(err!(
            "{short}: [fx] page_first is 1 to 255, array_off is even and kit_ptr a multiple of 4"
        ));
    }
    if f.tail_off & 1 != 0 || f.tail_off > 0xffff || f.kit_skew > 0xffff {
        return Err(err!(
            "{short}: [fx] tail_off is even and kit_skew is a byte offset in the kit object"
        ));
    }
    for (name, t) in [
        ("template_percent", f.template_percent),
        ("template_bipolar", f.template_bipolar),
        ("template_mix", f.template_mix),
    ] {
        if t > 0xffff {
            return Err(err!("{short}: [fx] {name} is a parameter code"));
        }
    }
    Ok(FxF {
        kit_ptr: f.kit_ptr,
        array_off: f.array_off,
        page_first: f.page_first,
        value_indices: f.value_indices,
        template_percent: f.template_percent,
        template_bipolar: f.template_bipolar,
        template_mix: f.template_mix,
        kit_skew: f.kit_skew,
        tail_off: f.tail_off,
        track_page: f.track_page,
        sound_off: f.sound_off,
        sound_stride: f.sound_stride,
        sound_words: f.sound_words,
        send_template: f.send_template,
        send_indices: f.send_indices,
    })
}

/// The logical keys of `[input.keys]`: a name is capital letters, digits and `_` (it becomes `DK_KEY_<name>`), a code is 1 to 255 and names one key.
fn key_facts(short: &str, keys: Option<&BTreeMap<String, u64>>) -> Result<BTreeMap<String, u64>> {
    let Some(keys) = keys else {
        return Ok(BTreeMap::new());
    };
    let mut seen: BTreeMap<u64, &str> = BTreeMap::new();
    for (name, code) in keys {
        let ok = name.starts_with(|c: char| c.is_ascii_uppercase())
            && name
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
        if !ok {
            return Err(err!(
                "{short}: [input.keys] {name:?}: a name is capital letters, digits and _, starting with a letter"
            ));
        }
        if !(1..=255).contains(code) {
            return Err(err!(
                "{short}: [input.keys] {name} = {code}: a code is 1 to 255"
            ));
        }
        if let Some(other) = seen.insert(*code, name) {
            return Err(err!(
                "{short}: [input.keys] {other} and {name} have the same code {code}"
            ));
        }
    }
    Ok(keys.clone())
}

/// The key id of encoder A's push: `[input.click] first_encoder`, the one field for every device. The ids of B to H follow. 0: the device has none.
fn click_facts(short: &str, input: Option<&InputDoc>) -> Result<u64> {
    let first = input
        .and_then(|i| i.click.as_ref())
        .map_or(0, |c| c.first_encoder);
    if first != 0 && !(1..=247).contains(&first) {
        return Err(err!(
            "{short}: the encoder click ids {first} to {} must be codes 1 to 255",
            first + 7
        ));
    }
    Ok(first)
}

/// The longest printed name of a key: the texts of the shortcuts have room for the longest logical name, `LEVEL PUSH`.
const KEY_LABEL_MAX: usize = 10;

/// `[input.key_labels]`: the key is a name of `[keys] order`, the label is what a panel can print and differs from that name, and no two keys of the device read the same.
fn key_label_facts(short: &str, input: Option<&InputDoc>) -> Result<BTreeMap<String, String>> {
    let Some(input) = input else {
        return Ok(BTreeMap::new());
    };
    let order = crate::sdkgen::key_order();
    for (name, label) in &input.key_labels {
        let printable = (1..=KEY_LABEL_MAX).contains(&label.len())
            && label
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == ' ');
        if !order.contains(name) || !printable || label == name {
            return Err(err!(
                "{short}: [input.key_labels] {name} = {label:?}: a name of [keys] order, and at most {KEY_LABEL_MAX} capitals, digits and spaces that differ from it"
            ));
        }
    }
    let mut seen: BTreeMap<&str, &str> = BTreeMap::new();
    for name in &order {
        let label = input.key_labels.get(name).unwrap_or(name);
        if let Some(other) = seen.insert(label, name) {
            return Err(err!(
                "{short}: [input.key_labels] {other} and {name} both read {label}"
            ));
        }
    }
    Ok(input.key_labels.clone())
}

/// `[input.swallowed_release]` names two keys of `[input.keys]`: a name the device lacks is refused.
fn swallowed_release_facts(short: &str, input: Option<&InputDoc>) -> Result<()> {
    let Some(input) = input else { return Ok(()) };
    let Some(chord) = &input.swallowed_release else {
        return Ok(());
    };
    for name in [&chord.held, &chord.key] {
        if !input.keys.contains_key(name) {
            return Err(err!(
                "{short}: [input.swallowed_release] {name:?} is not a key of [input.keys]"
            ));
        }
    }
    Ok(())
}

/// The entries of the key table: index 0 is `DK_KEY_NONE`, then one for each logical key name (`DEV_KEYS` of core/runtime/abi.toml: the one definition).
fn key_slots() -> Result<usize> {
    abi_consts()?
        .get("DEV_KEYS")
        .map(|v| *v as usize)
        .ok_or_else(|| err!("core/runtime/abi.toml has no DEV_KEYS"))
}

fn input_facts(
    short: &str,
    i: Option<InputDoc>,
    p: Option<PanelDoc>,
    keys: &BTreeMap<String, u64>,
) -> Result<InputF> {
    let Some(i) = i else {
        return Ok(InputF::default());
    };
    let Some(backend) = INPUT_BACKENDS.iter().position(|b| *b == i.backend) else {
        return Err(err!(
            "{short}: [input] backend {:?} is not one of {INPUT_BACKENDS:?}",
            i.backend
        ));
    };
    let Some(p) = p else {
        return Err(err!("{short}: [input] needs a [panel] (the key codes)"));
    };
    if p.exceptions.len() > PANEL_EXC_MAX {
        return Err(err!(
            "{short}: [panel.exceptions] lists at most {PANEL_EXC_MAX} codes"
        ));
    }
    if p.linear_channels > p.button_channels
        || p.button_channels > 16
        || p.encoders == 0
        || p.encoders > 16
    {
        return Err(err!(
            "{short}: [panel] linear_channels <= button_channels <= 16 and encoders 1 to 16"
        ));
    }
    let mut exceptions = vec![];
    for (code, [ch, bit]) in &p.exceptions {
        let code: u64 = code
            .parse()
            .map_err(|_| err!("{short}: [panel.exceptions] key {code:?} is not a code"))?;
        if code <= p.linear_channels * 8
            || *bit > 7
            || *ch < p.linear_channels
            || *ch >= p.button_channels
        {
            return Err(err!(
                "{short}: [panel.exceptions] {code} = [{ch}, {bit}]: a code above the linear ones, on a channel after them and below button_channels, bit 0 to 7"
            ));
        }
        exceptions.push([code, *ch, *bit]);
    }
    let Some(f) = &i.key_flags else {
        return Err(err!(
            "{short}: [input] needs [input.key_flags] (press, func, repeat and release: bit numbers of the key event's flags word)"
        ));
    };
    let key_flags = [f.press, f.func, f.repeat, f.release];
    for (n, (what, bit)) in ["press", "func", "repeat", "release"]
        .iter()
        .zip(key_flags)
        .enumerate()
    {
        if bit >= 32 {
            return Err(err!(
                "{short}: [input.key_flags] {what} = {bit}: a bit number of the 32-bit flags word, 0 to 31"
            ));
        }
        if let Some(other) = key_flags[..n].iter().position(|b| *b == bit) {
            return Err(err!(
                "{short}: [input.key_flags] {what} and {} are both bit {bit}",
                ["press", "func", "repeat", "release"][other]
            ));
        }
    }
    let mut ui_keys = [0u64; 4];
    // A device that names keys names the four that core/ui needs: it compares the ids of the key events with them.
    if !keys.is_empty() {
        for (slot, (_, name)) in UI_KEYS.iter().enumerate() {
            let Some(id) = keys.get(*name) else {
                return Err(err!(
                    "{short}: [input.keys] has no {name}: core/ui needs YES, NO, RIGHT and LEVEL_PUSH (the second YES key)"
                ));
            };
            ui_keys[slot] = *id;
        }
    }
    Ok(InputF {
        ui_keys,
        key_flags,
        backend: backend as u64 + 1,
        linear_channels: p.linear_channels,
        button_channels: p.button_channels,
        encoders: p.encoders,
        exceptions,
    })
}

/// Check `[adapter.machine]` and join it with `[modules.frame]` and the block length of `[board]`.
fn adapter_facts(
    short: &str,
    m: Option<AdapterMachine>,
    f: Option<FrameDoc>,
    b: &Board,
) -> Result<Option<AdapterF>> {
    let Some(m) = m else {
        return Ok(None);
    };
    let one_of = |what: &str, v: &str, ok: &[&str]| -> Result<()> {
        if ok.contains(&v) {
            Ok(())
        } else {
            Err(err!(
                "{short}: [adapter.machine] {what} is {v:?}, expected one of {ok:?}"
            ))
        }
    };
    one_of("voice_unit", &m.voice_unit, &["track", "slot"])?;
    one_of("type_source", &m.type_source, &["cache", "frame"])?;
    one_of("note_on", &m.note_on, &["record", "trig-edge"])?;
    one_of("pair", &m.pair, &["copy-even", "none"])?;
    let need = |what: &str, v: Option<u64>, when: &str| -> Result<()> {
        if v.is_some() {
            Ok(())
        } else {
            Err(err!(
                "{short}: [adapter.machine] {what} is needed for {when}"
            ))
        }
    };
    if m.note_on == "record" {
        need("record_active", m.record_active, "note_on = \"record\"")?;
        need("record_mark", m.record_mark, "note_on = \"record\"")?;
    }
    if m.note_on == "trig-edge" {
        need("trig_hw", m.trig_hw, "note_on = \"trig-edge\"")?;
    }
    if m.type_source == "frame" {
        need("type_hw", m.type_hw, "type_source = \"frame\"")?;
    }
    if m.param_slots.len() > ADM_SLOTS {
        return Err(err!(
            "{short}: [adapter.machine] param_slots lists at most {ADM_SLOTS} slots"
        ));
    }
    if m.param_slots
        .iter()
        .chain(&m.reserved_slots)
        .any(|s| *s >= ADM_SLOTS as u64)
    {
        return Err(err!(
            "{short}: [adapter.machine] param_slots and reserved_slots are knob positions 0 to {}",
            ADM_SLOTS - 1
        ));
    }
    if m.param_slots.iter().any(|s| m.reserved_slots.contains(s)) {
        return Err(err!(
            "{short}: [adapter.machine] a slot is in both param_slots and reserved_slots"
        ));
    }
    if m.voices == 0 || m.voices > 16 {
        return Err(err!("{short}: [adapter.machine] voices is 1 to 16"));
    }
    let f = f.ok_or_else(|| err!("{short}: [adapter.machine] needs [modules.frame]"))?;
    Ok(Some(AdapterF {
        voices: m.voices,
        pitch_hw: m.pitch_hw,
        velocity_hw: m.velocity_hw,
        type_hw: m.type_hw,
        trig_hw: m.trig_hw,
        record_active: m.record_active,
        record_mark: m.record_mark,
        tune_slot: m.tune_slot,
        param_slots: m.param_slots,
        base: f.base,
        stride: f.stride,
        group: f.group.unwrap_or(0),
        gap: f.gap.unwrap_or(0),
        block_cycles: b
            .dsp_clock_hz
            .zip(b.dsp_blocks_per_second)
            .and_then(|(c, n)| block_cycles(c, n))
            .ok_or_else(|| err!("{short}: [adapter.machine] needs [board] dsp_clock_hz and dsp_blocks_per_second"))?,
    }))
}

/// Check `[adapter.sample_pool]`: a stock slot floor or a DDR range of the DSP's DDR, not both.
fn sample_pool_facts(short: &str, p: Option<AdapterSamplePool>) -> Result<Option<SamplePoolF>> {
    let Some(p) = p else {
        return Ok(None);
    };
    if p.slot_floor != 0 && (p.slot_floor > 0x3ff || p.slot_floor & 0x7f == 0) {
        return Err(err!(
            "{short}: [adapter.sample_pool] slot_floor is 0 or a stock slot 1 to 0x3ff that is not a multiple of 0x80"
        ));
    }
    if (p.ddr_base == 0) != (p.ddr_bytes == 0) {
        return Err(err!(
            "{short}: [adapter.sample_pool] ddr_base and ddr_bytes are both 0 or both set"
        ));
    }
    if p.ddr_bytes != 0 {
        if p.ddr_base & 0xfff != 0
            || p.ddr_bytes & 0xfff != 0
            || p.ddr_base < DSP_DDR_BASE
            || p.ddr_base
                .checked_add(p.ddr_bytes)
                .is_none_or(|e| e > 0x1_0000_0000)
        {
            return Err(err!(
                "{short}: [adapter.sample_pool] the DDR range must be 4 KiB aligned, in the DSP's DDR (from 0x80000000) and below 4 GiB"
            ));
        }
    }
    if p.ddr_bytes != 0
        && (p.ddr_base < SAMPLE_POOL_STOCK_END || p.ddr_base + p.ddr_bytes > DSP_DDR_END)
    {
        return Err(err!(
            "{short}: [adapter.sample_pool] the DDR range must start at or above 0x80531000 (the end of the stock writes seen, finding 106) and end at or below 0xa0000000 (the DSP's NW32 alias)"
        ));
    }
    if p.slot_floor != 0 && p.ddr_bytes != 0 {
        return Err(err!(
            "{short}: [adapter.sample_pool] a device borrows the stock pool or owns a range, not both"
        ));
    }
    if p.ring_r_base != 0 {
        let end = p.ring_r_base.checked_add(RING_R_BYTES);
        let overlaps = p.ddr_bytes != 0
            && p.ring_r_base < p.ddr_base + p.ddr_bytes
            && p.ddr_base < p.ring_r_base + RING_R_BYTES;
        if p.ring_r_base & 0xfff != 0
            || p.ring_r_base < SAMPLE_POOL_STOCK_END
            || end.is_none_or(|e| e > DSP_DDR_END)
        {
            return Err(err!(
                "{short}: [adapter.sample_pool] ring_r_base must be 4 KiB aligned, start at or above 0x80531000 (the end of the stock writes seen, finding 106) and end at or below 0xa0000000"
            ));
        }
        if overlaps {
            return Err(err!(
                "{short}: [adapter.sample_pool] the 512 KiB of the R rings at ring_r_base overlap the pool range (ddr_base, ddr_bytes)"
            ));
        }
    }
    Ok(Some(SamplePoolF {
        slot_floor: p.slot_floor,
        ddr_base: p.ddr_base,
        ddr_bytes: p.ddr_bytes,
        ring_r_base: p.ring_r_base,
    }))
}

/// The first byte of the DSP's DDR in its physical byte addresses (docs/findings/99). It is not the ColdFire's DDR of `[board]`.
const DSP_DDR_BASE: u64 = 0x8000_0000;
/// The end of the DSP's DDR that the NW32 alias reaches (physical 0xa0000000).
const DSP_DDR_END: u64 = 0xa000_0000;
/// The R rings of the stereo machines: 16 rings of 32 KiB, like the stock rings (finding 106) but in the DSP's own DDR range.
const RING_R_BYTES: u64 = 16 * 0x8000;
/// The end of the last stock write seen in the DSP's DDR (finding 106 canary map): a range the adapter owns starts at or above it.
const SAMPLE_POOL_STOCK_END: u64 = 0x8053_1000;

/// The `SP_*` constants of one device: what the stock pool adapter reads.
fn sample_pool_constants(p: &SamplePoolF) -> Vec<C> {
    vec![c(
        "SP_SLOT_FLOOR",
        p.slot_floor,
        "[adapter.sample_pool] slot_floor (lowest stock slot the adapter takes; 0: not used)",
    )]
}

/// The DSP's memory range of one device, in the ColdFire's byte addresses.
fn dsp_memory_constants(p: &SamplePoolF) -> Vec<C> {
    vec![
        c(
            "DSP_MEMORY_BASE",
            p.ddr_base,
            "[adapter.sample_pool] ddr_base (reserved DDR range; 0: not used)",
        ),
        c(
            "DSP_MEMORY_BYTES",
            p.ddr_bytes,
            "[adapter.sample_pool] ddr_bytes",
        ),
    ]
}

/// The most rows of the card guard's allow-list (the generated table has this many slots).
pub const GUARD_MAX: usize = 8;
const GUARD_FIRST: [&str; GUARD_MAX] = [
    "CG_FIRST_0",
    "CG_FIRST_1",
    "CG_FIRST_2",
    "CG_FIRST_3",
    "CG_FIRST_4",
    "CG_FIRST_5",
    "CG_FIRST_6",
    "CG_FIRST_7",
];
const GUARD_END: [&str; GUARD_MAX] = [
    "CG_END_0", "CG_END_1", "CG_END_2", "CG_END_3", "CG_END_4", "CG_END_5", "CG_END_6", "CG_END_7",
];
const GUARD_WHO: [&str; GUARD_MAX] = [
    "CG_WHO_0", "CG_WHO_1", "CG_WHO_2", "CG_WHO_3", "CG_WHO_4", "CG_WHO_5", "CG_WHO_6", "CG_WHO_7",
];

/// The class of a writer. `Stock`: every caller of the eMMC write and erase but the runtime's raw card write. `Runtime`: that raw write.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Who {
    Stock = 0,
    Runtime = 1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GuardRow {
    who: Who,
    first: u64,
    end: u64,
}

#[derive(Debug)]
struct GuardF {
    enabled: bool,
    /// Sorted by start, touching rows of one class merged.
    rows: Vec<GuardRow>,
}

/// The allow-list of a device and its checks (a failing check is an error of `patchkit gen`, not of a test):
/// - at most [`GUARD_MAX`] rows, each `first < end`, `who` is `stock` or `runtime`;
/// - the `runtime` rows lie inside `[card.store]` and together are the whole store; no `stock` row touches the store or a `runtime` row;
/// - every `[card]` item (header, table, each pool, each region, the path filesystem) lies inside one `stock` row: a row that is too tight would
///   make a stock save or a FORMAT fail.
fn guard_facts(short: &str, card: &Card) -> Result<Option<GuardF>> {
    let Some(g) = &card.guard else {
        return Ok(None);
    };
    let bad = |m: String| Err(err!("{short}: [card.guard] {m}"));
    let Some(store) = &card.store else {
        return bad("needs [card.store]: the guard protects the store".into());
    };
    let mut rows: Vec<GuardRow> = if g.row.is_empty() {
        vec![
            GuardRow {
                who: Who::Stock,
                first: 0,
                end: store.first_sector,
            },
            GuardRow {
                who: Who::Runtime,
                first: store.first_sector,
                end: store.end_sector,
            },
        ]
    } else {
        let mut v = vec![];
        for r in &g.row {
            let who = match r.who.as_str() {
                "stock" => Who::Stock,
                "runtime" => Who::Runtime,
                other => return bad(format!("row who = {other:?} is \"stock\" or \"runtime\"")),
            };
            v.push(GuardRow {
                who,
                first: r.first,
                end: r.end,
            });
        }
        v
    };
    if rows.iter().any(|r| r.first >= r.end || r.end > 0xFFFF_FFFF) {
        return bad(
            "every row needs first < end <= 0xFFFFFFFF (rows are 32-bit sector numbers)".into(),
        );
    }
    rows.sort_by_key(|r| (r.first, r.end));
    // merge touching or overlapping rows of one class
    let mut merged: Vec<GuardRow> = vec![];
    for r in rows {
        match merged
            .iter_mut()
            .find(|m| m.who == r.who && r.first <= m.end && m.first <= r.end)
        {
            Some(m) => {
                m.first = m.first.min(r.first);
                m.end = m.end.max(r.end);
            }
            None => merged.push(r),
        }
    }
    merged.sort_by_key(|r| (r.first, r.end));
    if merged.len() > GUARD_MAX {
        return bad(format!(
            "at most {GUARD_MAX} rows (after merging touching rows of one class)"
        ));
    }
    let (store_first, store_end) = (store.first_sector, store.end_sector);
    let runtime: Vec<&GuardRow> = merged.iter().filter(|r| r.who == Who::Runtime).collect();
    if runtime.len() != 1 || runtime[0].first != store_first || runtime[0].end != store_end {
        return bad(format!(
            "the runtime rows must together be the store [{store_first:#x}, {store_end:#x})"
        ));
    }
    for (i, a) in merged.iter().enumerate() {
        for b in &merged[i + 1..] {
            if a.end > b.first && a.first < b.end {
                return bad(format!(
                    "rows [{:#x}, {:#x}) and [{:#x}, {:#x}) overlap",
                    a.first, a.end, b.first, b.end
                ));
            }
        }
        if a.who == Who::Stock && a.end > store_first && a.first < store_end {
            return bad(format!(
                "the stock row [{:#x}, {:#x}) reaches the store",
                a.first, a.end
            ));
        }
    }
    let stock: Vec<&GuardRow> = merged.iter().filter(|r| r.who == Who::Stock).collect();
    let inside = |first: u64, end: u64| stock.iter().any(|r| r.first <= first && end <= r.end);
    let mut items: Vec<(String, u64, u64)> = vec![];
    if let Some(h) = card.header_sector {
        items.push(("header_sector".into(), h, h + 1));
    }
    if let Some(t) = card.table_sector {
        items.push(("table_sector".into(), t, t + 1));
    }
    for (name, p) in &card.pools {
        items.push((
            format!("pools.{name}"),
            p.base_sector,
            p.base_sector + p.slots * p.stride_sectors,
        ));
    }
    for (i, r) in card.regions.iter().enumerate() {
        items.push((format!("regions[{i}]"), r.sector, r.sector + r.sectors));
    }
    if let Some(f) = &card.path_fs {
        items.push(("path_fs".into(), f.superblock_sector, f.end_sector));
    }
    for (name, first, end) in items {
        if !inside(first, end) {
            return bad(format!(
                "[card] {name} [{first:#x}, {end:#x}) is not inside one stock row: a stock save or FORMAT would be refused"
            ));
        }
    }
    Ok(Some(GuardF {
        enabled: g.enabled,
        rows: merged,
    }))
}

/// The `CG_*` constants of one device (core/card-guard): the rows, 0 in the slots that are not used.
fn guard_constants(g: &GuardF) -> Vec<C> {
    let mut v = vec![c(
        "CG_N",
        g.rows.len() as u64,
        "[card.guard] rows after merging",
    )];
    for i in 0..GUARD_MAX {
        let r = g.rows.get(i);
        v.push(c(
            GUARD_FIRST[i],
            r.map_or(0, |r| r.first),
            "row first sector",
        ));
        v.push(c(
            GUARD_END[i],
            r.map_or(0, |r| r.end),
            "row end sector (exclusive)",
        ));
        v.push(c(
            GUARD_WHO[i],
            r.map_or(0, |r| r.who as u64),
            "row writer class: 0 stock, 1 runtime",
        ));
    }
    v
}

/// The DSP's view of the same range: the NW32 word address of its first byte and its size in 4 KiB pages.
fn dsp_memory_dsp_constants(p: &SamplePoolF) -> Vec<C> {
    vec![
        c(
            "DSP_MEMORY_BASE_NW32",
            0x1000_0000 + (p.ddr_base - DSP_DDR_BASE) / 4,
            "NW32 word address of ddr_base (0x10000000 + (ddr_base - 0x80000000) / 4)",
        ),
        c(
            "DSP_MEMORY_PAGES",
            p.ddr_bytes / 4096,
            "[adapter.sample_pool] ddr_bytes in 4 KiB pages: the page index of a wire tag must be below it",
        ),
    ]
}

const ADM_SLOT_NAMES: [&str; ADM_SLOTS] = [
    "ADM_PARAM_SLOT0",
    "ADM_PARAM_SLOT1",
    "ADM_PARAM_SLOT2",
    "ADM_PARAM_SLOT3",
    "ADM_PARAM_SLOT4",
    "ADM_PARAM_SLOT5",
    "ADM_PARAM_SLOT6",
    "ADM_PARAM_SLOT7",
];

/// The `ADM_*` constants of one device (what the machine adapter's assembly needs; names absent on a device are not written).
fn adapter_constants(a: &AdapterF) -> Vec<C> {
    let p = |name, value: u64, note| c(name, value, note);
    let mut v = vec![
        p("ADM_VOICES", a.voices, "[adapter.machine] voices"),
        p(
            "ADM_PITCH_HW",
            a.pitch_hw,
            "[adapter.machine] pitch_hw (frame halfword of voice 0's pitch, note << 8; voice n is + n)",
        ),
        p(
            "ADM_VELOCITY_HW",
            a.velocity_hw,
            "[adapter.machine] velocity_hw (frame halfword of voice 0's velocity, velocity << 8; voice n is + n)",
        ),
    ];
    if let Some(x) = a.type_hw {
        v.push(p(
            "ADM_TYPE_HW",
            x,
            "[adapter.machine] type_hw (frame halfword of slot 0's machine type; slot n is + n)",
        ));
    }
    if let Some(x) = a.trig_hw {
        v.push(p(
            "ADM_TRIG_HW",
            x,
            "[adapter.machine] trig_hw (frame halfword whose bit n is slot n's trig)",
        ));
    }
    if let Some(x) = a.record_active {
        v.push(p(
            "ADM_RECORD_ACTIVE",
            x,
            "[adapter.machine] record_active (byte offset in the voice record)",
        ));
    }
    if let Some(x) = a.record_mark {
        v.push(p(
            "ADM_RECORD_MARK",
            x,
            "[adapter.machine] record_mark (byte offset in the voice record)",
        ));
    }
    if let Some(x) = a.tune_slot {
        v.push(p(
            "ADM_TUNE_SLOT",
            x,
            "[adapter.machine] tune_slot (knob position of the stock tune, folded into the pitch)",
        ));
    }
    v.extend([
        p(
            "ADM_PARAM_BASE",
            a.base,
            "[modules.frame] base (halfword of knob 0 of voice 0)",
        ),
        p(
            "ADM_PARAM_STRIDE",
            a.stride,
            "[modules.frame] stride (halfwords from one voice's knobs to the next)",
        ),
        p(
            "ADM_PARAM_GROUP",
            a.group,
            "[modules.frame] group (knobs per group; 0: no groups)",
        ),
        p(
            "ADM_PARAM_GAP",
            a.gap,
            "[modules.frame] gap (halfwords between groups)",
        ),
        p(
            "ADM_NPARAM_SLOTS",
            a.param_slots.len() as u64,
            "[adapter.machine] param_slots: number of knob positions for module parameters",
        ),
    ]);
    for (i, name) in ADM_SLOT_NAMES.iter().enumerate() {
        v.push(C {
            name: *name,
            value: a.param_slots.get(i).map_or(ADM_NO_SLOT, |s| *s as i64),
            note: "[adapter.machine] param_slots: knob position of module parameter i (255: none)",
        });
    }
    v.push(p(
        "ADM_BLOCK_CYCLES",
        a.block_cycles,
        "[board] dsp_clock_hz / dsp_blocks_per_second, rounded (DSP_BLOCK_CYCLES)",
    ));
    v
}

/// Ranges of RAM the PEEK command may read, at most (a device lists fewer; the rest are 0, 0).
const PEEK_MAX: usize = 4;

struct C {
    name: &'static str,
    value: i64,
    note: &'static str,
}

fn c(name: &'static str, value: u64, note: &'static str) -> C {
    C {
        name,
        value: value as i64,
        note,
    }
}

/// The run-time machine type range of a device: `dynamic_first ..= last` of `core/rows` types.toml.
pub fn dyn_range(lib: &Library, dev: &str) -> Result<(i64, i64)> {
    let d = lib
        .get("core/rows")
        .and_then(|m| m.alloc.get("machines"))
        .and_then(|a| a.devices.get(dev))
        .ok_or_else(|| err!("{dev}: no allocation table (core/rows types.toml)"))?;
    let first = d
        .dynamic_first
        .ok_or_else(|| err!("{dev}: types.toml has no dynamic_first"))?;
    Ok((first, d.last))
}

/// The number of stock machine types of a device: `stock_types` of `core/rows` types.toml.
pub fn stock_types(lib: &Library, dev: &str) -> Result<i64> {
    lib.get("core/rows")
        .and_then(|m| m.alloc.get("machines"))
        .and_then(|a| a.devices.get(dev))
        .and_then(|d| d.stock_types)
        .ok_or_else(|| err!("{dev}: types.toml has no stock_types"))
}

/// The constants of one device.
fn constants(lib: &Library, dev: &str, e: &Entry) -> Result<Vec<C>> {
    let has_dsp = e.caps & DEV_HAS_DSP != 0;
    // run-time machine types exist where the DSP does, and on a device whose image reserves machine rows (`[rows]`
    // reservation or limit of `machine_rows`, the first capacity word): the peer-CPU device's rows image
    let reserved_types = e.rows.caps.first().copied().unwrap_or(0);
    let has_types = has_dsp || reserved_types > 0;
    let (first, last) = if has_types {
        dyn_range(lib, dev)?
    } else {
        (0, -1)
    };
    let stock = if has_types { stock_types(lib, dev)? } else { 0 };
    let (store_first, store_sectors) = match &e.store {
        Some(s) => {
            if s.selection_sectors != 2 {
                return Err(err!(
                    "{dev}: [card.store] selection_sectors must be 2 (the runtime writes two copies of the selection record)"
                ));
            }
            let set = crate::sdkgen::settings();
            if s.settings_sectors != u64::from(set.copies) * u64::from(set.sectors) {
                return Err(err!(
                    "{dev}: [card.store] settings_sectors must be {} (sdk/decl [settings]: {} copies of {} sectors)",
                    u64::from(set.copies) * u64::from(set.sectors),
                    set.copies,
                    set.sectors
                ));
            }
            if s.header_b != s.end - s.selection_sectors - s.settings_sectors - 1 {
                return Err(err!(
                    "{dev}: [card.store] header_b_sector must be the sector before the settings record, which lies before the selection record"
                ));
            }
            (s.first, s.end - s.first)
        }
        None => (0, 0),
    };
    let b = &e.board;
    let k = &e.digikit;
    let n = (last - first + 1) as u64;
    let abi = abi_consts()?;
    for (what, have, key) in [
        ("arena_bytes", e.limits.get("arena_bytes")?, "ARENA_BYTES"),
        ("stage_bytes", e.limits.get("stage_bytes")?, "STAGE_BYTES"),
    ] {
        if have != abi[key] {
            return Err(err!(
                "{dev}: [limits] {what} is {have}, but the runtime's static array ({key} of core/runtime/abi.toml) is {}",
                abi[key]
            ));
        }
    }
    if n > abi["MACHINE_ROWS"] {
        return Err(err!(
            "{dev}: core/rows types.toml reserves {n} run-time machine types, more than the runtime's tables hold (MACHINE_ROWS {} of core/runtime/abi.toml)",
            abi["MACHINE_ROWS"]
        ));
    }
    // with a DSP the resident limit is the count; a device that only reserves rows in its image says it in `[rows]`
    let have = if has_dsp {
        e.limits.get("machine_rows")?
    } else {
        reserved_types
    };
    if have != n {
        return Err(err!(
            "{dev}: [limits] machine_rows (or the [rows] reservation of a device without a DSP) is {have}, but core/rows types.toml reserves {n} run-time machine types (dynamic_first ..= last)"
        ));
    }
    if has_types && e.limits.get("machine_type_rows")? < n {
        return Err(err!(
            "{dev}: [limits] machine_type_rows is {}, below the {n} run-time machine types of core/rows types.toml",
            e.limits.get("machine_type_rows")?
        ));
    }
    let name_word = k
        .name
        .bytes()
        .chain(std::iter::repeat(0))
        .take(4)
        .fold(0u64, |a, x| (a << 8) | x as u64);
    let mut v = vec![
        c("DEVICE_ID", k.id, "[digikit] id"),
        c(
            "DEVICE_NAME_WORD",
            name_word,
            "[digikit] name, NUL padded, as a big-endian word",
        ),
        c(
            "SAMPLES_IN_STORE",
            k.samples_in_store as u64,
            "[capabilities] card = \"slots\": the samples are files of the digikit store",
        ),
        c(
            "SAMPLE_PATH_MAX",
            k.sample_path_max,
            "[digikit] sample_path_max",
        ),
        c("TRACKS", k.tracks, "[digikit] tracks (0: not given)"),
        c(
            "MACHINE_TRACKS",
            e.machine_tracks(),
            "the tracks that can hold a run-time machine ([adapter.peer_audio] digital_tracks, else [digikit] tracks)",
        ),
        c(
            "STORE_FIRST",
            store_first,
            "[card.store] first_sector (0: no store)",
        ),
        c(
            "STORE_SECTORS",
            store_sectors,
            "[card.store] end_sector - first_sector (0: no store)",
        ),
        c(
            "STOCK_MACHINE_TYPES",
            stock as u64,
            "core/rows types.toml stock_types (0: no run-time machine types)",
        ),
        c(
            "DYN_TYPE_FIRST",
            first as u64,
            "core/rows types.toml dynamic_first (0: no run-time machine types)",
        ),
        c(
            "DYN_TYPE_LAST",
            last as u64,
            "core/rows types.toml last (0: no run-time machine types)",
        ),
        c(
            "DYN_TYPES",
            n,
            "run-time machine types; core/rows reserves one machine row and core/dyndsp one voice row for each",
        ),
        c(
            "MACHINE_TYPE_ROWS",
            e.limits.get("machine_type_rows")?,
            "[limits] machine_type_rows (rows of the platform table machine_types from the first run-time type; the types behind DYN_TYPES are gap rows)",
        ),
        c(
            "CONSOLE_UART_BASE",
            b.console_uart_base,
            "[board] console_uart_base",
        ),
        c(
            "DDR_CACHED_BASE",
            b.ddr_cached_base,
            "[board] ddr_cached_base",
        ),
        c("DDR_BYTES", b.ddr_bytes, "[board] ddr_bytes"),
        c(
            "DDR_UNCACHED_ALIAS",
            b.ddr_uncached_alias,
            "[board] ddr_uncached_alias",
        ),
        c("ESDHC_BASE", b.esdhc_base, "[board] esdhc_base (0: none)"),
        c(
            "SAFE_KEY_CODE",
            k.safe_key,
            "[digikit] safe_key (a firmware key index; 0: none)",
        ),
        c(
            "DSP_BLOCK_CYCLES",
            block_cycles(b.dsp_clock_hz, b.dsp_blocks_per_second).unwrap_or(0),
            "[board] dsp_clock_hz / dsp_blocks_per_second, rounded (the clock is open, finding 41; 0: no DSP)",
        ),
        c(
            "DKDV_CAPS",
            e.caps,
            "DEV_HAS_* bits (core/runtime/abi.toml), derived from [capabilities] and the tables present",
        ),
        c(
            "DSP_HEADROOM",
            e.dsp_headroom,
            "DSP instructions per block left for modules: the block at 85 percent (projected with the high cycle factor) less the stock firmware's load (devices/cycle-factors.json, dkprof::budget)",
        ),
        c(
            "DSP_VOICES",
            e.adapter.as_ref().map_or(0, |a| a.voices),
            "[adapter.machine] voices: the voices a machine's per-voice DSP cost counts for",
        ),
        c(
            "DL_AREA_BYTES",
            k.dsp_area_bytes,
            "[digikit] dsp_area_bytes",
        ),
        c(
            "DL_AREA_WORDS",
            k.dsp_area_bytes / 4,
            "[digikit] dsp_area_bytes / 4",
        ),
        c(
            "DL_SLOT_BYTES",
            4 * crate::sdkgen::dsp_slot_words() as u64,
            "[dsp.slots] words * 4 of sdk/sdk.toml: the slot block at the start of window 0 (DK_SLOT_BYTES of dk_stub.inc)",
        ),
        c("DL_TAIL_OFF", k.dsp_tail_off, "[digikit] dsp_tail_off"),
        c(
            "DL_TAIL_WORDS",
            k.dsp_tail_words,
            "[digikit] dsp_tail_words",
        ),
        c(
            "KEEP_BASE",
            k.keep_base,
            "[digikit] keep_base (RAM a soft reset is assumed to keep: the crash record)",
        ),
        c("KEEP_BYTES", k.keep_bytes, "[digikit] keep_bytes"),
        c(
            "LIMIT_MODULES",
            e.limits.get("modules")?,
            "[limits] modules (module records)",
        ),
        c(
            "LIMIT_MACHINE_ROWS",
            e.limits.get("machine_rows")?,
            "[limits] machine_rows (run-time machine and voice rows)",
        ),
        c(
            "LIMIT_ARENA_BYTES",
            e.limits.get("arena_bytes")?,
            "[limits] arena_bytes (the module arena)",
        ),
        c(
            "LIMIT_FX_SLOTS",
            e.limits.get("fx_slots")?,
            "[limits] fx_slots (effects in the chain: CAPACITY's limit and the free effect rows of core/dynfx)",
        ),
        c(
            "LIMIT_PARAM_ROWS",
            e.limits.get("param_rows")?,
            "[limits] param_rows (parameter rows the run-time machines fill: the first block of core/rows)",
        ),
        c(
            "LIMIT_PAGE_ROWS",
            e.limits.get("page_rows")?,
            "[limits] page_rows (machine page rows; 0 on a device that keeps the knobs in the machine row)",
        ),
        c(
            "LIMIT_SEND_ROWS",
            e.limits.get("send_rows")?,
            "[limits] send_rows (parameter rows reserved for the cells of the send page)",
        ),
        c(
            "LFO_WAVES",
            e.limits.get("lfo_waves")?,
            "[limits] lfo_waves (wave numbers core/lfo-table adds to the LFO WAVE parameter: 7 .. 6 + lfo_waves; 0 when the device has none)",
        ),
        c(
            "LIMIT_STAGE_BYTES",
            e.limits.get("stage_bytes")?,
            "[limits] stage_bytes (the staging buffer of a .dkm file)",
        ),
        c(
            "PEEK_N",
            k.peek.len() as u64,
            "[digikit] peek: number of ranges",
        ),
        c(
            "SPAN_CLOCK",
            k.span_clock,
            "[digikit] span_clock (address of the profiling clock; 0 none)",
        ),
        c(
            "SPAN_CLOCK_HZ",
            k.span_clock_hz,
            "[digikit] span_clock_hz (its frequency)",
        ),
    ];
    let inp = &e.input;
    v.push(c(
        "INPUT_BACKEND",
        inp.backend,
        "[input] backend (1 panel-uart; 0 none)",
    ));
    v.push(c(
        "PANEL_LINEAR",
        inp.linear_channels,
        "[panel] linear_channels (code = channel * 8 + bit + 1)",
    ));
    v.push(c(
        "PANEL_BUTTON_CHANNELS",
        inp.button_channels,
        "[panel] button_channels (the button decoder's tables: a key channel is below it)",
    ));
    v.push(c("PANEL_ENCODERS", inp.encoders, "[panel] encoders"));
    for (slot, (name, key)) in UI_KEYS.iter().enumerate() {
        v.push(C {
            name,
            value: inp.ui_keys[slot] as i64,
            note: UI_KEY_NOTES[slot],
        });
        let _ = key;
    }
    for (name, value, note) in [
        (
            "KEY_FLAG_PRESS",
            inp.key_flags[0],
            "[input.key_flags] press (set on a press, clear on a release)",
        ),
        (
            "KEY_FLAG_FUNC",
            inp.key_flags[1],
            "[input.key_flags] func (set while FUNC is held)",
        ),
        (
            "KEY_FLAG_REPEAT",
            inp.key_flags[2],
            "[input.key_flags] repeat (a held key repeating)",
        ),
        (
            "KEY_FLAG_RELEASE",
            inp.key_flags[3],
            "[input.key_flags] release (set on a release)",
        ),
    ] {
        v.push(c(name, value, note));
    }
    v.push(c(
        "PANEL_EXC_N",
        inp.exceptions.len() as u64,
        "[panel.exceptions]: number of codes",
    ));
    for k in 0..PANEL_EXC_MAX {
        let [code, ch, bit] = inp.exceptions.get(k).copied().unwrap_or([0, 0, 0]);
        v.push(C {
            name: PANEL_EXC_CODE[k],
            value: code as i64,
            note: "[panel.exceptions] code",
        });
        v.push(C {
            name: PANEL_EXC_CH[k],
            value: ch as i64,
            note: "[panel.exceptions] channel of the code",
        });
        v.push(C {
            name: PANEL_EXC_BIT[k],
            value: bit as i64,
            note: "[panel.exceptions] bit of the code",
        });
    }
    let fx = &e.fx;
    for (name, value, note) in [
        (
            "FX_KIT_PTR",
            fx.kit_ptr,
            "[fx] kit_ptr (the firmware's pointer to the live kit object)",
        ),
        (
            "FX_ARRAY_OFF",
            fx.array_off,
            "[fx] array_off (the kit's array of effect values, bytes from the kit object)",
        ),
        (
            "FX_PAGE_FIRST",
            fx.page_first,
            "[fx] page_first (the page number of the first effect page)",
        ),
        (
            "FX_TPL_PERCENT",
            fx.template_percent,
            "[fx] template_percent (a 0 .. 127 knob)",
        ),
        (
            "FX_TPL_BIPOLAR",
            fx.template_bipolar,
            "[fx] template_bipolar (a -64 .. +63 knob)",
        ),
        (
            "FX_TPL_MIX",
            fx.template_mix,
            "[fx] template_mix (the level slot: MIX)",
        ),
        (
            "FX_KIT_SKEW",
            fx.kit_skew,
            "[fx] kit_skew (bytes from the kit object to the address the port anchor kit_base gives)",
        ),
        (
            "FX_TAIL_OFF",
            fx.tail_off,
            "[fx] tail_off (the u32 after the array's halfwords: the loader and saver copy it, bytes from the array)",
        ),
        (
            "FX_VALUES_N",
            fx.value_indices.len() as u64,
            "[fx] value_indices: number of indices",
        ),
        (
            "FX_TRACK_PAGE",
            fx.track_page,
            "[fx] track_page (the stock page the send page copies its title and level slot from; 0: no send page)",
        ),
        (
            "FX_SOUND_OFF",
            fx.sound_off,
            "[fx] sound_off (the first Sound object in the kit object, bytes from the kit object)",
        ),
        (
            "FX_SOUND_STRIDE",
            fx.sound_stride,
            "[fx] sound_stride (bytes between the 16 Sound objects)",
        ),
        (
            "FX_SOUND_WORDS",
            fx.sound_words,
            "[fx] sound_words (s16 parameter words in a Sound object's array)",
        ),
        (
            "FX_SEND_TEMPLATE",
            fx.send_template,
            "[fx] send_template (the stock send row whose owner and key words a send knob copies)",
        ),
        (
            "LIMIT_SEND_SLOTS",
            if fx.track_page == 0 {
                0
            } else {
                e.limits.get("send_slots")?
            },
            "[limits] send_slots (effects on a send bus: the cells of the send page; 0 on a device without one)",
        ),
    ] {
        v.push(c(name, value, note));
    }
    let rw = &e.rows;
    for (i, names) in ROWS_BLOCK.iter().enumerate() {
        let b = rw.blocks.get(i).copied().unwrap_or([0; 3]);
        for (name, value) in names.iter().zip(b) {
            v.push(c(
                name,
                value,
                "[rows.block] (owner number, rows, template stock code)",
            ));
        }
    }
    v.push(c(
        "ROWS_RESERVED",
        rw.blocks.iter().map(|b| b[1]).sum(),
        "[rows.block] the rows of all blocks",
    ));
    v.push(c(
        "ROWS_PARAM_BYTES",
        (rw.recipe.len() * 4) as u64,
        "[rows] parameter row width in bytes",
    ));
    for (i, name) in ROWS_RECIPE.iter().enumerate() {
        v.push(c(
            name,
            rw.recipe.get(i).copied().unwrap_or(0),
            "[rows] recipe (how word i of a row is made)",
        ));
    }
    for (i, name) in ROWS_CAP.iter().enumerate() {
        v.push(c(
            name,
            rw.caps.get(i).copied().unwrap_or(0),
            "[rows] caps (the [limits] value of capacity word i)",
        ));
    }
    for (i, name) in FX_VALUE.iter().enumerate() {
        v.push(c(
            name,
            fx.value_indices.get(i).copied().unwrap_or(0),
            "[fx] value_indices (an effect value index that no stock parameter uses)",
        ));
    }
    for (i, name) in FX_SEND_IDX.iter().enumerate() {
        v.push(c(
            name,
            fx.send_indices.get(i).copied().unwrap_or(0),
            "[fx] send_indices (a Sound array index the send page's knob uses)",
        ));
    }
    let pf = &e.profile;
    for (name, value, note) in [
        (
            "PROFILE_KNOBS",
            pf.knobs,
            "[modules.knobs] count (knobs of a machine)",
        ),
        (
            "PROFILE_SLOT_BASE",
            pf.slot_base,
            "[modules.knobs] slot_base (engine or sound-array slot of knob 0)",
        ),
        ("PROFILE_CLONE_OF", pf.clone_of, "[modules.knobs] clone_of"),
        ("PROFILE_LEVEL", pf.level, "[modules.knobs] level_default"),
        (
            "PROFILE_OWN_DSP",
            pf.own_dsp,
            "[modules.knobs] own_dsp (0 or 1)",
        ),
        (
            "PROFILE_TUNE_CODE",
            pf.tune_code,
            "[modules.knobs] tune on a machine-row device (0: none)",
        ),
        (
            "PROFILE_TUNE_SLOT",
            pf.tune_slot,
            "[adapter.machine] tune_slot",
        ),
        (
            "PROFILE_LEVEL_CODE",
            pf.level_code,
            "[modules.knobs] level on a machine-row device (0: none)",
        ),
        (
            "PROFILE_LEVEL_KNOB",
            pf.level_knob,
            "[modules.knobs] level_knob",
        ),
        (
            "PROFILE_MIRROR_BASE",
            pf.mirror[0],
            "[modules.frame] mirror_base (parameter table index of knob position 0)",
        ),
        (
            "PROFILE_MIRROR_GROUP",
            pf.mirror[1],
            "[modules.frame] group (knob positions per group; 0: no gap)",
        ),
        (
            "PROFILE_MIRROR_GAP",
            pf.mirror[2],
            "[modules.frame] gap (parameter table indices skipped after each group)",
        ),
        (
            "PROFILE_SLOT_COUNT",
            pf.slots.len() as u64,
            "[adapter.machine] param_slots, the count",
        ),
    ] {
        v.push(c(name, value, note));
    }
    for (i, name) in PROFILE_SLOT.iter().enumerate() {
        v.push(c(
            name,
            pf.slots.get(i).copied().unwrap_or(0),
            "[adapter.machine] param_slots (knob position of the machine's word i)",
        ));
    }
    for (name, value) in PROFILE_TPL.iter().zip(pf.templates) {
        v.push(c(
            name,
            value,
            "[modules.templates] (stock parameter row of a glyph)",
        ));
    }
    for i in 0..PEEK_MAX {
        let r = k.peek.get(i).copied().unwrap_or([0, 0]);
        v.push(C {
            name: PEEK_LO[i],
            value: r[0] as i64,
            note: "[digikit] peek range start (RAM the PEEK command may read)",
        });
        v.push(C {
            name: PEEK_HI[i],
            value: r[1] as i64,
            note: "[digikit] peek range end (exclusive)",
        });
    }
    Ok(v)
}

const PANEL_EXC_CODE: [&str; PANEL_EXC_MAX] = [
    "PANEL_EXC_CODE_0",
    "PANEL_EXC_CODE_1",
    "PANEL_EXC_CODE_2",
    "PANEL_EXC_CODE_3",
    "PANEL_EXC_CODE_4",
    "PANEL_EXC_CODE_5",
    "PANEL_EXC_CODE_6",
    "PANEL_EXC_CODE_7",
];
const PANEL_EXC_CH: [&str; PANEL_EXC_MAX] = [
    "PANEL_EXC_CH_0",
    "PANEL_EXC_CH_1",
    "PANEL_EXC_CH_2",
    "PANEL_EXC_CH_3",
    "PANEL_EXC_CH_4",
    "PANEL_EXC_CH_5",
    "PANEL_EXC_CH_6",
    "PANEL_EXC_CH_7",
];
const PANEL_EXC_BIT: [&str; PANEL_EXC_MAX] = [
    "PANEL_EXC_BIT_0",
    "PANEL_EXC_BIT_1",
    "PANEL_EXC_BIT_2",
    "PANEL_EXC_BIT_3",
    "PANEL_EXC_BIT_4",
    "PANEL_EXC_BIT_5",
    "PANEL_EXC_BIT_6",
    "PANEL_EXC_BIT_7",
];
const ROWS_BLOCK: [[&str; 3]; ROWS_BLOCKS] = [
    ["ROWS_B1_OWNER", "ROWS_B1_ROWS", "ROWS_B1_TEMPLATE"],
    ["ROWS_B2_OWNER", "ROWS_B2_ROWS", "ROWS_B2_TEMPLATE"],
    ["ROWS_B3_OWNER", "ROWS_B3_ROWS", "ROWS_B3_TEMPLATE"],
];
const ROWS_RECIPE: [&str; ROWS_RECIPE_WORDS] = [
    "ROWS_RECIPE_0",
    "ROWS_RECIPE_1",
    "ROWS_RECIPE_2",
    "ROWS_RECIPE_3",
    "ROWS_RECIPE_4",
    "ROWS_RECIPE_5",
    "ROWS_RECIPE_6",
    "ROWS_RECIPE_7",
    "ROWS_RECIPE_8",
    "ROWS_RECIPE_9",
    "ROWS_RECIPE_10",
    "ROWS_RECIPE_11",
    "ROWS_RECIPE_12",
    "ROWS_RECIPE_13",
    "ROWS_RECIPE_14",
];
const ROWS_CAP: [&str; ROWS_CAPS] = ["ROWS_CAP_0", "ROWS_CAP_1", "ROWS_CAP_2", "ROWS_CAP_3"];
const FX_SEND_IDX: [&str; FX_SEND_MAX] = ["FX_SEND_IDX_0", "FX_SEND_IDX_1"];
const FX_VALUE: [&str; FX_VALUES_MAX] = [
    "FX_VALUE_0",
    "FX_VALUE_1",
    "FX_VALUE_2",
    "FX_VALUE_3",
    "FX_VALUE_4",
    "FX_VALUE_5",
    "FX_VALUE_6",
    "FX_VALUE_7",
    "FX_VALUE_8",
    "FX_VALUE_9",
    "FX_VALUE_10",
    "FX_VALUE_11",
    "FX_VALUE_12",
    "FX_VALUE_13",
    "FX_VALUE_14",
    "FX_VALUE_15",
    "FX_VALUE_16",
    "FX_VALUE_17",
    "FX_VALUE_18",
    "FX_VALUE_19",
    "FX_VALUE_20",
    "FX_VALUE_21",
    "FX_VALUE_22",
    "FX_VALUE_23",
    "FX_VALUE_24",
    "FX_VALUE_25",
    "FX_VALUE_26",
    "FX_VALUE_27",
    "FX_VALUE_28",
    "FX_VALUE_29",
    "FX_VALUE_30",
    "FX_VALUE_31",
];
const PROFILE_SLOT: [&str; PROFILE_SLOTS_MAX] = [
    "PROFILE_SLOT_0",
    "PROFILE_SLOT_1",
    "PROFILE_SLOT_2",
    "PROFILE_SLOT_3",
    "PROFILE_SLOT_4",
    "PROFILE_SLOT_5",
    "PROFILE_SLOT_6",
    "PROFILE_SLOT_7",
];
const PROFILE_TPL: [&str; 6] = [
    "PROFILE_TPL_ENCODER",
    "PROFILE_TPL_FADER",
    "PROFILE_TPL_PAN",
    "PROFILE_TPL_ONOFF",
    "PROFILE_TPL_TUNE",
    "PROFILE_TPL_PLAY",
];
const PEEK_LO: [&str; PEEK_MAX] = ["PEEK_LO_0", "PEEK_LO_1", "PEEK_LO_2", "PEEK_LO_3"];
const PEEK_HI: [&str; PEEK_MAX] = ["PEEK_HI_0", "PEEK_HI_1", "PEEK_HI_2", "PEEK_HI_3"];

/// `DEV_HAS_*` of `core/runtime/abi.toml`.
const DEV_HAS_DSP: u64 = 1;
const DEV_HAS_STORE: u64 = 2;
const DEV_HAS_SDHC: u64 = 4;
const DEV_HAS_SAFE_KEY: u64 = 8;

/// DSP cycles in one block: `None` when a number is missing.
fn block_cycles(clock_hz: u64, blocks_per_second: u64) -> Option<u64> {
    (blocks_per_second != 0).then(|| (clock_hz + blocks_per_second / 2) / blocks_per_second)
}

/// `sdk/include/dk/shared/keys.h`: the logical key names of the device files (`[input.keys]`) as `dk_key` numbers. A module names a key with these and holds no
/// panel code; the profile and `dkrt_dev` map the number to the device's code. `DK_KEY_NONE` is 0 and a name that a device lacks maps to 0 there.
pub fn keys_h(facts: &Facts) -> Result<String> {
    let names = facts.key_names()?;
    let mut s = format!(
        "/**\n * @file dk/shared/keys.h\n *\n * The logical keys are the names of the panel keys, the same on each device. Use them in key bindings and input events. */\n/* {NOTE_SDK} */\n#ifndef DK_GEN_KEYS_H\n#define DK_GEN_KEYS_H\n\n#include <stdint.h>\n\n/** A logical key: DK_KEY_NONE or a DK_KEY_* number. */\ntypedef uint32_t dk_key;\n\n#define DK_KEY_NONE 0\n"
    );
    for (i, n) in names.iter().enumerate() {
        let _ = writeln!(s, "#define DK_KEY_{n} {}", i + 1);
    }
    let _ = writeln!(
        s,
        "#define DK_KEY_COUNT {} /**< the names above, without DK_KEY_NONE */",
        names.len()
    );
    let _ = writeln!(
        s,
        "\n/** A key group instead of one key (a press of a key binding): the keys of a group differ by device. */\n#define DK_KEYGROUP_BASE {:#x}",
        crate::sdkgen::KEY_GROUP_BASE
    );
    for (i, g) in crate::sdkgen::key_group_order().iter().enumerate() {
        let _ = writeln!(
            s,
            "#define DK_KEYGROUP_{} (DK_KEYGROUP_BASE + {})",
            g.to_ascii_uppercase(),
            i + 1
        );
    }
    for (macro_, stem) in [("TRIG", "TRIG"), ("ENC", "ENC")] {
        let first = format!("{stem}1");
        if let Some(i) = names.iter().position(|n| *n == first) {
            let run = (1..)
                .take_while(|k| {
                    names
                        .get(i + k - 1)
                        .is_some_and(|n| *n == format!("{stem}{k}"))
                })
                .count();
            let _ = writeln!(
                s,
                "/** DK_KEY_{macro_}(n), n = 1 to {run}: the numbered keys are consecutive. */\n#define DK_KEY_{macro_}(n) ((dk_key)(DK_KEY_{stem}1 + (n) - 1))"
            );
        }
    }
    s.push_str("\n#endif /* DK_GEN_KEYS_H */\n");
    Ok(s)
}

/// `sdk/include/dk/shared/key_labels.h`: `dk_key_label`, from the `[input.key_labels]` of every device file, one `if` for each key and label with the numbers of
/// the devices that print it. And `dk_key_has_light` and `dk_key_code`, from the key tables of the devices (`*-leds.toml`).
pub fn key_labels_h(facts: &Facts) -> String {
    let mut rows: BTreeMap<(usize, &str), Vec<u64>> = BTreeMap::new();
    let order = crate::sdkgen::key_order();
    let mut lit: BTreeMap<usize, Vec<u64>> = BTreeMap::new();
    let mut codes: BTreeMap<(usize, u64), Vec<u64>> = BTreeMap::new();
    for e in facts.docs.values() {
        for (name, code) in &e.panel_codes {
            if let Some(i) = order.iter().position(|n| n == name) {
                codes.entry((i, *code)).or_default().push(e.digikit.id);
            }
        }
        let led_keys = e.lit_keys.iter();
        for i in led_keys.filter_map(|name| order.iter().position(|n| n == name)) {
            lit.entry(i).or_default().push(e.digikit.id);
        }
        for (name, label) in &e.key_labels {
            if let Some(i) = order.iter().position(|n| n == name) {
                rows.entry((i, label)).or_default().push(e.digikit.id);
            }
        }
    }
    let mut s = String::from(
        "/**\n * @file dk/shared/key_labels.h\n *\n * What differs between the panels of the devices. It has the printed key names that differ from <dk/shared/keys.h>. It also has the key lights and the key codes. */\n/* Generated by `patchkit gen` from the device files ([input.key_labels] and the key tables *-leds.toml). Do not edit. */\n#ifndef DK_GEN_KEY_LABELS_H\n#define DK_GEN_KEY_LABELS_H\n\n#include <dk/shared/keys.h>\n\n/**\n * Gives what the panel of a device prints on a key, where that is not the name of the key. Use it in text that the user reads.\n *\n * @param device the device number, from `dk_module_ctx_device`\n * @param key a DK_KEY_* number\n * @return the printed name, or 0 when the panel prints the name of the key\n */\nstatic inline const char *dk_key_label(uint32_t device, dk_key key)\n{\n",
    );
    for ((i, label), mut ids) in rows {
        ids.sort_unstable();
        let devices: Vec<String> = ids.iter().map(|id| format!("device == {id}")).collect();
        let _ = writeln!(
            s,
            "    if (key == DK_KEY_{} && ({}))\n        return {label:?};",
            order[i],
            devices.join(" || ")
        );
    }
    s.push_str(
        "    (void)device;\n    (void)key;\n    return 0;\n}\n\n/**\n * Tells whether the panel of a device can light a key.\n *\n * @param device the device number, from `dk_module_ctx_device`\n * @param key a DK_KEY_* number\n * @return 1 when the key has a light, or 0\n */\nstatic inline int dk_key_has_light(uint32_t device, dk_key key)\n{\n",
    );
    for (i, mut ids) in lit {
        ids.sort_unstable();
        let devices: Vec<String> = ids.iter().map(|id| format!("device == {id}")).collect();
        let _ = writeln!(
            s,
            "    if (key == DK_KEY_{} && ({}))\n        return 1;",
            order[i],
            devices.join(" || ")
        );
    }
    s.push_str(
        "    (void)device;\n    (void)key;\n    return 0;\n}\n\n/**\n * Gives the code of a key of a device's panel, for `dk_input_key` (<dk/platform/input.h>).\n *\n * @param device the device number, from `dk_module_ctx_device`\n * @param key a DK_KEY_* number\n * @return the panel code, or 0 when the panel has no key of that name\n */\nstatic inline uint32_t dk_key_code(uint32_t device, dk_key key)\n{\n",
    );
    for ((i, code), mut ids) in codes {
        ids.sort_unstable();
        let devices: Vec<String> = ids.iter().map(|id| format!("device == {id}")).collect();
        let _ = writeln!(
            s,
            "    if (key == DK_KEY_{} && ({}))\n        return {code};",
            order[i],
            devices.join(" || ")
        );
    }
    s.push_str(
        "    (void)device;\n    (void)key;\n    return 0;\n}\n\n#endif /* DK_GEN_KEY_LABELS_H */\n",
    );
    s
}

const NOTE_SDK: &str =
    "Generated by `patchkit gen` from the device files ([input.keys]). Do not edit.";

/// The runtime's ABI file: the constants and the `DkrtDevice` struct that this generator writes the device object from.
const ABI_TEXT: &str = include_str!("../../../runtime/core/abi.toml");

/// The integer constants of `core/runtime/abi.toml` by name.
fn abi_consts() -> Result<BTreeMap<String, u64>> {
    let t: toml::Table = toml::from_str(ABI_TEXT)?;
    let mut out = BTreeMap::new();
    for c in t["const"].as_array().into_iter().flatten() {
        if let (Some(n), Some(v)) = (c["name"].as_str(), c["value"].as_integer()) {
            out.insert(n.to_string(), v as u64);
        }
    }
    Ok(out)
}

/// `DkrtDevice`: its field names in order with their length in words (1, or the length of an array field `u32 name[N]`; every field is a u32), from
/// `core/runtime/abi.toml`.
fn dkdv_fields() -> Result<Vec<(String, usize)>> {
    let abi = abi_consts()?;
    let t: toml::Table = toml::from_str(ABI_TEXT)?;
    let st = t["struct"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|s| s["name"].as_str() == Some("DkrtDevice"))
        .ok_or_else(|| err!("core/runtime/abi.toml has no struct DkrtDevice"))?;
    let mut out = vec![];
    for f in st["fields"].as_array().into_iter().flatten() {
        let decl = f.as_str().unwrap_or("").split(" // ").next().unwrap_or("");
        let mut w = decl.split_whitespace();
        if w.next() != Some("u32") {
            return Err(err!("DkrtDevice: every field must be a u32: {decl:?}"));
        }
        let name = w.next().unwrap_or("");
        let (name, len) = match name.split_once('[') {
            Some((n, rest)) => {
                let l = rest.trim_end_matches(']');
                let len = l
                    .parse::<usize>()
                    .ok()
                    .or_else(|| abi.get(l).map(|v| *v as usize))
                    .ok_or_else(|| {
                        err!(
                            "DkrtDevice: field {n}: array length {l:?} is not a number or constant"
                        )
                    })?;
                (n, len)
            }
            None => (name, 1),
        };
        out.push((name.to_string(), len));
    }
    Ok(out)
}

/// The constant that fills a `DkrtDevice` field (the four header words are not in this table).
const DKDV_VALUE: [(&str, &str); 16] = [
    ("console_uart_base", "CONSOLE_UART_BASE"),
    ("ddr_uncached_alias", "DDR_UNCACHED_ALIAS"),
    ("ddr_cached_base", "DDR_CACHED_BASE"),
    ("ddr_bytes", "DDR_BYTES"),
    ("esdhc_base", "ESDHC_BASE"),
    ("safe_key", "SAFE_KEY_CODE"),
    ("keep_base", "KEEP_BASE"),
    ("keep_bytes", "KEEP_BYTES"),
    ("dsp_block_cycles", "DSP_BLOCK_CYCLES"),
    ("dyn_type_first", "DYN_TYPE_FIRST"),
    ("dyn_types", "DYN_TYPES"),
    ("tracks", "TRACKS"),
    ("key_flag_press", "KEY_FLAG_PRESS"),
    ("key_flag_func", "KEY_FLAG_FUNC"),
    ("key_flag_repeat", "KEY_FLAG_REPEAT"),
    ("key_flag_release", "KEY_FLAG_RELEASE"),
];

/// The array field of `DkrtDevice` that holds the panel code of each logical key (index = the key's number).
const DKDV_KEY_CODES: &str = "key_codes";

/// The device object of one device (`gas-dkdv`): `dkrt_dev`, the struct `DkrtDevice` as `.long` words.
fn gas_dkdv(module: &str, dev: &str, cs: &[C], key_codes: &[u64]) -> Result<String> {
    let abi = abi_consts()?;
    let fields = dkdv_fields()?;
    let value = |name: &str| {
        cs.iter()
            .find(|k| k.name == name)
            .map(|k| k.value)
            .ok_or_else(|| err!("{module}: no device constant {name}"))
    };
    let mut s = format!(
        "/* {module} on {dev}: {NOTE}. The struct DkrtDevice of core/runtime/abi.toml. */\n"
    );
    s.push_str("    .balign 4\n    .globl dkrt_dev\ndkrt_dev:\n");
    for (f, len) in &fields {
        if f == DKDV_KEY_CODES {
            if *len != key_codes.len() {
                return Err(err!(
                    "{module}: DkrtDevice.{f} has {len} words, the key table has {}",
                    key_codes.len()
                ));
            }
            for (i, code) in key_codes.iter().enumerate() {
                let _ = writeln!(
                    s,
                    "    .long {}    /* {f}[{i}]: the panel code of logical key {i} (0: none) */",
                    hex(*code as i64)
                );
            }
            continue;
        }
        let (v, note) = match f.as_str() {
            "magic" => (abi["DEV_MAGIC"] as i64, "DEV_MAGIC".to_string()),
            "version" => (abi["DEV_VERSION"] as i64, "DEV_VERSION".to_string()),
            "size" => (
                (fields.iter().map(|f| f.1).sum::<usize>() * 4) as i64,
                "the bytes of the struct".to_string(),
            ),
            "caps" => (value("DKDV_CAPS")?, "DEV_HAS_* bits".to_string()),
            f => {
                let (_, c) = DKDV_VALUE.iter().find(|(n, _)| *n == f).ok_or_else(|| {
                    err!("{module}: DkrtDevice.{f} has no source in devgen DKDV_VALUE")
                })?;
                (value(c)?, (*c).to_string())
            }
        };
        let _ = writeln!(s, "    .long {}    /* {f}: {note} */", hex(v));
    }
    Ok(s)
}

/// The field offsets of `DkrtDevice` as `.equ DKDV_<FIELD>, n` (`gas-dkdv-offsets`), for assembly that reads `dkrt_dev`.
fn gas_dkdv_offsets(module: &str) -> String {
    let mut s = format!(
        "/* {module}: {NOTE}. Byte offsets of the fields of struct DkrtDevice (core/runtime/abi.toml). */\n"
    );
    let mut word = 0;
    for (f, len) in dkdv_fields().unwrap_or_default() {
        let _ = writeln!(s, "    .equ DKDV_{}, {}", f.to_uppercase(), word * 4);
        word += len;
    }
    s
}

fn hex(v: i64) -> String {
    format!("{v:#x}")
}

const NOTE: &str =
    "generated by `patchkit gen` from the device files and the module manifests; do not edit";

/// The stock key combinations of every device that act everywhere (`dkrt_abi::stock_combo`), from the `devices/*-keys.toml` that [`crate::stock_keys::StockKeys`] reads: one row
/// for each combination and name, with a bit for each device that has it, and each name once.
fn rust_stock_combos(module: &str, facts: &Facts) -> Result<String> {
    let stock = crate::stock_keys::StockKeys::embedded();
    let mut names = String::new();
    // (hold first, count, press first, count, name's place, length) and the devices that have it
    let mut rows: Vec<([usize; 6], u32)> = vec![];
    let mut ids = vec![];
    for (dev, e) in &facts.docs {
        let chords = stock.global_chords(dev)?;
        // a device with no table would have every key free on the SHORTCUTS page
        if chords.is_empty() {
            return Err(err!(
                "{module}: devices/{dev}: no global stock combination in its keys file"
            ));
        }
        let bit = 1u32 << ids.len();
        ids.push((e.digikit.id, bit));
        for c in &chords {
            let at = names.find(&c.name).unwrap_or_else(|| {
                names.push_str(&c.name);
                names.len() - c.name.len()
            });
            let row = [
                usize::from(c.hold.first()),
                usize::from(c.hold.count()),
                usize::from(c.press.first()),
                usize::from(c.press.count()),
                at,
                c.name.len(),
            ];
            match rows.iter_mut().find(|(r, _)| *r == row) {
                Some((_, devices)) => *devices |= bit,
                None => rows.push((row, bit)),
            }
        }
    }
    if ids.len() > 8 {
        return Err(err!("{module}: the stock table has a bit for 8 devices"));
    }
    let mut s = format!(
        "// {module}: {NOTE}.\n// The combinations of devices/*-keys.toml that act everywhere on stock, one row for all devices that have it.\n\nuse crate::stock_combo::StockCombo;\nuse dkrt_sdk::key_range::KeyRange;\n\n/// The names of the combinations, each once; a row says where its name lies.\npub(crate) const NAMES: &str = {names:?};\n\npub(crate) const COMBOS: [StockCombo; {}] = [\n",
        rows.len()
    );
    for ([h, hn, p, pn, at, len], devices) in &rows {
        // one line each, as rustfmt lays it out: the longest is under 100 columns
        let _ = writeln!(
            s,
            "    StockCombo::new(KeyRange::new({h}, {hn}), KeyRange::new({p}, {pn}), {at}, {len}, {devices}),"
        );
    }
    // compares, not a `match`: a match may compile to a jump table in the code section, which the ColdFire image check refuses
    let _ = writeln!(
        s,
        "];\n\n/// The bit of the device with runtime id `id` in the rows of `COMBOS`; `None` for a device the files do not list.\npub(crate) fn device_bit(id: u32) -> Option<u8> {{"
    );
    for (id, bit) in &ids {
        let _ = writeln!(
            s,
            "    if id == {id} {{\n        return Some({bit});\n    }}"
        );
    }
    let _ = writeln!(s, "    None\n}}");
    Ok(s)
}

/// `DeviceProfile` constants of every device (the type is `dkrt_abi::platform::DeviceProfile`): what the real platform reads from the device object
/// (`device.s`, `dkrt_dev`) and what the host tests' `FakePlatform` and a service (through the device id) take their facts from, so they cannot differ.
fn rust_profiles(module: &str, lib: &Library, facts: &Facts) -> Result<String> {
    let mut s = format!(
        "// {module}: {NOTE}.\n// One DeviceProfile for each device file, from the same facts as the device objects' words.\n\nuse crate::dsp_kind::DspKind;\nuse crate::platform::{{DeviceProfile, KeyFlagBits, KeyGroup}};\n\n/// The first number of the key groups (`DK_KEYGROUP_BASE` of <dk/shared/keys.h>): a press of a key binding below it is one logical key.\npub const KEY_GROUP_BASE: u32 = {:#x};\n",
        crate::sdkgen::KEY_GROUP_BASE
    );
    let mut names = vec![];
    let mut kinds = vec![];
    let stock = crate::stock_keys::StockKeys::embedded();
    for (dev, e) in &facts.docs {
        let cs = constants(lib, dev, e)?;
        let v = |name: &str| -> Result<u64> {
            cs.iter()
                .find(|k| k.name == name)
                .map(|k| k.value as u64)
                .ok_or_else(|| err!("{module}: no device constant {name}"))
        };
        let k = &e.digikit;
        let up = dev.to_uppercase();
        let key_codes = {
            let all = facts.key_codes(dev)?;
            // filled to 100 columns, as rustfmt lays out a long list of numbers
            let mut rows = String::from("[\n");
            let mut line = String::new();
            for c in all {
                let cell = format!("{c},");
                if !line.is_empty() && 8 + line.len() + 1 + cell.len() > 99 {
                    let _ = writeln!(rows, "        {line}");
                    line.clear();
                }
                if !line.is_empty() {
                    line.push(' ');
                }
                line.push_str(&cell);
            }
            let _ = writeln!(rows, "        {line}");
            rows.push_str("    ]");
            rows
        };
        // the keys of each key group on this device (`DK_KEYGROUP_*`, in the order of the group numbers); a group the device lacks is (0, 0)
        let key_groups = {
            let mut items = String::from("&[\n");
            for g in crate::sdkgen::key_group_order() {
                // a group that no range of logical keys states (the encoders: their labels are no logical keys; the Syntakt's page keys: FX between them is none) has no keys at run time,
                // as a group the device lacks has none; a
                // binding that presses it is refused at pack (`KeyBindingStock::keys_on`)
                let (first, count) = match stock.group_range(dev, &g) {
                    Ok(Some(r)) => (r.first(), r.count()),
                    _ => (0, 0),
                };
                let _ = writeln!(items, "        KeyGroup::new({first}, {count}),");
            }
            items.push_str("    ]");
            items
        };
        let fx_track = k
            .fx_track
            .map_or_else(|| "None".to_string(), |t| format!("Some({t})"));
        let safe_key = if e.caps & DEV_HAS_SAFE_KEY != 0 {
            format!("Some({})", k.safe_key)
        } else {
            "None".to_string()
        };
        let _ = writeln!(
            s,
            "\n/// `{dev}`: the device files' facts: [digikit] id, name, sample_path_max, keep_*, safe_key, [board], [capabilities], [card.store] and the DSP headroom and voices.\npub const {up}: DeviceProfile = DeviceProfile {{\n    id: {},\n    name: {},\n    samples_in_store: {},\n    sample_path_max: {},\n    dsp_headroom: {},\n    dsp_voices: {},\n    has_dsp: {},\n    has_store: {},\n    has_sdhc: {},\n    safe_key: {safe_key},\n    ddr_base: {},\n    ddr_bytes: {},\n    keep_base: {},\n    keep_bytes: {},\n    esdhc_base: {},\n    dsp_block_cycles: {},\n    stock_machine_types: {},\n    dyn_type_first: {},\n    dyn_types: {},\n    tracks: {},\n    sound_tracks: {},\n    fx_track: {fx_track},\n    key_codes: {key_codes},\n    key_groups: {key_groups},\n    key_flags: KeyFlagBits {{\n        press: {},\n        func: {},\n        repeat: {},\n        release: {},\n    }},\n}};",
            v("DEVICE_ID")?,
            hex(v("DEVICE_NAME_WORD")? as i64),
            e.digikit.samples_in_store,
            v("SAMPLE_PATH_MAX")?,
            v("DSP_HEADROOM")?,
            v("DSP_VOICES")?,
            e.dsp_kind == "Sharc",
            e.caps & DEV_HAS_STORE != 0,
            e.caps & DEV_HAS_SDHC != 0,
            hex(v("DDR_CACHED_BASE")? as i64),
            hex(v("DDR_BYTES")? as i64),
            hex(v("KEEP_BASE")? as i64),
            hex(v("KEEP_BYTES")? as i64),
            hex(v("ESDHC_BASE")? as i64),
            v("DSP_BLOCK_CYCLES")?,
            v("STOCK_MACHINE_TYPES")?,
            v("DYN_TYPE_FIRST")?,
            v("DYN_TYPES")?,
            v("TRACKS")?,
            e.machine_tracks(),
            v("KEY_FLAG_PRESS")?,
            v("KEY_FLAG_FUNC")?,
            v("KEY_FLAG_REPEAT")?,
            v("KEY_FLAG_RELEASE")?,
        );
        kinds.push(format!("({}, DspKind::{})", v("DEVICE_ID")?, e.dsp_kind));
        names.push(up);
    }
    let _ = writeln!(
        s,
        "\n/// Every device file's profile.\npub const ALL: [DeviceProfile; {}] = [{}];",
        names.len(),
        names.join(", ")
    );
    let _ = writeln!(
        s,
        "\n/// The `[capabilities] dsp` word of each device file, by device id (`DspKind::of`). Kept beside the profiles, outside the service ABI files.\npub const DSP_KINDS: [(u32, DspKind); {}] =\n    [{}];",
        kinds.len(),
        kinds.join(", ")
    );
    // the profile keys of each device (`profile:<key>` limits of the services' pools), by the hash of the key
    let values = crate::devdata::profile_values();
    let mut limit_names = vec![];
    for (dev, e) in &facts.docs {
        let Some((_, keys)) = values.iter().find(|(short, _)| short == dev) else {
            continue;
        };
        let mut items: Vec<(u32, u64)> = keys
            .iter()
            .map(|(k, v)| (dkheader::name_hash(k), *v))
            .collect();
        // the voice terms of the DSP rule, as the one number the claim uses: computed, not a key of the device file
        let [adapter, replaced] = e.voice_terms;
        let offset = adapter as i64 - replaced as i64;
        if offset != 0 {
            items.push((dkrt_fit::OFFSET_KEY, u64::from(offset as i32 as u32)));
        }
        items.sort();
        let up = dev.to_uppercase();
        let _ = writeln!(
            s,
            "\n/// `{dev}`: every integer of `[limits]` and `[digikit]`, `dsp_voices` and the voice offset of the DSP rule, as (`name_hash` of the key, value) in the order of the hash: what a `profile:<key>` limit of a service pool reads.\npub const LIMITS_{up}: [(u32, u32); {}] = [",
            items.len()
        );
        for (h, v) in items {
            let _ = writeln!(s, "    ({}, {v}),", hex(h as i64));
        }
        let _ = writeln!(s, "];");
        limit_names.push((e.digikit.id, up));
    }
    // laid out as rustfmt does: one line when it fits in 100 columns, else the list on a line of its own
    let decl = format!(
        "const LIMIT_TABLES: [(u32, &[(u32, u32)]); {}] =",
        limit_names.len()
    );
    let list = format!(
        "[{}];",
        limit_names
            .iter()
            .map(|(id, up)| format!("({id}, &LIMITS_{up})"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let table = if decl.len() + 1 + list.len() <= 100 {
        format!("{decl} {list}")
    } else {
        format!("{decl}\n    {list}")
    };
    let _ = writeln!(
        s,
        "\n/// The profile limits of the device with runtime id `id` (`LIMITS_<DEV>`); empty for a device the files do not list.\npub fn limits(id: u32) -> &'static [(u32, u32)] {{\n    let mut i = 0;\n    while i < LIMIT_TABLES.len() {{\n        if LIMIT_TABLES[i].0 == id {{\n            return LIMIT_TABLES[i].1;\n        }}\n        i += 1;\n    }}\n    &[]\n}}\n\n{table}"
    );
    let peer_types = facts
        .docs
        .values()
        .filter_map(|e| e.peer_layout.as_ref().map(|p| p.voice_types))
        .max()
        .unwrap_or(0);
    let _ = writeln!(
        s,
        "\n/// The most voice types a peer device's voice host installs (`[adapter.peer_audio] voice_types`, the host table's `types_max`): the sample pools a peer backing has to hold, one for each type.\npub const PEER_VOICE_TYPES_MAX: usize = {peer_types};"
    );
    // the client slots of the standard sample backing: what the pool `samples.clients` allows on a device without a sample store
    let card_clients = facts
        .docs
        .iter()
        .filter(|(_, e)| e.peer_layout.is_none())
        .filter_map(|(dev, _)| values.iter().find(|(short, _)| short == dev))
        .filter_map(|(_, keys)| keys.iter().find(|(k, _)| k == "sample_clients"))
        .map(|(_, v)| *v)
        .max()
        .unwrap_or(0);
    let _ = writeln!(
        s,
        "\n/// The most clients of the standard sample backing (`[limits] sample_clients` of the devices without a sample store): the size of its tables.\npub const CARD_SAMPLE_CLIENTS_MAX: usize = {card_clients};"
    );
    Ok(s)
}

/// The device facts of the effect pages as Rust statics, one `DeviceFacts` for each device that has effect pages (`[fx]`): what the fx service binds its table from
/// (`services/fx/src/image/device_facts.rs` names the fields). The numbers are the constants of `gas` files (`FX_*`, `LIMIT_*`), so the two cannot differ.
/// The machines service's own device table (the shared device profile has no such fields): for each device the click id of encoder A (`[input.click]`; 0: none) and
/// how many tracks can hold one of our machines (`Entry::machine_tracks`). A device that gives neither has no entry.
fn rust_service_device(module: &str, facts: &Facts, devs: &[&String]) -> String {
    let mut body = String::new();
    let mut n = 0;
    for dev in devs {
        let e = &facts.docs[*dev];
        let tracks = e.machine_tracks();
        if e.click_first == 0 && tracks == 0 {
            continue;
        }
        let _ = writeln!(
            body,
            "    ServiceDevice {{\n        device: {},\n        first_encoder: {},\n        native_words: &{:?},\n        mirror: {},\n    }},",
            e.digikit.id,
            e.click_first,
            e.native_words,
            rust_mirror_rows(e.mirror, tracks)
        );
        n += 1;
    }
    format!(
        "// {module}: {NOTE}.\n// The facts of each device file that only the machines service reads: the firmware key id of encoder A's push ([input.click] first_encoder; B to H\n// follow), the words of a sound with no knob position that a machine can use ([machines] native_words), and the rows that the frame builder smooths\n// ([machines] mirror).\n\nuse super::ServiceDevice;\nuse crate::choices::{{MirrorRows, TrackType}};\n\n/// Every device file's entry.\npub(super) static DEVICES: [ServiceDevice; {n}] = [\n{body}];\n"
    )
}

/// The `MirrorRows` of a device with `[machines] mirror`, as Rust.
fn rust_mirror_rows(mirror: Option<MirrorDoc>, tracks: u64) -> String {
    let Some(m) = mirror else {
        return "None".into();
    };
    let types = match m.type_stride {
        0 => "TrackType::KitSound".into(),
        stride => format!(
            "TrackType::Byte {{\n                at: {:#x},\n                stride: {stride:#x},\n            }}",
            m.type_at
        ),
    };
    format!(
        "Some(MirrorRows {{\n            rows: {tracks},\n            row_words: {},\n            header_words: {},\n            types: {types},\n        }})",
        m.row_words, m.header_words
    )
}

/// The device-knobs service's device table: the owners of the sound's knobs, and where the filter type lies in the record of a track's sound (0 on a device without
/// an owner per filter type). A device without `[sound_knobs]` has no entry.
fn rust_knob_facts(module: &str, facts: &Facts, devs: &[&String]) -> Result<String> {
    let mut body = String::new();
    let mut n = 0;
    for dev in devs {
        let e = &facts.docs[*dev];
        let Some(k) = &e.sound_knobs else {
            continue;
        };
        let by_type = k.filter_types != 0;
        let owners = [k.machine_owners, k.filter_owner_first + k.filter_types];
        if owners.iter().chain(&k.common).any(|o| *o > 255) || (by_type && k.filter_type_off == 0) {
            return Err(err!(
                "{dev}: [sound_knobs] owners are below 256, and filter types need filter_type_off"
            ));
        }
        let first = match by_type {
            true => format!("Some({})", k.filter_owner_first),
            false => "None".into(),
        };
        let common: Vec<String> = k.common.iter().map(u64::to_string).collect();
        let _ = writeln!(
            body,
            "    DeviceFacts {{\n        device: {},\n        facts: KnobFacts {{\n            machine_owners: {},\n            filter_owner_first: {first},\n            filter_types: {},\n            common: &[{}],\n        }},\n        filter_type_off: {},\n        sounds_off: {},\n    }},",
            e.digikit.id,
            k.machine_owners,
            k.filter_types,
            common.join(", "),
            hex(k.filter_type_off as i64),
            hex(k.sounds_off as i64)
        );
        n += 1;
    }
    Ok(format!(
        "// {module}: {NOTE}.\n// The facts of each device file that the device-knobs service reads ([sound_knobs]).\n\nuse super::DeviceFacts;\nuse dkrt_svc_device_knobs::KnobFacts;\n\n/// Every device file's entry.\npub(super) static DEVICES: [DeviceFacts; {n}] = [\n{body}];\n"
    ))
}

/// The midi service's own device table: for each device the key id of encoder A's push (`[input.click]`), the key id of NO and the LED id of NO (the LED table of the
/// device; 0: none) and the cached DDR window that the view stack is read in. A device without the two keys has no entry.
fn rust_midi_panel(module: &str, facts: &Facts, devs: &[&String]) -> String {
    let mut body = String::new();
    let mut n = 0;
    for dev in devs {
        let e = &facts.docs[*dev];
        let no = e.keys.get("NO").copied().unwrap_or(0);
        if e.click_first == 0 || no == 0 {
            continue;
        }
        let _ = writeln!(
            body,
            "    DevicePanel {{\n        device: {},\n        first_push: {},\n        no_key: {no},\n        no_led: {},\n        ddr_base: {},\n        ddr_bytes: {},\n    }},",
            e.digikit.id,
            e.click_first,
            e.no_led,
            hex(e.board.ddr_cached_base as i64),
            hex(e.board.ddr_bytes as i64)
        );
        n += 1;
    }
    format!(
        "// {module}: {NOTE}.\n// The facts of each device file that LEARN of the midi service reads.\n\nuse super::DevicePanel;\n\n/// Every device file's entry.\npub(super) static DEVICES: [DevicePanel; {n}] = [\n{body}];\n"
    )
}

/// The machines service's turn table: for each device the feel of every role of a module parameter (`[modules.feel.roles]`), in the order of the `DK_ROW_*` values.
fn rust_feel_rows(module: &str, facts: &Facts, devs: &[&String]) -> String {
    let part = |p: patchkit_module::feel_model::FeelPart| {
        format!("({}, {}, {}, {})", p.accel, p.divisor, p.step, p.x256)
    };
    let mut body = String::new();
    let mut n = 0;
    for dev in devs {
        let e = &facts.docs[*dev];
        if e.profile.feel.is_empty() {
            continue;
        }
        let _ = writeln!(
            body,
            "    FeelDevice {{\n        device: {},\n        rows: &[",
            e.digikit.id
        );
        for r in &e.profile.feel {
            let _ = writeln!(
                body,
                "            FeelRow {{\n                nolock: {},\n                normal: {},\n                coarse: {},\n                mult: {},\n                coarse_mult: {},\n                word_scale: {},\n            }},",
                r.class.nolock,
                part(r.class.normal),
                part(r.class.coarse),
                r.mult,
                r.coarse_mult,
                r.word_scale
            );
        }
        body.push_str("        ],\n    },\n");
        n += 1;
    }
    format!(
        "// {module}: {NOTE}.\n// How a turn steps a module parameter, by its role, for each device ([modules.feel.roles] of the device files, docs/findings/201-stock-encoder-filter.md).\n\nuse super::{{FeelDevice, FeelRow}};\n\n/// Every device file's feel rows, one for each role in the order of the `DK_ROW_*` values.\npub(super) static DEVICES: [FeelDevice; {n}] = [\n{body}];\n"
    )
}

fn rust_fx_tables(module: &str, per_dev: &[(String, Vec<C>)]) -> Result<String> {
    let mut s = format!(
        "// {module}: {NOTE}.\n// The device facts of the effect pages (`[fx]` of the device files), one entry for each device that has them.\n\nuse super::DeviceFacts;\n"
    );
    let mut n = 0;
    let mut body = String::new();
    for (dev, cs) in per_dev {
        let v = |name: &str| -> Result<u64> {
            cs.iter()
                .find(|k| k.name == name)
                .map(|k| k.value as u64)
                .ok_or_else(|| err!("{module}: no device constant {name} for {dev}"))
        };
        if v("FX_VALUES_N")? == 0 {
            continue;
        }
        let idx: Vec<String> = (0..FX_VALUES_MAX)
            .map(|i| v(&format!("FX_VALUE_{i}")).map(|x| x.to_string()))
            .collect::<Result<_>>()?;
        let _ = writeln!(
            body,
            "    DeviceFacts {{\n        device: {},\n        page_first: {},\n        slots: {},\n        array_off: {:#x},\n        values_n: {},\n        template_percent: {:#x},\n        template_bipolar: {:#x},\n        template_mix: {:#x},\n        kit_ptr: {:#x},\n        kit_skew: {:#x},\n        send_cells: {},\n        send_index: [{}, {}],\n        send_template: {:#x},\n        sound_off: {:#x},\n        sound_stride: {:#x},\n        track_page: {},\n        tail_off: {:#x},\n        knob_block: {},\n        send_block: {},\n        tracks: {},\n        value_indices: [{}],\n    }},",
            v("DEVICE_ID")?,
            v("FX_PAGE_FIRST")?,
            v("LIMIT_FX_SLOTS")?,
            v("FX_ARRAY_OFF")?,
            v("FX_VALUES_N")?,
            v("FX_TPL_PERCENT")?,
            v("FX_TPL_BIPOLAR")?,
            v("FX_TPL_MIX")?,
            v("FX_KIT_PTR")?,
            v("FX_KIT_SKEW")?,
            v("LIMIT_SEND_SLOTS")?,
            v("FX_SEND_IDX_0")?,
            v("FX_SEND_IDX_1")?,
            v("FX_SEND_TEMPLATE")?,
            v("FX_SOUND_OFF")?,
            v("FX_SOUND_STRIDE")?,
            v("FX_TRACK_PAGE")?,
            v("FX_TAIL_OFF")?,
            v("ROWS_B2_OWNER")?,
            v("ROWS_B3_OWNER")?,
            v("TRACKS")?,
            idx.join(", ")
        );
        n += 1;
    }
    let _ = write!(
        s,
        "\n/// Every device file's effect page facts.\npub(super) static DEVICES: [DeviceFacts; {n}] = [\n{body}];\n"
    );
    Ok(s)
}

/// A C header of the contract maxima of `sdk/decl` `[limits.max]` that a ColdFire object shared by all devices checks against: the
/// DSP area's size is a device value, but the link's word offset (17 bits) is the contract's.
fn c_shared(module: &str) -> String {
    let max = crate::sdkgen::limits_max();
    format!(
        "/* {module}: {NOTE}. Contract maxima of sdk/sdk.toml [limits.max]. */\n\
         #define DL_AREA_MAX_BYTES {:#x}u /* [limits.max] dsp_area_bytes: the largest area the 17-bit word offset of a chunk reaches */\n\
         #define DL_AREA_MAX_WORDS {:#x}u /* the same in words */\n\
         #define DL_SLOT_WORDS {}u /* [dsp.slots] words: the slot block at the start of window 0 (DK_SLOTS of dk_stub.inc) */\n",
        max.dsp_area_bytes,
        max.dsp_area_bytes / 4,
        crate::sdkgen::dsp_slot_words()
    )
}

/// The `[[repack]]` entries of a module as C macros (`REPACK_<ROLE>_DEST`, `_STAGE_END`, `_LEN` and `_SHA256`, an initializer list of 32 bytes): the layout
/// that patchkit checks the stored stream against is the one the module's code uses, from one source.
fn c_repack(module: &str, repacks: &[crate::module::RepackDef]) -> Result<String> {
    if repacks.is_empty() {
        return Err(err!("{module}: a `c-repack` gen needs a [[repack]]"));
    }
    let mut s = format!("/* {module}: {NOTE}. The [[repack]] of module.toml. */\n");
    for r in repacks {
        let role = r.role.to_ascii_uppercase();
        let sha = crate::error::unhex(&r.sha256)
            .map_err(|_| err!("{module}: [[repack]] sha256 is not hex"))?;
        let bytes: Vec<String> = sha.iter().map(|b| format!("{b:#04x}")).collect();
        let _ = writeln!(s, "#define REPACK_{role}_DEST {:#x}u", r.dest);
        let _ = writeln!(s, "#define REPACK_{role}_STAGE_END {:#x}u", r.stage_end);
        let _ = writeln!(s, "#define REPACK_{role}_LEN {}u", r.len);
        let _ = writeln!(s, "#define REPACK_{role}_SHA256 {{ {} }}", bytes.join(", "));
    }
    Ok(s)
}

fn gas(module: &str, dev: &str, cs: &[C], emit: Option<&[&str]>) -> String {
    let mut s = format!("/* {module} on {dev}: {NOTE}. */\n");
    for k in cs
        .iter()
        .filter(|k| emit.is_none_or(|e| e.contains(&k.name)))
    {
        let _ = writeln!(
            s,
            "    .equ {}, {}    /* {} */",
            k.name,
            hex(k.value),
            k.note
        );
    }
    s
}

fn sharc(module: &str, dev: &str, cs: &[C], emit: Option<&[&str]>) -> String {
    let mut s = format!(
        "// {module} on {dev}: {NOTE}.\n// Decimal values: the assembler upper-cases macro text, which breaks `0x` literals after `+`.\n"
    );
    for k in cs
        .iter()
        .filter(|k| emit.is_none_or(|e| e.contains(&k.name)))
    {
        // the note goes on its own line: the assembler's preprocessor keeps a trailing comment in the macro body, where it would
        // swallow the rest of a line that uses the macro (`R3 = DL_TAIL_WORDS - 3;`)
        let _ = writeln!(s, "// {}\n#define {} {}", k.note, k.name, k.value);
    }
    s
}

/// Does the `uses` pattern match a constant name: an exact name, or a prefix and one trailing `*`?
fn uses_match(pattern: &str, name: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(prefix) => name.starts_with(prefix),
        None => name == pattern,
    }
}

/// The constant names a `gas` or `sharc` entry writes: those that its `uses` list names, in the order of `constants()`.
fn emitted_names(
    module: &str,
    g: &crate::module::GenDef,
    per_dev: &[(String, Vec<C>)],
) -> Result<Vec<&'static str>> {
    let at = format!("{module}: gen {}", g.path);
    if g.uses.is_empty() {
        return Err(err!(
            "{at}: a `{}` gen needs `uses`, the constants the module reads",
            g.kind
        ));
    }
    let all = &per_dev[0].1;
    for p in &g.uses {
        let stars = p.matches('*').count();
        if p.is_empty() || stars > 1 || (stars == 1 && !p.ends_with('*')) {
            return Err(err!(
                "{at}: `uses` pattern {p:?} must be a name, or a prefix and one trailing `*`"
            ));
        }
        if !all.iter().any(|k| uses_match(p, k.name)) {
            return Err(err!("{at}: `uses` {p:?} matches no device constant"));
        }
    }
    Ok(all
        .iter()
        .filter(|k| g.uses.iter().any(|p| uses_match(p, k.name)))
        .map(|k| k.name)
        .collect())
}

fn has_word(text: &str, word: &str) -> bool {
    let id = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let t = text.as_bytes();
    text.match_indices(word)
        .any(|(i, _)| (i == 0 || !id(t[i - 1])) && t.get(i + word.len()).is_none_or(|&b| !id(b)))
}

/// Every emitted name must occur as a word in a source file of the module (outputs of its own `[[gen]]` entries excluded).
fn check_sources(
    module: &str,
    g: &crate::module::GenDef,
    dir: &std::path::Path,
    outputs: &[std::path::PathBuf],
    exts: &[&str],
    names: &[&str],
) -> Result<()> {
    let mut texts = vec![];
    let mut dirs = vec![dir.to_path_buf()];
    while let Some(d) = dirs.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if p.is_dir() {
                if !(name.starts_with('.')
                    || ["build", "target", "node_modules", "tests"].contains(&name.as_str()))
                {
                    dirs.push(p);
                }
            } else if p.extension().is_some_and(|x| exts.iter().any(|w| x == *w))
                && !outputs.contains(&p)
            {
                if let Ok(t) = std::fs::read_to_string(&p) {
                    texts.push(t);
                }
            }
        }
    }
    let missing: Vec<&str> = names
        .iter()
        .copied()
        .filter(|n| !texts.iter().any(|t| has_word(t, n)))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(err!(
        "{module}: gen {}: the module's sources never use {}; remove them from `uses`",
        g.path,
        missing.join(", ")
    ))
}

/// Is the module built for the device: a `[targets]` key or a `ports` entry that starts with `<short>-` (TODO: the port file format, ports/, has no device field; the prefix is the identity, as in apps/web/src/data/modules.ts; finding 153); a module that lists neither is for every device.
fn targets_device(m: &crate::module::Manifest, short: &str) -> bool {
    let prefix = format!("{short}-");
    let listed = m.module.ports.iter().chain(m.targets.keys());
    let mut any = false;
    for t in listed {
        any = true;
        if t.starts_with(&prefix) {
            return true;
        }
    }
    !any
}

/// The tables of a device file as dotted paths (`input`, `input.keys`).
fn table_paths(t: &toml::Table) -> std::collections::BTreeSet<String> {
    fn walk(t: &toml::Table, prefix: &str, out: &mut std::collections::BTreeSet<String>) {
        for (k, v) in t {
            if let toml::Value::Table(sub) = v {
                let path = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                out.insert(path.clone());
                walk(sub, &path, out);
            }
        }
    }
    let mut out = std::collections::BTreeSet::new();
    walk(t, "", &mut out);
    out
}

fn ids_of(lib: &Library, roots: &[String]) -> Result<Vec<String>> {
    lib.with_requires(roots).map(|(ids, _)| ids)
}

/// A module names the tables of the device file that it reads (`[module] needs_device`, for example `input.keys`): every device (runtime target or not)
/// whose patch sets include the module (as a root or through `requires`) must have them. The generated constants of an absent table would be zeros, which no
/// module should run on. This whole-library check (`patchkit gen`) also refuses a module id of a patch set that the library does not have.
pub fn check_device_tables(lib: &Library, facts: &Facts) -> Result<()> {
    for (dev, e) in &facts.devices {
        for (set, roots) in &e.patch_sets {
            let (ids, _) = lib
                .with_requires(roots)
                .map_err(|x| err!("{dev}: patch set {set}: {x}"))?;
            for id in ids {
                let m = lib
                    .get(&id)
                    .ok_or_else(|| err!("{dev}: patch set {set}: unknown module {id}"))?;
                check_needs(dev, set, &id, &m.manifest.module.needs_device, e)?;
            }
            check_needed_when(
                lib,
                dev,
                &e.switches,
                &ids_of(lib, roots)?,
                &format!("patch set {set}"),
            )?;
        }
    }
    Ok(())
}

/// The same check for one module and the tables it declares (`needs`), for the generator of the module, `build` and `pack`. A device is checked when a patch set
/// lists the module; a set that cannot be resolved in this library (`pack --manifest`: no core modules) counts when the module is one of its roots, and is skipped
/// otherwise. Other modules are not looked at, so a device without a table never stops the build of a module that does not need it.
pub fn check_module_tables(lib: &Library, facts: &Facts, id: &str, needs: &[String]) -> Result<()> {
    if needs.is_empty() {
        return Ok(());
    }
    for (dev, e) in &facts.devices {
        for (set, roots) in &e.patch_sets {
            let includes = match lib.with_requires(roots) {
                Ok((ids, _)) => ids.iter().any(|i| i == id),
                Err(_) => roots.iter().any(|r| r == id),
            };
            if includes {
                check_needs(dev, set, id, needs, e)?;
            }
        }
    }
    Ok(())
}

fn check_needs(dev: &str, set: &str, id: &str, needs: &[String], e: &DeviceTables) -> Result<()> {
    for need in needs {
        if !e.tables.contains(need) {
            return Err(err!(
                "{dev}: patch set {set} includes {id}, which needs [{need}] in the device file"
            ));
        }
    }
    Ok(())
}

/// The files a module asks for with `[[gen]]` (empty: it asks for none). A module with `needs_device` is first checked against every device that patches it in.
pub fn generate(lib: &Library, facts: &Facts, module: &str) -> Result<Vec<GenFile>> {
    let m = lib
        .get(module)
        .ok_or_else(|| err!("unknown module {module}"))?;
    check_module_tables(lib, facts, module, &m.manifest.module.needs_device)?;
    if m.manifest.gens.is_empty() {
        return Ok(vec![]);
    }
    if facts.docs.is_empty() {
        return Err(err!(
            "{module}: [[gen]] needs device files with [board], [digikit] and [card.store]"
        ));
    }
    // a module gets files for the devices it is built for (`[targets]`, `ports`); a module that names none is for all of them
    let devs: Vec<&String> = facts
        .docs
        .keys()
        .filter(|d| targets_device(&m.manifest, d))
        .collect();
    if devs.is_empty() {
        return Ok(vec![]);
    }
    let mut per_dev: Vec<(String, Vec<C>)> = vec![];
    for dev in &devs {
        per_dev.push(((*dev).clone(), constants(lib, dev, &facts.docs[*dev])?));
    }
    let outputs: Vec<std::path::PathBuf> = m
        .manifest
        .gens
        .iter()
        .flat_map(|g| {
            devs.iter()
                .map(|dev| m.dir.join(g.path.replace("{dev}", dev)))
        })
        .collect();
    let mut out = vec![];
    for g in &m.manifest.gens {
        let picks = matches!(g.kind.as_str(), "gas" | "sharc");
        if !picks && !g.uses.is_empty() {
            return Err(err!(
                "{module}: a `{}` gen ({}) takes no `uses`",
                g.kind,
                g.path
            ));
        }
        let emit = if picks {
            let names = emitted_names(module, g, &per_dev)?;
            check_sources(
                module,
                g,
                &m.dir,
                &outputs,
                &["s", "S", "inc", "c", "h"],
                &names,
            )?;
            names
        } else {
            vec![]
        };
        match g.kind.as_str() {
            "gas-dkdv" => {
                if !g.path.contains("{dev}") {
                    return Err(err!(
                        "{module}: a `gas-dkdv` gen is one file per device: put {{dev}} in the path"
                    ));
                }
                for (dev, cs) in &per_dev {
                    let keys = facts.key_codes(dev)?;
                    out.push((
                        g.path.replace("{dev}", dev),
                        gas_dkdv(module, dev, cs, &keys)?,
                    ));
                }
            }
            "gas-dkdv-offsets" => {
                if g.path.contains("{dev}") {
                    return Err(err!(
                        "{module}: a `gas-dkdv-offsets` gen is one file for all devices"
                    ));
                }
                out.push((g.path.clone(), gas_dkdv_offsets(module)));
            }
            "rust-fx-tables" => {
                if g.path.contains("{dev}") {
                    return Err(err!(
                        "{module}: a `rust-fx-tables` gen is one file for all devices"
                    ));
                }
                out.push((g.path.clone(), rust_fx_tables(module, &per_dev)?));
            }
            "rust-service-device" => {
                if g.path.contains("{dev}") {
                    return Err(err!(
                        "{module}: a `rust-service-device` gen is one file for all devices"
                    ));
                }
                out.push((g.path.clone(), rust_service_device(module, facts, &devs)));
            }
            "rust-device-knob-facts" => {
                if g.path.contains("{dev}") {
                    return Err(err!(
                        "{module}: a `rust-device-knob-facts` gen is one file for all devices"
                    ));
                }
                out.push((g.path.clone(), rust_knob_facts(module, facts, &devs)?));
            }
            "rust-midi-panel" => {
                if g.path.contains("{dev}") {
                    return Err(err!(
                        "{module}: a `rust-midi-panel` gen is one file for all devices"
                    ));
                }
                out.push((g.path.clone(), rust_midi_panel(module, facts, &devs)));
            }
            "rust-feel-rows" => {
                if g.path.contains("{dev}") {
                    return Err(err!(
                        "{module}: a `rust-feel-rows` gen is one file for all devices"
                    ));
                }
                out.push((g.path.clone(), rust_feel_rows(module, facts, &devs)));
            }
            "rust-stock-combos" => {
                if g.path.contains("{dev}") {
                    return Err(err!(
                        "{module}: a `rust-stock-combos` gen is one file for all devices"
                    ));
                }
                out.push((g.path.clone(), rust_stock_combos(module, facts)?));
            }
            "rust-profiles" => {
                if g.path.contains("{dev}") {
                    return Err(err!(
                        "{module}: a `rust-profiles` gen is one file for all devices"
                    ));
                }
                out.push((g.path.clone(), rust_profiles(module, lib, facts)?));
            }
            "c-repack" => {
                if g.path.contains("{dev}") {
                    return Err(err!(
                        "{module}: a `c-repack` gen is one file for all devices"
                    ));
                }
                out.push((g.path.clone(), c_repack(module, &m.manifest.repack)?));
            }
            "c-shared" => {
                if g.path.contains("{dev}") {
                    return Err(err!(
                        "{module}: a `c-shared` gen is one file for all devices"
                    ));
                }
                out.push((g.path.clone(), c_shared(module)));
            }
            "gas" | "sharc" => {
                if !g.path.contains("{dev}") {
                    return Err(err!(
                        "{module}: a `{}` gen is one file per device: put {{dev}} in the path",
                        g.kind
                    ));
                }
                for (dev, cs) in &per_dev {
                    let text = if g.kind == "gas" {
                        gas(module, dev, cs, Some(&emit))
                    } else {
                        sharc(module, dev, cs, Some(&emit))
                    };
                    out.push((g.path.replace("{dev}", dev), text));
                }
            }
            "sharc-adapter" => {
                if !g.path.contains("{dev}") {
                    return Err(err!(
                        "{module}: a `sharc-adapter` gen is one file per device: put {{dev}} in the path"
                    ));
                }
                for dev in &devs {
                    let e = &facts.docs[*dev];
                    if e.caps & DEV_HAS_DSP == 0 {
                        continue;
                    }
                    let a = e
                        .adapter
                        .as_ref()
                        .ok_or_else(|| err!("{module}: {dev} has no [adapter.machine]"))?;
                    let mut constants = adapter_constants(a);
                    if let Some(p) = e.sample_pool.as_ref().filter(|p| p.ring_r_base != 0) {
                        constants.push(c(
                            "ADM_RING_R_BASE",
                            p.ring_r_base,
                            "[adapter.sample_pool] ring_r_base (byte address of the 16 R rings of 32 KiB, one per slot)",
                        ));
                    }
                    out.push((
                        g.path.replace("{dev}", dev),
                        sharc(module, dev, &constants, None),
                    ));
                }
            }
            "gas-sample-pool" => {
                if !g.path.contains("{dev}") {
                    return Err(err!(
                        "{module}: a `gas-sample-pool` gen is one file per device: put {{dev}} in the path"
                    ));
                }
                for dev in &devs {
                    let e = &facts.docs[*dev];
                    let p = e
                        .sample_pool
                        .as_ref()
                        .ok_or_else(|| err!("{module}: {dev} has no [adapter.sample_pool]"))?;
                    out.push((
                        g.path.replace("{dev}", dev),
                        gas(module, dev, &sample_pool_constants(p), None),
                    ));
                }
            }
            "header-dsp-memory" => {
                if !g.path.contains("{dev}") {
                    return Err(err!(
                        "{module}: a `header-dsp-memory` gen is one file per device: put {{dev}} in the path"
                    ));
                }
                for dev in &devs {
                    let e = &facts.docs[*dev];
                    let p = e
                        .sample_pool
                        .as_ref()
                        .ok_or_else(|| err!("{module}: {dev} has no [adapter.sample_pool]"))?;
                    out.push((
                        g.path.replace("{dev}", dev),
                        sharc(module, dev, &dsp_memory_constants(p), None),
                    ));
                }
            }
            "gas-peer-audio" | "header-peer-audio" => {
                let [dev] = devs.as_slice() else {
                    return Err(err!("{module}: peer audio layout needs one device"));
                };
                let entry = &facts.docs[*dev];
                let layout = entry
                    .peer_layout
                    .as_ref()
                    .filter(|_| entry.dsp_kind == "Peer")
                    .ok_or_else(|| err!("{module}: {dev} has no peer audio layout"))?;
                let constants = layout.constants(dev, entry.digikit.id, dyn_range(lib, dev)?)?;
                let text = if g.kind == "gas-peer-audio" {
                    gas(module, dev, &constants, None)
                } else {
                    // the header carries the wire numbers too (`wire.h` takes them from here); the assembler needs none of them
                    let mut all = constants;
                    all.extend(
                        crate::peer_wire::defines()
                            .into_iter()
                            .map(|(name, value)| C {
                                name,
                                value,
                                note: "peer wire (packages/patchkit-gen/src/peer_wire.rs)",
                            }),
                    );
                    sharc(module, dev, &all, None)
                };
                out.push((g.path.clone(), text));
            }
            "rust-peer-wire" => {
                if g.path.contains("{dev}") {
                    return Err(err!(
                        "{module}: a `rust-peer-wire` gen is one file for all devices"
                    ));
                }
                out.push((g.path.clone(), crate::peer_wire::rust(module, NOTE)));
            }
            "gas-card-guard" => {
                if !g.path.contains("{dev}") {
                    return Err(err!(
                        "{module}: a `gas-card-guard` gen is one file per device: put {{dev}} in the path"
                    ));
                }
                for dev in &devs {
                    let e = &facts.docs[*dev];
                    let gf = e.guard.as_ref().filter(|g| g.enabled).ok_or_else(|| {
                        err!("{module}: {dev} has no [card.guard] with enabled = true")
                    })?;
                    out.push((
                        g.path.replace("{dev}", dev),
                        gas(module, dev, &guard_constants(gf), None),
                    ));
                }
            }
            "sharc-dsp-memory" => {
                if !g.path.contains("{dev}") {
                    return Err(err!(
                        "{module}: a `sharc-dsp-memory` gen is one file per device: put {{dev}} in the path"
                    ));
                }
                for dev in &devs {
                    let e = &facts.docs[*dev];
                    // a device that borrows the stock pool has no range and no DSP receiver
                    let Some(p) = e.sample_pool.as_ref().filter(|p| p.ddr_bytes != 0) else {
                        continue;
                    };
                    out.push((
                        g.path.replace("{dev}", dev),
                        sharc(module, dev, &dsp_memory_dsp_constants(p), None),
                    ));
                }
            }
            k => return Err(err!("{module}: unknown gen kind {k:?}")),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod sample_pool_tests {
    use super::*;

    fn pool(base: u64, bytes: u64) -> Option<AdapterSamplePool> {
        Some(AdapterSamplePool {
            slot_floor: 0,
            ddr_base: base,
            ddr_bytes: bytes,
            ring_r_base: 0,
        })
    }

    #[test]
    fn range_must_clear_the_stock_writes_and_stay_in_the_alias() {
        assert!(sample_pool_facts("dn2", pool(0x8053_1000, 0x1000_0000)).is_ok());
        assert!(sample_pool_facts("dn2", pool(0x9ff0_0000, 0x10_0000)).is_ok());
        // below the last stock write seen (finding 106)
        assert!(sample_pool_facts("dn2", pool(0x8053_0000, 0x1000)).is_err());
        // past the end of the NW32 alias
        assert!(sample_pool_facts("dn2", pool(0x9ff0_0000, 0x20_0000)).is_err());
        // no range at all is a device that borrows the stock pool
        assert!(sample_pool_facts("dt2", pool(0, 0)).is_ok());
    }

    #[test]
    fn the_r_rings_sit_outside_the_pool_and_inside_the_alias() {
        let rings = |base: u64, ring: u64| {
            Some(AdapterSamplePool {
                slot_floor: 0,
                ddr_base: base,
                ddr_bytes: 0x0ff8_0000,
                ring_r_base: ring,
            })
        };
        // the top of the pool range, as in devices/digitone-ii.toml
        assert!(sample_pool_facts("dn2", rings(0x8053_1000, 0x904b_1000)).is_ok());
        // inside the pool
        assert!(sample_pool_facts("dn2", rings(0x8053_1000, 0x9000_0000)).is_err());
        // half inside the pool
        assert!(sample_pool_facts("dn2", rings(0x8053_1000, 0x9049_1000)).is_err());
        // below the last stock write, unaligned, past the alias
        assert!(sample_pool_facts("dn2", rings(0x8053_1000, 0x8053_0000)).is_err());
        assert!(sample_pool_facts("dn2", rings(0x8053_1000, 0x904b_1800)).is_err());
        assert!(sample_pool_facts("dn2", rings(0x8053_1000, 0x9ff8_1000)).is_err());
        // none
        assert!(sample_pool_facts("dn2", rings(0x8053_1000, 0)).is_ok());
    }

    #[test]
    fn dsp_constants_are_the_nw32_view_of_the_range() {
        let p = SamplePoolF {
            slot_floor: 0,
            ddr_base: 0x8053_1000,
            ddr_bytes: 0x1000_0000,
            ring_r_base: 0,
        };
        let c = dsp_memory_dsp_constants(&p);
        assert_eq!(
            (c[0].name, c[0].value),
            ("DSP_MEMORY_BASE_NW32", 0x1014_c400)
        );
        assert_eq!((c[1].name, c[1].value), ("DSP_MEMORY_PAGES", 65536));
    }
}

#[cfg(test)]
mod guard_tests {
    use super::*;

    fn device_card(file: &str) -> Card {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../devices")
            .join(file);
        let text = std::fs::read_to_string(&path).unwrap();
        let t: toml::Table = toml::from_str(&text).unwrap();
        t["card"].clone().try_into().unwrap()
    }

    fn rows(g: &GuardF) -> Vec<(Who, u64, u64)> {
        g.rows.iter().map(|r| (r.who, r.first, r.end)).collect()
    }

    fn row(who: &str, first: u64, end: u64) -> GuardRowDoc {
        GuardRowDoc {
            who: who.into(),
            first,
            end,
        }
    }

    /// The Syntakt card with its guard rows replaced.
    fn st_with(rows: Vec<GuardRowDoc>) -> Card {
        let mut c = device_card("syntakt.toml");
        c.guard = Some(GuardDoc {
            enabled: true,
            row: rows,
        });
        c
    }

    fn err_of(c: &Card) -> String {
        guard_facts("st", c).err().expect("refused").0
    }

    #[test]
    fn the_syntakt_rows_are_the_tight_stock_window_and_the_store() {
        let g = guard_facts("st", &device_card("syntakt.toml"))
            .unwrap()
            .unwrap();
        assert!(g.enabled);
        assert_eq!(
            rows(&g),
            [
                (Who::Stock, 0, 0x18_0000),
                (Who::Runtime, 0x20_0000, 0x30_0000)
            ]
        );
    }

    #[test]
    fn a_device_without_rows_gets_the_defaults_and_its_items_fit() {
        // stock = [0, store.first), runtime = the store; the +Drive of the DT2 ends at path_fs.end_sector, below the store
        let dt2 = guard_facts("dt2", &device_card("digitakt-ii.toml"))
            .unwrap()
            .unwrap();
        assert!(!dt2.enabled);
        assert_eq!(
            rows(&dt2),
            [
                (Who::Stock, 0, 0x2df_1000),
                (Who::Runtime, 0x2df_1000, 0x2e1_a000)
            ]
        );
        let dn2 = guard_facts("dn2", &device_card("digitone-ii.toml"))
            .unwrap()
            .unwrap();
        assert_eq!(
            rows(&dn2),
            [
                (Who::Stock, 0, 0x80_0000),
                (Who::Runtime, 0x80_0000, 0x2e1_a000)
            ]
        );
    }

    #[test]
    fn a_card_without_the_table_has_no_guard() {
        let mut c = device_card("syntakt.toml");
        c.guard = None;
        assert!(guard_facts("st", &c).unwrap().is_none());
    }

    #[test]
    fn a_stock_row_that_is_too_tight_for_a_card_item_is_refused() {
        // the project pool ends at 0x180000: one sector less and the last project slot is outside
        let e = err_of(&st_with(vec![
            row("stock", 0, 0x17_ffff),
            row("runtime", 0x20_0000, 0x30_0000),
        ]));
        assert!(
            e.contains("pools.projects") && e.contains("not inside one stock row"),
            "{e}"
        );
        // a row that starts above the header sector
        let e = err_of(&st_with(vec![
            row("stock", 1, 0x18_0000),
            row("runtime", 0x20_0000, 0x30_0000),
        ]));
        assert!(e.contains("header_sector"), "{e}");
    }

    #[test]
    fn rows_may_not_reach_the_store_overlap_or_leave_the_store_partly_open() {
        let e = err_of(&st_with(vec![
            row("stock", 0, 0x20_0001),
            row("runtime", 0x20_0000, 0x30_0000),
        ]));
        assert!(
            e.contains("overlap") || e.contains("reaches the store"),
            "{e}"
        );
        let e = err_of(&st_with(vec![
            row("stock", 0, 0x18_0000),
            row("runtime", 0x20_0000, 0x2f_0000),
        ]));
        assert!(e.contains("runtime rows must together be the store"), "{e}");
        let e = err_of(&st_with(vec![
            row("stock", 0, 0x18_0000),
            row("runtime", 0x20_0000, 0x30_0001),
        ]));
        assert!(e.contains("runtime rows must together be the store"), "{e}");
        let e = err_of(&st_with(vec![row("stock", 0, 0x18_0000)]));
        assert!(e.contains("runtime rows must together be the store"), "{e}");
        // a stock row inside the store
        let e = err_of(&st_with(vec![
            row("stock", 0, 0x18_0000),
            row("stock", 0x28_0000, 0x29_0000),
            row("runtime", 0x20_0000, 0x30_0000),
        ]));
        assert!(
            e.contains("overlap") || e.contains("reaches the store"),
            "{e}"
        );
    }

    #[test]
    fn rows_are_checked_for_their_shape() {
        let e = err_of(&st_with(vec![
            row("host", 0, 0x18_0000),
            row("runtime", 0x20_0000, 0x30_0000),
        ]));
        assert!(e.contains("\"stock\" or \"runtime\""), "{e}");
        let e = err_of(&st_with(vec![
            row("stock", 0x18_0000, 0x18_0000),
            row("runtime", 0x20_0000, 0x30_0000),
        ]));
        assert!(e.contains("first < end"), "{e}");
        // rows are u32 in the generated table: an end above 0xFFFFFFFF is refused
        let e = err_of(&st_with(vec![
            row("stock", 0, 0x18_0000),
            row("runtime", 0x20_0000, 0x30_0000),
            row("stock", 0x4000_0000, 0x1_0000_0000),
        ]));
        assert!(e.contains("0xFFFFFFFF"), "{e}");
        let mut c = device_card("syntakt.toml");
        c.store = None;
        let e = err_of(&c);
        assert!(e.contains("needs [card.store]"), "{e}");
        // nine stock rows that do not touch
        let mut many: Vec<GuardRowDoc> = (0..9)
            .map(|i| row("stock", i * 0x1_0000, i * 0x1_0000 + 0x8000))
            .collect();
        many.push(row("runtime", 0x20_0000, 0x30_0000));
        let e = err_of(&st_with(many));
        assert!(e.contains("at most 8 rows"), "{e}");
    }

    #[test]
    fn touching_rows_of_one_class_are_merged() {
        let g = guard_facts(
            "st",
            &st_with(vec![
                row("stock", 0x8_0000, 0x18_0000),
                row("stock", 0, 0x8_0000),
                row("runtime", 0x20_0000, 0x30_0000),
            ]),
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            rows(&g),
            [
                (Who::Stock, 0, 0x18_0000),
                (Who::Runtime, 0x20_0000, 0x30_0000)
            ]
        );
    }

    #[test]
    fn the_constants_hold_the_rows_and_zero_the_unused_slots() {
        let g = guard_facts("st", &device_card("syntakt.toml"))
            .unwrap()
            .unwrap();
        let v: BTreeMap<&str, i64> = guard_constants(&g)
            .into_iter()
            .map(|k| (k.name, k.value))
            .collect();
        assert_eq!(v["CG_N"], 2);
        assert_eq!(
            (v["CG_FIRST_0"], v["CG_END_0"], v["CG_WHO_0"]),
            (0, 0x18_0000, 0)
        );
        assert_eq!(
            (v["CG_FIRST_1"], v["CG_END_1"], v["CG_WHO_1"]),
            (0x20_0000, 0x30_0000, 1)
        );
        assert_eq!((v["CG_FIRST_2"], v["CG_END_2"], v["CG_WHO_7"]), (0, 0, 0));
        assert_eq!(v.len(), 1 + 3 * GUARD_MAX);
    }
}

#[cfg(test)]
mod feel_tests {
    use super::*;
    use patchkit_module::feel_model::FeelModel;

    const ALL: [&str; 7] = ["encoder", "fader", "pan", "onoff", "tune", "play", "slot"];

    fn model(roles: &[&str], extra: &str) -> FeelModel {
        let mut t = String::new();
        for r in roles {
            t += &format!("[roles.{r}]\nclass = \"B\"\nmult = 1\ncoarse_mult = 4\n");
        }
        t += extra;
        toml::from_str(&t).unwrap()
    }

    #[test]
    fn a_device_has_to_map_every_role() {
        assert_eq!(feel_roles("x", &model(&ALL, "")).unwrap().len(), 7);
        let err = feel_roles("x", &model(&ALL[..6], "")).unwrap_err();
        assert!(err.to_string().contains("roles.slot] is missing"), "{err}");
    }

    #[test]
    fn a_name_that_is_no_role_or_no_class_is_refused() {
        let extra = "[roles.knob]\nclass = \"B\"\nmult = 1\ncoarse_mult = 4\n";
        let err = feel_roles("x", &model(&ALL, extra)).unwrap_err();
        assert!(
            err.to_string().contains("roles.knob] is not a role"),
            "{err}"
        );
        let mut m = model(&ALL, "");
        m.roles.get_mut("pan").unwrap().class = "Q".into();
        let err = feel_roles("x", &m).unwrap_err();
        assert!(err.to_string().contains("class `Q`"), "{err}");
    }

    #[test]
    fn the_word_scale_defaults_to_one() {
        let rows = feel_roles("x", &model(&ALL, "")).unwrap();
        assert!(rows.iter().all(|r| r.word_scale == 1));
    }
}

#[cfg(test)]
mod click_tests {
    use super::*;

    fn first_encoder(file: &str) -> u64 {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../devices")
            .join(file);
        let t: toml::Table = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let input: InputDoc = t["input"].clone().try_into().unwrap();
        click_facts(file, Some(&input)).unwrap()
    }

    #[test]
    fn every_device_gives_the_encoder_click_base_in_input_click() {
        assert_eq!(first_encoder("digitakt-ii.toml"), 41);
        assert_eq!(first_encoder("digitone-ii.toml"), 41);
        assert_eq!(first_encoder("syntakt.toml"), 40);
    }
}

#[cfg(test)]
mod key_label_tests {
    use super::*;

    fn refused(labels: &str) -> bool {
        let input: InputDoc = toml::from_str(&format!(
            "backend = \"panel-uart\"\n[key_labels]\n{labels}\n"
        ))
        .unwrap();
        key_label_facts("x", Some(&input)).is_err()
    }

    #[test]
    fn a_label_differs_from_its_name_and_from_every_other_key() {
        assert!(!refused("SRC = \"SYN\""));
        assert!(refused("SRC = \"SRC\""));
        assert!(refused("SOURCE = \"SYN\""));
        assert!(refused("SRC = \"\""));
        assert!(refused("SRC = \"AMP\""));
        assert!(refused("SRC = \"SYN\"\nMOD = \"SYN\""));
        // a name that another key gave up is free
        assert!(!refused("SRC = \"SYN\"\nMOD = \"SRC\""));
    }
}

#[cfg(test)]
mod swallowed_release_tests {
    use super::*;

    fn input(toml_text: &str) -> InputDoc {
        toml::from_str(toml_text).unwrap()
    }

    #[test]
    fn a_chord_naming_a_key_the_device_lacks_is_refused() {
        let bad = input(
            "backend = \"panel-uart\"\n[keys]\nFUNC = 1\n[swallowed_release]\nheld = \"FUNC\"\nkey = \"DOWN\"\n",
        );
        assert!(swallowed_release_facts("x", Some(&bad)).is_err());
        let good = input(
            "backend = \"panel-uart\"\n[keys]\nFUNC = 1\nDOWN = 2\n[swallowed_release]\nheld = \"FUNC\"\nkey = \"DOWN\"\n",
        );
        assert!(swallowed_release_facts("x", Some(&good)).is_ok());
    }
}

/// The outputs of `patchkit gen` for the SDK: those of `sdkgen::generate` and the key table of the device files.
pub fn sdk_files(root: &std::path::Path) -> Result<Vec<(String, String)>> {
    #[allow(unused_mut)]
    let mut files = crate::sdkgen::generate(root)?;
    // the device files are read from disk: not in the browser build
    #[cfg(not(target_arch = "wasm32"))]
    {
        let facts = crate::devgen::Facts::from_dir(&root.join("devices"))?;
        files.push((
            crate::sdkgen::C_KEYS_OUT.to_string(),
            crate::devgen::keys_h(&facts)?,
        ));
        files.push((
            crate::sdkgen::C_KEY_LABELS_OUT.to_string(),
            crate::devgen::key_labels_h(&facts),
        ));
    }
    Ok(files)
}
