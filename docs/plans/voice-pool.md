# Plan: VOICES, a shared voice pool (core/voice-pool, a DIGIKIT setting)

Status: built on DT2 1.17 as an optional image adapter plus a DIGIKIT menu submenu; emulator device test and host tests pass. No hardware run yet. Not in any default patch set.
Sources: `ports/fw/voice.toml`, `runtime/platform/voice-pool/`, `runtime/apps/digikit-menu/src/menu.c`, `runtime/core/src/rs/src/package/menu_link.rs`.
Marks: **[D]** read or measured once; **[O]** open. Nothing is **[V]**: a second agent must check the bytes first.

## 1. What it does

The Digitakt II has 16 tracks and one voice per track: a new note on a track cuts its last note. VOICES (SETTINGS > DIGIKIT > VOICES, one row per track, 1 to 16, default 1) makes the 16 voices one pool, as on the Digitone:

- A note of a track with VOICES n takes a free voice (its home voice first, else the one released longest ago). At n held notes it takes its own oldest releasing note's voice, else its own oldest held note's. When no voice is free it steals Nina style: the oldest note in its release phase (gate off, still sounding), and only when none is releasing the oldest held note.
- Each voice plays its track's sample and sound with its own pitch and envelope: chords from a trig's NOT1..NOT4, from held keys and from MIDI.
- A track whose voice was borrowed still plays its notes: on a free voice, or by stealing the oldest.
- VOICES 1 on every track is the stock behaviour, byte for byte the stock frame.

## 2. How the voices are wired in the firmware **[D]**

Feasible: the voices are hard-wired to frame slots, not to tracks. Every per-track value the DSP uses is in the frame slot.

- ColdFire: the block interrupt (vector 191, `0x4002dd0c`, `cf.link.fn.block_isr`, h_strict `e1711231...`) sends the frame built by the previous block (`0x80005348`, 0x802 bytes, at the top of the handler), takes the block's note events (sequencer trigs, the keys, MIDI) and builds the next frame. Per track t it keeps one gate: the note's pitch (`0x8000483c[t]`, note << 16), velocity (`0x800047dc[t]`), amp and filter length counters (`0x80004684[t]`, `0x800046c4[t]`), the note and its priority (`0x47db4560[t]`, `0x47db4310[t]`). A second note-on overwrites them (mono).
- The frame: per track t the words `+0x02` pitch (with the slide), `+0x34` velocity, `+0x54`, `+0x74`, `+0x94` machine type, `+0xb4`, `+0x73c`, `+0x75c`, `+0x77c`, `+0x79c`, `+0x7bc` (`+ 2t` each), the 0x60-byte sound block at `+0xda + 0x60t` (SRC, FLTR, AMP, FX sends, the sample slot at `+6`, AMP VOL at `+0x50`; the slice bounds at `+0x14..0x1f` are written only by a type-6 trig, the rest every block), and the track masks `+0x22` trig, `+0x24` release, `+0x26` filter trig, `+0x28` filter release, `+0x73a` the type-1 machine's event.
- SHARC: `FUN_1c2b24` converts slot k for voices 2k and 2k+1 (`FUN_1c24e9`, per-voice records `0x2506ec + 0xdc v`, voice state `0x2412cc + 0x1d8 v`); the trig bit k arms voices 2k, 2k+1 and the sample-load block reads the slot's sample at the next block (finding 15). Nothing in the DSP knows which track a slot "is": a slot plays whatever the frame puts in it. The pan stage sums the pair (finding 112); FX sends, pan and volume are slot words.
- So the pool is a ColdFire-only change: move a note's words, sound block and mask bits to the slot the pool gives it.

## 3. Sites (DT2 1.17) **[D]**

`ports/fw/voice.toml` (subsystem `voice`, DT2 only, every value `codegen = false`):

| Declaration | Address | Bytes | What |
| --- | --- | --- | --- |
| `cf.voice.site.note_on` | `0x4002e4a0` (+0x794) | `movea.l -0x64(a6),a1; move.l 0x38(a1),d1` | a note-on event after the note, velocity and length went into the track words; d2 track, a5 the trig's first note entry (event +0x1c the note pool, +0x20 the entry index) |
| `cf.voice.site.note_off` | `0x4002e64c` (+0x940) | `mvs.b 2(a5),d0; move.l d0,-(sp)` | every note-off event, before the stock test whether the note holds the gate |
| `cf.voice.site.frame_end` | `0x4002f162` (+0x1456) | `move.w track_gates,d1` | the next block's frame is complete (both USB branches join here) |
| `cf.voice.site.rec_chord` | `0x40049058` (recorder `0x40048fb2` +0xa6) | `jsr track_not_midi` | replace (audio track) or chord (MIDI track) for a note recorded while others are held (finding 160 on jrs/loop-sampler) |
| `cf.voice.value.*` | `0x80005348` frame, `0x8000483c` pitch, `0x800047dc` velocity, `0x47db4310` gate, `0x80004684` lengths, `0x402b67fc` block ticks, `0x800047c2` track gates | | `cf_literal` operands of the handler |
| `cf.voice.fn.track_not_midi` | `0x4003630c` | | the stock answer |

`tools/patchkit/port_resolve.py`: a `cf_literal` may now name the 64 KiB internal SRAM at `0x80000000` (the frame and the track words live there).

## 4. Hook shape

Three `replace` hooks with `tail = true` (each saves d0, d1, a0, a1, calls C, redoes the displaced instructions) and one `retarget`:

1. `note_on`: queue {track, raw note, pitch, velocity, amp length, flags}; for a pool track also NOT2..NOT4 of a sequencer trig (the entry's next links at pool `+0xd000 + 2i`, note bytes `0x40 + semitones`, 0xff none).
2. `note_off`: queue {track, raw note}.
3. `frame_end`, `vp_frame()`: count down the lengths of notes that are not their track's latest (the stock counters release the latest); run the queue in order (a note-off releases the oldest held note of that track and note; a note-on picks a slot); move the stock masks to the slots of each track's latest notes; then, unless every slot holds its own track's latest note (then the frame is left as built), copy each slot's track words and sound block (shadowed first), put in the note's pitch (the latest notes follow the track's pitch, slide included, at their interval; older ones keep theirs) and velocity, and write the masks. The slice bounds of a written slot are restored from a stock copy in the next block.
4. `rec_chord`: 0 (chord) for a track with VOICES above 1, else the stock answer.

Steal fade: a slot that changes track and has played before is released and its AMP VOL word held at 0 for `VP_FADE` = 2 blocks (1.3 ms), then the new note's trig goes out. A slot that stays with its track retriggers as stock does. Measured: no sample step above the steady 16-voice chord's (largest step 0.0043 against 0.0046 before the steal).

Extensible for paraphony: the allocator is one `pick()` and one per-slot record (`voice`); a second kind of record (a sample player riding an existing slot's filter and amp) can be added beside it without changing the hooks.

## 5. The setting and its storage

- `voice_pool_ctl(track, count)` (`src/ctl.c`, count 1..16; returns the old) and `[[info]] voice_pool_info` = { ctl, version 1 }. The counts are RAM (`vp_voices`), 1 at every boot.
- UI: DIGIKIT gets a VOICES submenu (only when the info entry is there) with TRACK 1 .. TRACK 16, value rows 1..16 (`dk_ui_menu_add_value`).
- Storage: settings key `voice/count` (16 bytes) in the runtime's settings record (finding 63); `sdk/sdk.toml` `[[settings.key]] prefix = "voice/"`, value `u8x16`. Applied at the boot's SETTINGS list build, saved on every change. Global, not per project: a per-pattern or per-kit VOICES (Digitone style) needs a place in the kit and is a follow-up.
- Package links outside the runtime ABI in `menu_link.rs`: `dk_app_info(name)`, `dk_app_settings_get(key, out, cap)` (the same two as core/direct-jump's) and the existing SDK import `dk_ui_menu_add_value`.

## 6. Cost and headroom **[D]** (emulator)

- DSP (the DSP's own cycle count of its block handler, reply record word 0, what core/health reads): 206 852 cycles per block with no note, 316 589 with 16 held stock sample voices: about 6 860 cycles per sample voice (a voice pair: interpolation, filter, amp, pan, sends). The block budget is 666 667 cycles (1 GHz, 1500 blocks per second): 350 000 cycles (52 %) are left with all 16 voices playing. A paraphonic sample player (interpolation only, mixed into an existing voice before its filter and amp) costs a part of the 6 860 (the renderer `FUN_1c4f81` is the largest share, [O] how much): on the order of 50 more players by this budget, fewer on hardware if the emulator's cycle count is low (finding 157; [O] on the device).
- ColdFire: nothing in a stock frame (the identity check). With slots moved, the hook copies the words and sound block of each source track (up to 16 x 118 bytes) and writes each moved slot: estimated 2 000 to 5 000 instructions per block, 3 to 7 M instructions per second, a few percent of the ColdFire, in the block interrupt. [O] measured cost on the device.

## 7. PARA: a second note per voice (paraphony, Delia "12 Note Mode" style, 32 notes) **[D]** (emulator)

Built. A per-track PARA mode (SETTINGS > DIGIKIT > PARA, one row per track): OFF (no pairing, the pool above), TIME, TIME RTRG, DIST, DIST RTRG.
Each of the 16 voices can carry a second note of its own track: its own sample cursor (pitch, START/LEN/LOOP/direction and the sampler stage's
interpolation and decimation of the stock renderer) mixed into the voice before the voice's level, filter, amp, overdrive and sends. So 32 notes:
the pool first (free voices, then releasing ones); a note over the pool (or over its track's VOICES count) pairs onto one of its track's held voices
that has no second note (TIME: the voice whose note started last; DIST: the voice nearest in pitch); a steal (Nina order) only when no voice can take
a second note. Never across tracks. The amp envelope of the pair is merged: the voice releases when both notes are let go. TIME and DIST do not
retrigger (the note's LFO and filter-envelope trig flags are cleared in the note-on hook, the voice gets no trig); RTRG starts the voice's
envelopes again (and with them the first note's sample: the stock trig restarts the voice's cursor) and the track's LFO trig runs as stock. A pair
plays at 0.75 (-2.5 dB) so two notes do not clip; a voice without a second note is the stock block, bit for bit. A second note fades in over a block
(0.67 ms) when it joins and out over a block when it leaves or is replaced.

- ColdFire (`src/pool.c`): per voice `p_on`, `p_gate`, `p_cur`, `p_gen`, the note, its transposed pitch and length; `n1` the first note held. The
  second note goes to the DSP in the slot's sound block, the six halfwords at +0x14 (the slice bounds; only machines that cannot be slices pair:
  types 0, 1, 3, 5; STRETCH, the slice machines and run-time machines do not): `0xD100 | generation`, the interval in semitones << 8, the pair gain
  (Q15), 1 while it plays, 0, and a check (`g0 ^ 0x5A5A`).
- DSP (`src/dsp/para.s`, new retarget hook `dsp.voice.hook.sample_render.call`, the voice loop's `CALL FUN_1c4ecf` at `0x1c6b00`, FUN_1c642a +0x6d6):
  the handler calls the stock renderer, then, for a voice whose slot carries a valid second note, keeps a shadow voice record (a copy of the voice's
  record at the start of the note, decimator state cleared, the 64-bit position seeded at START (+0x198) or, reversed, at the end (+0x1a0) less a half,
  as the setter `FUN_1c4afe` does), copies the record's rate, frames, bounds and step (+0x184..+0x1af) and the play flags into it every block, scales
  the 64-bit step by 2^(interval / 12) and calls the stock renderer on the shadow into a scratch block, then mixes the two with block ramps. The voice
  index is 32 - R14. Voice record fields read: word 0 the PCM pointer, +0x198 START, +0x1a0 end, +0x1a8 step, +0x1b0 position, +0x1b8 active, +0x1bb
  reverse, +0x1bc loop, +0x104 decimator state (the renderer passes it to `0xb80000`).
- Cost: 32 held sample notes (16 voices, each with a second note) take 447 536 cycles per block against 316 589 for 16 and 208 996 idle: about 8 200
  cycles per second note (two stock renders, one per voice of the pair, and the mix). 219 000 cycles (33 % of the 666 667-cycle block) are left, so all
  16 extra notes fit with more than the 10 % margin; the extra-note count needs no limit. An idle voice costs about 25 instructions for the check.
- Settings: `voice_pool_ctl` keys 16..31 = the PARA of track key - 16 (0..4); settings key `voice/para` (16 bytes).
- Velocity: the second note's sampler level follows its own velocity on stock's curve, measured on single stock notes: 40 dB from velocity 1 to
  127, linear in dB (127: 0.0316, 64: 0.00316, 1: 0.000316), so its level against the first note is 10^((v2 - v1) / 63). The ColdFire sends
  log2(0.75 x that) << 11 in the second note's gain word; the DSP turns it into a gain once per block (one exp2) and ramps to it across the block in
  the existing mix. Measured: 127/127 equal (ratio 1.0004), 40 against 127 at 0.038 (stock 0.042, -0.8 dB). Whatever else velocity drives (a
  velocity mod of the filter or the envelopes) stays with the host voice: the two notes share it, as on the Delia. **[O]** the curve is the one of
  the default AMP settings; a track setting that changes stock's velocity response is not read.
- **[O]** The pair gain 0.75 is fixed. ANALOG (section 8) gives it its
  own pitch offset. On hardware the cycle count of the second render is not measured.

## 7b. Run-time machines (WAVE) **[D]** (emulator, device-test build)

A run-time machine track pools like a stock one: the slot gets the track's words (the type word too), so the machines dispatch renders the
module on that slot with the slot's own state, gate and block counter. Three additions make it complete:

- The track: a slot that plays another track's sound gets the run-time words in its slice-bound halfwords (`src/pool.c`, `RT_PARA_MAGIC`:
  h0 = 0xD200 | the source track << 4 | generation, h1 the second note's pitch offset in 1/256 semitone, h2 its velocity word, h3 1 while it
  plays, h5 = h0 ^ 0x5A5A). The dispatch (`services/machines/dks/dsp/dispatch-dt2.s`, `_dv_rtw`) gives the machine that track as
  `dk_voice_in.track`, so the track's page words (WAVE's envelope) follow the note.
- PARA: a render offers its second-note entry with `DK_PARA_OFFER` (`sdk/dsp/contract/dk_para.inc`, `_dk_para` of core/dsp-link); after a
  render that returned DK_OK with an offer, the dispatch calls the entry (WAVE's `_wave_note2`) with the 5-word note {generation, pitch =
  the first note's `dk_voice_in.pitch` + h1, gain = velocity / 32512, 0, 0} while h3 is set, and once more with gain 0 (the fade-out) after.
  The second oscillator is added before the voice's filter. `src/dsp/para.s` reports the slots that offered (reply header +0x0c, 0x5D02 << 16
  | 16 bits); a run-time track pairs only once its machine has offered (`g_rt_cap`, cleared when the track's type changes), so a machine
  without a second note (XFADE) steals instead.
- ANALOG: a run-time machine's fine pitch goes into the slot's pitch word (1/256 semitone, 0.39 cent steps) and the second note's into h1.
- Fixed on the way: a slot whose words the pool wrote in the last block gets its stock slice bounds back also when the frame returns to the
  stock identity (before, the last words stayed); every slot's stock bounds are kept before any write.
- Fixed on the way (machines dispatch, also upstream): `_dv_gloc` masked the knob's halfword with 0x1fe (512 halfwords), so the knobs of tracks
  10 to 16 (halfword 109 + 48 t + j > 511) were read from the wrong place: a run-time machine on those tracks got garbage parameter words.
  The mask is 0x7fe (the frame's 1025 halfwords).

Measured with WAVE (`modules/machine/jrs/wave/tests/wave-pool.device.test.ts`): see section 10.

## 8. ANALOG: voice component modelling **[D]** (emulator)

Built, after the method of Voice Component Modeling (VCM, https://www.voicecomponentmodeling.com): an analog polysynth's voices differ because
their components differ, and the differences are fixed per voice board, not random per note. SETTINGS > DIGIKIT > ANALOG (ALL, then TRACK 1..16,
0..127; ALL sets every track) and ANALOG VOICES (per track 4, 5, 6 or 8 virtual voices, RR or BACKTRACK; default 6 RR). 0 is the stock frame.

- Virtual voices: each track has x of them, each with a fixed, curated offset profile at ANALOG 127 (`src/analog.c`, `PROFILES`; most voices near
  nominal, two outliers, as in VCM's Memorymoog model; the sets of 4 and 5 keep the outliers): pitch (at most 10 cents), a key-tracking pitch
  error that grows linearly away from C4 (at most 3.6 cents at five octaves), FLTR FREQ, FLTR ENV depth, FLTR ATK/DEC/REL, AMP ATK/DEC/REL, AMP VOL
  and the FX OVERDRIVE (DRIVE), each at most about 4 knob steps. ANALOG scales them linearly.
- Drift (VCM's measured VCO jitter): two slow sines per virtual voice (about 14 s and 5.5 s periods, phases fixed per track and voice), 0.25 + 0.20
  cents at 127: under 1 cent from the lowest to the highest, smooth (the pitch is sent every block), not per note.
- Allocation: a note's virtual voice is the track's next (round robin, wrapping at x: VCM's key-step reset) or, with BACKTRACK, the lowest one
  that none of the track's sounding notes holds (Jupiter-8 style). Mono tracks (VOICES 1) advance it with every note; with the pool each slot keeps
  its note's virtual voice; with PARA the second note gets its own (its own pitch offset), the shared filter, envelopes, level and drive keep the
  host voice's.
- Where: the ColdFire adds the component offsets to the slot's sound block words (clamped to 0..0x7f00) after the pool built the slot; the pitch
  goes to the DSP as a fine offset in 1/100 cent in the slot words of section 7 (g4 for the first note, g3 >> 1 for the second), and
  `src/dsp/para.s` scales the voice's 64-bit step by 2^(cents / 1200) before the stock renderer runs (the stock setter rebuilds the step every
  block, so nothing accumulates). The pitch word of the frame (1/256 semitone, 0.39 cent) is too coarse for the drift. Machines that the stock
  sample renderer does not play (STRETCH) or that use the slice words (types 4, 6) get the component offsets but no fine pitch.
- Cost: the ColdFire computes the offsets per sounding voice per block (two table reads and a parabola sine for the drift); the DSP scales one step
  per voice with ANALOG on (an exp2 and a 64-bit float multiply, about 60 instructions).
- Settings: `voice_pool_ctl` keys 32..47 (ANALOG per track), 48..63 (count | 0x80 BACKTRACK), 64 (ALL); keys `voice/analog`, `voice/vcm`.
- **[O]** The profile magnitudes are curated by ear-free design, not measured from a synth; the knob-step offsets act on the stock parameter curves
  (a FREQ step is not a fixed number of cents). The amp envelope offsets apply to ATK, DEC and REL together.

## 9. Risks and open items

- **[O]** Hardware: nothing has run on a Digitakt II.
- Sound parameters are per track: all voices of a track follow its knobs, p-locks and LFOs; a p-lock on a later trig changes the earlier notes still sounding. Per-voice p-locks would need a snapshot of the sound block at the trig.
- A borrowed voice comes out of the slot's own channel in USB multi-track audio (Overbridge).
- The type-1 machine's per-track position (`0x47db41d0`) and the slice bounds are per track: a pool track on such a machine shares one position. Only stock sample (type 0) tracks were tested; run-time machines (dsp-voice) and the other stock types are [O].
- A note-off of a muted track is dropped by the stock code before the hook (the event's mute test): a key held across a mute keeps its voice until its length ends.
- Stop: the stock kill (release mask 0xffff) releases every slot; a stop that releases only the gated tracks releases their latest notes, and the older held notes of a pool track keep their own lengths [O] with an infinite length.
- Releasing or free comes from the DSP's own amp envelope **[D]**: one 11-word record per voice at DM `0x24e8cc` (the engine `0x2412c8` + `0xd604`,
  stepped by FUN_1c642a's call of the envelope generator FUN_1cbb57): word 7 the stage (3 sustain, 4 release, 5 done), word 10 the level (negated,
  -1 full). `src/dsp/para.s` compares the even voice's stage and level of each slot against -60 dB once per block (about 13 instructions per slot,
  about 230 per block with the write, 0.03 % of the block) and writes a 16-bit "sounding" mask with the magic 0x5D01 into both reply records at header
  +0x08 (no stock ColdFire code reads header bytes +0x04 to +0x15: the readers are word 0, +0x16 and the rows from +0x1c; the rows are the Overbridge
  stream, one sample per row, every byte rewritten each block (jrs/dsp-ui-word docs/plans/machine-ui-word.md), and rows 17 to 24 also carry
  core/dsp-link's track words on images that have them, so the mask must not go there; the addresses come from core/dsp-voice's `_dv_rec`, which
  core/dsp-link's tail fills). The envelope records are resolved by anchors: `dsp.voice.value.engine` (the literal `R4 = 0x2412c8` of FUN_1c2b24
  +0x55c) plus `dsp.voice.value.amp_env_offset` (the `MODIFY(I1, 0xd604)` of FUN_1c642a +0x60). The ColdFire reads it from its copy of the reply (about 10 instructions per block): a released voice is releasing while its bit is
  set and free once it is clear. Measured (ADSR): REL 0 silent at once, 8 after 50 ms, 16 after 200 ms, 32 after 1 s, 64 after 5.5 s, 96 and 127
  still sounding after 6 s; in AHD mode the note-off does not end the envelope, and REL has no effect (both 5.5 s at the default DEC). Without
  core/dsp-voice in the image (no record addresses) the ColdFire falls back to an estimate from AMP REL, which is wrong for AHD. **[O]** a computed
  ColdFire read of the header that static analysis misses.
- A VOICES 1 track keeps its one voice through its release (a new note retriggers it, as stock), so it never leaves a tail on another voice.
- DN2: not read. The Digitone II has its own allocator.
- Port: a future DT2 OS moves the sites; the strict hashes then no longer resolve and the module is refused for that port.

## 10. Tests

- Overbridge rows (same file): idle, rows 17 to 31 hold the stock silent effect-bus words (0) and the header +0x08 the report; with a chord no row word carries the report's pattern.
- REL sweep (same file): 16 held notes, two let go in turn, a new note: with the first one's envelope below -60 dB it takes that slot (free), else the older releasing note; ADSR at REL 0, 8, 16, 32, 64, 96, 127 and AHD at REL 32 and 127; the tail grows with REL in ADSR and does not depend on it in AHD.
- PARA device test (same file, third case): VOICES 16 and PARA TIME, 32 held notes: 16 voices held, every one with a second note (no retrig), no steal, all 32 tones present, peak 0.12; a 33rd note steals. VOICES 2: TIME pairs a third note with the voice of the latest note, DIST with the nearest in pitch. TIME keeps the first note's cursor running, TIME RTRG restarts it. The first note let go, the voice stays held by the second; no step above the steady level when the second joins. 32 notes: 447 536 DSP cycles per block, below 90 % of the budget.
- Device test `runtime/platform/voice-pool/tests/voice-pool.device.test.ts` (slot words read from the DSP's copy of the frame, DM `0x2558dc`, halfwords little endian: what the DSP played; a peek of the ColdFire frame can land between the stock build and the hook) (`pnpm nx:pilot run core/voice-pool:test-device--dt2`, image set `voice-pool`, about 4 minutes): 440 Hz on track 1 and 300 Hz on track 2 (stock slots 1 and 2 through test/stock-pool), USB MIDI. VOICES 1: three held notes, the last one sounds, no slot moves. VOICES 4: C-E-G on slots 0, 1, 2 with pitch words 0x3c00, 0x4000, 0x4300, sample slot 1 each, the three tones present. KEYBOARD view, TRIG 9, 11, 13 held: notes 60, 64, 67 on three slots, released when let go. VOICES 16: 16 held notes fill every slot (order 0, 3, 4, ..., 15, 1, 2: free slots by release age); track 2's note takes slot 0 (the oldest) after the fade and sounds with sample 2; track 1's 17th note takes slot 3 (the next oldest); every note-off releases. Release first: 16 held notes, three let go (the 4th, 6th and 9th), two new notes take the 4th's and the 6th's slots (the oldest releasing notes) with no cut, the 13 held notes keep their slots. Live recording of a held chord, played back: three notes in one block on three slots. DSP cycles: section 6. A saved `voice/count` reaches the module at the boot.
- Host tests `runtime/platform/ui/host/tests/menu.rs` `voices_*`: the rows only with the module, the saved key applied once, a turn sets the count and saves all 16.
- Run-time machines (section 7b), `modules/machine/jrs/wave/tests/wave-pool.device.test.ts` (patch set `devtest`): WAVE on track 1 with a
  sine table. VOICES 16: 16 notes (48 to 78) on the 16 slots with their pitch words, each tone at its pitch (Hann window over 1 s, against the
  quarter tones beside it). Three notes let go, two new ones take the 4th's and 6th's slots, no held note cut, no click (largest step 0.00065
  against 0.00050 before). PARA TIME: 32 notes (48 to 79), every voice with a second note (how 3), no steal, each tone at its pitch (at least
  177 times the quarter tones beside it), join step 0.00029 against 0.00089 steady, peak 0.016; a 33rd note steals. ANALOG 127: pitch words
  within 16/256 semitone of the notes. DSP cycles per block: 213 791 idle, 258 318 with 16 WAVE voices (38.7 % of 666 667), 285 135 with 32
  notes (42.8 %).
- Not covered: song mode, sequencer stop with infinite lengths, hardware.
