use super::*;
use crate::snap::{Reader, Writer};

/// The Syntakt's `[adapter.peer_audio]` (devices/syntakt.toml).
pub(crate) const GEO: Geometry = Geometry {
    tracks: 8,
    voice_types: 4,
    voice_stride: 0x4000,
    voice_code_bytes: 0x2000,
    pool_entries: 16,
    heap_bytes: 64_931_840,
};

pub(crate) struct Fake(pub [u32; WIRE_WORDS]);

impl WireWindow for Fake {
    fn word(&self, index: usize) -> u32 {
        self.0[index]
    }
    fn set_word(&mut self, index: usize, value: u32) {
        self.0[index] = value;
    }
}

/// MAIN posts one request and the model runs one frame.
fn post(
    m: &mut PeerWireModel,
    w: &mut Fake,
    c: u32,
    bank: u32,
    generation: u32,
    offset: u32,
    count: u32,
) -> Result<i32, PeerWireError> {
    for (i, v) in [
        (word::COMMAND, c),
        (word::BANK, bank),
        (word::GENERATION, generation),
        (word::OFFSET, offset),
        (word::COUNT, count),
    ] {
        w.set_word(i, v);
    }
    w.set_word(word::REQUEST, w.word(word::RESPONSE).wrapping_add(1));
    m.frame(w)?;
    assert_eq!(w.word(word::RESPONSE), w.word(word::REQUEST));
    Ok(w.word(word::RESULT) as i32)
}

fn put_pcm(w: &mut Fake, halves: &[u16]) {
    for (i, pair) in halves.chunks(2).enumerate() {
        w.set_word(
            word::PCM + i,
            (u32::from(pair[0]) << 16) | u32::from(*pair.get(1).unwrap_or(&0)),
        );
    }
}

fn fresh() -> (PeerWireModel, Fake) {
    let mut w = Fake([0xbeef_beef; WIRE_WORDS]);
    let mut m = PeerWireModel::new(GEO);
    m.frame(&mut w).unwrap();
    (m, w)
}

/// A packed voice of two halfwords of code with a two-entry pool: the header of peer/payload.h.
fn voice(pool_entries: u32) -> Vec<u16> {
    let mut words = [0u32; 22];
    words[0] = 0x444b_5056;
    words[1] = 3;
    words[4] = 0;
    words[5] = 2;
    words[6] = 1;
    words[7] = 1;
    words[8] = 1;
    words[9] = 128;
    words[10] = 16;
    words[11] = 4;
    words[12] = if pool_entries == 0 { 0 } else { 64 };
    words[13] = pool_entries;
    for w in &mut words[14..22] {
        *w = 0xffff_ffff;
    }
    let mut halves: Vec<u16> = words
        .iter()
        .flat_map(|w| [(w >> 16) as u16, *w as u16])
        .collect();
    halves.extend([0x4e75, 0x4e75]);
    halves
}

fn install(m: &mut PeerWireModel, w: &mut Fake, bank: u32, kit: u32, pool_entries: u32) -> i32 {
    let halves = voice(pool_entries);
    put_pcm(w, &halves);
    let staged = post(
        m,
        w,
        Command::VoiceWrite as u32,
        bank,
        7,
        0,
        halves.len() as u32,
    )
    .unwrap();
    if staged != REPLY_OK {
        return staged;
    }
    put_pcm(w, &[0, 0, 0, 0, 0, 0, 0, 0, 10, 10, 10, 10, 10, 10, 10, 10]);
    post(
        m,
        w,
        Command::VoiceInstall as u32,
        bank,
        7,
        kit << 8,
        halves.len() as u32,
    )
    .unwrap()
}

#[test]
fn the_first_frame_writes_the_epoch_before_the_version_and_the_heartbeat_runs() {
    let (mut m, mut w) = fresh();
    assert_eq!(w.word(word::VERSION), VERSION);
    assert_ne!(w.word(word::EPOCH), 0);
    assert_eq!(w.word(word::HEARTBEAT), 1);
    m.frame(&mut w).unwrap();
    m.frame(&mut w).unwrap();
    assert_eq!(w.word(word::HEARTBEAT), 3);
    assert_eq!((w.word(word::REQUEST), w.word(word::RESPONSE)), (0, 0));
}

#[test]
fn a_command_that_is_not_in_the_enum_stops_the_run_and_leaves_the_request_unanswered() {
    let (mut m, mut w) = fresh();
    for number in [0, 1, 4, 8, 9, 12, 21, 0xffff] {
        w.set_word(word::COMMAND, number);
        w.set_word(word::REQUEST, 9);
        let error = m.frame(&mut w).unwrap_err();
        assert!(error.0.contains(&format!("command {number}")), "{error}");
        assert_eq!(w.word(word::RESPONSE), 0);
    }
}

#[test]
fn stats_answers_zeros() {
    let (mut m, mut w) = fresh();
    put_pcm(&mut w, &[1; 64]);
    assert_eq!(
        post(&mut m, &mut w, Command::Stats as u32, 0, 0, 0, 0).unwrap(),
        REPLY_OK
    );
    assert!((0..26).all(|i| w.word(word::PCM + i) == 0) && w.word(word::PCM + 26) != 0);
}

/// The renderer slot commands answer as `peer/renderer.h` and frame.c do: validation, the staged chunk bookkeeping, RETIRE with no renderer
/// active, and `renderer_generation` after each command.
#[test]
fn the_renderer_commands_validate_as_the_receiver_does() {
    use super::layout::CHUNK_FRAMES;
    use super::renderer::{RENDER_ABI, RENDERER_WORDS};
    let (mut m, mut w) = fresh();
    let send =
        |m: &mut PeerWireModel, w: &mut Fake, c: Command, token: u32, off: u32, count: u32| {
            post(m, w, c as u32, 0, token, off, count).unwrap()
        };
    let (write, activate, retire) = (
        Command::WriteRenderer,
        Command::ActivateRenderer,
        Command::RetireRenderer,
    );
    // nothing active: retire is INVALID
    assert_eq!(send(&mut m, &mut w, retire, 0, 0, 0), REPLY_INVALID);
    // write: generation 0 (not above the last), count 0, count over the chunk, past the slot
    assert_eq!(send(&mut m, &mut w, write, 0, 0, 4), REPLY_INVALID);
    assert_eq!(send(&mut m, &mut w, write, 1, 0, 0), REPLY_INVALID);
    assert_eq!(
        send(&mut m, &mut w, write, 1, 0, CHUNK_FRAMES + 1),
        REPLY_INVALID
    );
    assert_eq!(
        send(&mut m, &mut w, write, 1, RENDERER_WORDS - 1, 2),
        REPLY_INVALID
    );
    assert_eq!(
        send(&mut m, &mut w, write, 1, RENDERER_WORDS + 1, 1),
        REPLY_INVALID
    );
    // a continuation needs the staged offset and generation
    assert_eq!(send(&mut m, &mut w, write, 1, 4, 4), REPLY_INVALID);
    assert_eq!(send(&mut m, &mut w, write, 1, 0, 4), REPLY_OK);
    assert_eq!(send(&mut m, &mut w, write, 2, 4, 4), REPLY_INVALID);
    assert_eq!(send(&mut m, &mut w, write, 1, 3, 4), REPLY_INVALID);
    assert_eq!(send(&mut m, &mut w, write, 1, 4, 4), REPLY_OK);
    // activate: the ABI in offset, the staged generation and word count
    assert_eq!(
        send(&mut m, &mut w, activate, 1, RENDER_ABI + 1, 8),
        REPLY_INVALID
    );
    assert_eq!(
        send(&mut m, &mut w, activate, 0, RENDER_ABI, 8),
        REPLY_INVALID
    );
    assert_eq!(
        send(&mut m, &mut w, activate, 2, RENDER_ABI, 8),
        REPLY_INVALID
    );
    assert_eq!(
        send(&mut m, &mut w, activate, 1, RENDER_ABI, 7),
        REPLY_INVALID
    );
    assert_eq!(w.word(word::RENDERER_GENERATION), 0);
    assert_eq!(send(&mut m, &mut w, activate, 1, RENDER_ABI, 8), REPLY_OK);
    assert_eq!(w.word(word::RENDERER_GENERATION), 1);
    // staging is spent; a generation not above the active one is refused
    assert_eq!(
        send(&mut m, &mut w, activate, 1, RENDER_ABI, 8),
        REPLY_INVALID
    );
    assert_eq!(send(&mut m, &mut w, write, 1, 0, 4), REPLY_INVALID);
    assert_eq!(send(&mut m, &mut w, write, 2, 0, 4), REPLY_OK);
    // retire names the active generation
    assert_eq!(send(&mut m, &mut w, retire, 2, 0, 0), REPLY_INVALID);
    assert_eq!(send(&mut m, &mut w, retire, 1, 0, 0), REPLY_OK);
    assert_eq!(w.word(word::RENDERER_GENERATION), 0);
    assert_eq!(send(&mut m, &mut w, retire, 1, 0, 0), REPLY_INVALID);
    // retire cleared the staging
    assert_eq!(
        send(&mut m, &mut w, activate, 2, RENDER_ABI, 4),
        REPLY_INVALID
    );
}

#[test]
fn a_voice_installs_once_and_a_second_type_cannot_take_its_machine_type() {
    let (mut m, mut w) = fresh();
    assert_eq!(install(&mut m, &mut w, 1, 0x30, 2), REPLY_OK);
    assert_eq!(w.word(word::VOICE_TYPES), 1);
    assert_eq!(install(&mut m, &mut w, 1, 0x30, 2), REPLY_IN_USE);
    assert_eq!(install(&mut m, &mut w, 2, 0x30, 2), REPLY_INVALID);
    assert_eq!(install(&mut m, &mut w, 2, 0x31, 0), REPLY_OK);
    assert_eq!(w.word(word::VOICE_TYPES), 3);
    assert_eq!(
        post(&mut m, &mut w, Command::VoiceRetire as u32, 1, 0, 0, 0).unwrap(),
        REPLY_OK
    );
    assert_eq!(w.word(word::VOICE_TYPES), 2);
    assert_eq!(install(&mut m, &mut w, 1, 0x30, 2), REPLY_OK);
}

#[test]
fn the_silent_type_and_the_refusals_of_an_install() {
    let (mut m, mut w) = fresh();
    assert_eq!(
        post(
            &mut m,
            &mut w,
            Command::VoiceInstall as u32,
            3,
            0,
            0x4000,
            0
        )
        .unwrap(),
        REPLY_OK
    );
    assert_eq!(w.word(word::VOICE_TYPES), 4);
    // a type out of range, no machine type, a stray offset bit, a count that was not staged
    assert_eq!(
        post(&mut m, &mut w, Command::VoiceInstall as u32, 5, 0, 0x100, 0).unwrap(),
        REPLY_INVALID
    );
    assert_eq!(
        post(&mut m, &mut w, Command::VoiceInstall as u32, 1, 0, 0, 0).unwrap(),
        REPLY_INVALID
    );
    assert_eq!(
        post(&mut m, &mut w, Command::VoiceInstall as u32, 1, 0, 0x102, 0).unwrap(),
        REPLY_INVALID
    );
    assert_eq!(
        post(
            &mut m,
            &mut w,
            Command::VoiceInstall as u32,
            1,
            9,
            0x100,
            46
        )
        .unwrap(),
        REPLY_INVALID
    );
    // a header with another ABI
    let mut halves = voice(0);
    halves[3] = 2;
    put_pcm(&mut w, &halves);
    assert_eq!(
        post(&mut m, &mut w, Command::VoiceWrite as u32, 1, 7, 0, 46).unwrap(),
        REPLY_OK
    );
    assert_eq!(
        post(
            &mut m,
            &mut w,
            Command::VoiceInstall as u32,
            1,
            7,
            0x100,
            46
        )
        .unwrap(),
        REPLY_INVALID
    );
    assert_eq!(w.word(word::VOICE_TYPES), 4);
    // a chunk out of order
    assert_eq!(
        post(&mut m, &mut w, Command::VoiceWrite as u32, 1, 7, 99, 4).unwrap(),
        REPLY_INVALID
    );
    assert_eq!(
        post(&mut m, &mut w, Command::VoiceCount as u32, 0, 0, 0, 2).unwrap(),
        REPLY_INVALID
    );
    assert_eq!(
        post(&mut m, &mut w, Command::VoiceCount as u32, 0, 0, 100, 1).unwrap(),
        REPLY_OK
    );
}

fn pool(
    m: &mut PeerWireModel,
    w: &mut Fake,
    c: Command,
    index: u32,
    generation: u32,
    offset: u32,
    count: u32,
) -> i32 {
    post(m, w, c as u32, (1 << 16) | index, generation, offset, count).unwrap()
}

#[test]
fn a_sample_goes_through_reserve_write_publish_clear_and_the_token_changes_every_reserve() {
    let (mut m, mut w) = fresh();
    install(&mut m, &mut w, 1, 0x30, 2);
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolReserve, 0, 44_100, 0, 500),
        REPLY_OK
    );
    let token = w.word(word::GENERATION);
    assert_ne!(token, 0);
    // wrong token, out of order, past the reservation, publish before everything is written
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolWrite, 0, token + 1, 0, 100),
        REPLY_INVALID
    );
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolWrite, 0, token, 100, 100),
        REPLY_INVALID
    );
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolWrite, 0, token, 0, 600),
        REPLY_INVALID
    );
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolPublish, 0, token, 0, 0),
        REPLY_INVALID
    );
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolWrite, 0, token, 0, 224),
        REPLY_OK
    );
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolWrite, 0, token, 224, 224),
        REPLY_OK
    );
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolWrite, 0, token, 448, 53),
        REPLY_INVALID
    );
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolWrite, 0, token, 448, 52),
        REPLY_OK
    );
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolPublish, 0, token, 0, 0),
        REPLY_OK
    );
    // published: a write is refused, the sample's space is held until it is cleared
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolWrite, 0, token, 500, 1),
        REPLY_INVALID
    );
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolClear, 0, 0, 0, 0),
        REPLY_OK
    );
    // a replacement is a new token; an entry past the type's table or an uninstalled type is INVALID
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolReserve, 0, 44_100, 0, 100),
        REPLY_OK
    );
    assert!(w.word(word::GENERATION) > token);
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolReserve, 2, 44_100, 0, 100),
        REPLY_INVALID
    );
    assert_eq!(
        post(
            &mut m,
            &mut w,
            Command::PoolReserve as u32,
            2 << 16,
            44_100,
            0,
            100
        )
        .unwrap(),
        REPLY_INVALID
    );
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolReserve, 0, 0, 0, 100),
        REPLY_INVALID
    );
}

#[test]
fn an_empty_heap_has_one_free_run_of_all_of_it() {
    let (mut m, mut w) = fresh();
    assert_eq!(
        post(&mut m, &mut w, Command::PoolFree as u32, 0, 0, 0, 0).unwrap(),
        REPLY_OK
    );
    assert_eq!(w.word(word::GENERATION), GEO.heap_bytes / 2);
}

#[test]
fn the_heap_is_shared_by_the_entries_and_a_reserve_that_does_not_fit_is_no_space() {
    let (mut m, mut w) = fresh();
    install(&mut m, &mut w, 1, 0x30, 2);
    let frames = GEO.heap_bytes / 2;
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolReserve, 0, 8000, 0, frames + 1),
        REPLY_NO_SPACE
    );
    assert_eq!(
        pool(
            &mut m,
            &mut w,
            Command::PoolReserve,
            0,
            8000,
            0,
            frames - 1000
        ),
        REPLY_OK
    );
    let token = w.word(word::GENERATION);
    assert_eq!(
        post(&mut m, &mut w, Command::PoolFree as u32, 0, 0, 0, 0).unwrap(),
        REPLY_OK
    );
    assert_eq!(w.word(word::GENERATION), 1000);
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolReserve, 1, 8000, 0, 1001),
        REPLY_NO_SPACE
    );
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolReserve, 1, 8000, 0, 1000),
        REPLY_OK
    );
    // entry 0 is replaced by a smaller sample: its space is reused at once, and a clear gives the heap back at the end of the frame
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolReserve, 0, 8000, 0, 10),
        REPLY_OK
    );
    assert!(w.word(word::GENERATION) > token);
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolClear, 0, 0, 0, 0),
        REPLY_OK
    );
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolClear, 0, 0, 0, 0),
        REPLY_OK
    );
    assert_eq!(
        post(&mut m, &mut w, Command::PoolFree as u32, 0, 0, 0, 0).unwrap(),
        REPLY_OK
    );
    assert_eq!(w.word(word::GENERATION), frames - 1000);
}

#[test]
fn a_retire_that_keeps_the_pool_lets_the_same_geometry_adopt_it_and_a_plain_retire_empties_it() {
    let (mut m, mut w) = fresh();
    install(&mut m, &mut w, 1, 0x30, 2);
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolReserve, 0, 8000, 0, 100),
        REPLY_OK
    );
    let token = w.word(word::GENERATION);
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolWrite, 0, token, 0, 100),
        REPLY_OK
    );
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolPublish, 0, token, 0, 0),
        REPLY_OK
    );
    assert_eq!(
        post(&mut m, &mut w, Command::VoiceRetire as u32, 1, 0, 1, 0).unwrap(),
        REPLY_OK
    );
    // the type is not installed, so its pool is refused meanwhile
    assert_eq!(
        pool(&mut m, &mut w, Command::PoolClear, 0, 0, 0, 0),
        REPLY_INVALID
    );
    let halves = voice(2);
    put_pcm(&mut w, &halves);
    post(&mut m, &mut w, Command::VoiceWrite as u32, 1, 7, 0, 46).unwrap();
    put_pcm(
        &mut w,
        &[0, 0, 0, 0, 0, 0, 0, 0, 10, 10, 10, 10, 10, 10, 10, 10],
    );
    assert_eq!(
        post(
            &mut m,
            &mut w,
            Command::VoiceInstall as u32,
            1,
            7,
            (0x30 << 8) | 1,
            46
        )
        .unwrap(),
        REPLY_OK
    );
    assert_eq!(
        post(&mut m, &mut w, Command::PoolFree as u32, 0, 0, 0, 0).unwrap(),
        REPLY_OK
    );
    assert_eq!(w.word(word::GENERATION), GEO.heap_bytes / 2 - 100);
    assert_eq!(
        post(&mut m, &mut w, Command::VoiceRetire as u32, 1, 0, 0, 0).unwrap(),
        REPLY_OK
    );
    assert_eq!(
        post(&mut m, &mut w, Command::PoolFree as u32, 0, 0, 0, 0).unwrap(),
        REPLY_OK
    );
    assert_eq!(w.word(word::GENERATION), GEO.heap_bytes / 2);
}

#[test]
fn a_snapshot_restores_the_answers() {
    let (mut m, mut w) = fresh();
    install(&mut m, &mut w, 1, 0x30, 2);
    pool(&mut m, &mut w, Command::PoolReserve, 0, 8000, 0, 100);
    let mut out = Writer::new();
    m.snap_save(&mut out);
    let mut again = PeerWireModel::new(GEO);
    again.snap_load(&mut Reader::new(&out.buf)).unwrap();
    let mut a = Writer::new();
    again.snap_save(&mut a);
    assert_eq!(a.buf, out.buf);
    let token = w.word(word::GENERATION);
    assert_eq!(
        pool(&mut again, &mut w, Command::PoolWrite, 0, token, 0, 100),
        REPLY_OK
    );
}

#[test]
fn the_recorder_pairs_a_pending_request_with_its_answer_and_a_line_parses_back() {
    let (mut m, mut w) = fresh();
    let mut recorder = Recorder::default();
    install(&mut m, &mut w, 1, 0x30, 2);
    // a request MAIN posted, seen before the receiver's frame, and its answer after
    for (c, bank, generation, count) in [
        (Command::PoolReserve as u32, 1 << 16, 44_100, 500),
        (Command::PoolFree as u32, 0, 0, 0),
    ] {
        for (i, v) in [
            (word::COMMAND, c),
            (word::BANK, bank),
            (word::GENERATION, generation),
            (word::COUNT, count),
        ] {
            w.set_word(i, v);
        }
        w.set_word(word::REQUEST, w.word(word::RESPONSE).wrapping_add(1));
        recorder.before(&w);
        m.frame(&mut w).unwrap();
        let e = recorder.after(&w).expect("answered");
        assert_eq!(
            (e.command, e.bank, e.generation, e.count, e.result),
            (c, bank, generation, count, 0)
        );
        assert_eq!(e.generation_out, w.word(word::GENERATION));
        assert_eq!(Exchange::parse(&e.to_line()).unwrap(), e);
    }
    // nothing pending: nothing recorded
    recorder.before(&w);
    m.frame(&mut w).unwrap();
    assert!(recorder.after(&w).is_none());
}

/// `voice` as ABI 4 packs it: one word more in the header, the offset of the playhead in the state.
fn voice_with_playhead(offset: u32) -> Vec<u16> {
    let mut halves = voice(0);
    halves[3] = 4;
    halves.splice(44..44, [(offset >> 16) as u16, offset as u16]);
    halves
}

#[test]
fn a_voice_with_a_playhead_installs_when_the_word_lies_in_the_cleared_state() {
    for (offset, reply) in [
        (0xffff_ffff, REPLY_OK), // none
        (0, REPLY_OK),
        (12, REPLY_OK), // the last word of the 16 cleared bytes
        (16, REPLY_INVALID),
        (2, REPLY_INVALID),
    ] {
        let (mut m, mut w) = fresh();
        let halves = voice_with_playhead(offset);
        let count = halves.len() as u32;
        put_pcm(&mut w, &halves);
        let write = Command::VoiceWrite as u32;
        assert_eq!(
            post(&mut m, &mut w, write, 1, 7, 0, count).unwrap(),
            REPLY_OK
        );
        put_pcm(&mut w, &[0; 16]);
        let install = Command::VoiceInstall as u32;
        assert_eq!(
            post(&mut m, &mut w, install, 1, 7, 0x100, count).unwrap(),
            reply,
            "playhead offset {offset:#x}"
        );
    }
}

#[test]
fn a_playhead_selection_is_answered_with_no_position_under_its_generation() {
    let (mut m, mut w) = fresh();
    w.set_word(word::PLAYHEAD_SELECT, 0x4000_0003);
    w.set_word(word::PLAYHEAD, 0x6000_0000); // what MAIN stores with a selection: another generation
    m.frame(&mut w).unwrap();
    assert_eq!(w.word(word::PLAYHEAD), 0x4000_0000);
}
