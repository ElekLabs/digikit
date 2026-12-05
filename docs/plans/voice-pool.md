# VOICES: a shared voice pool for the Digitakt II (core/voice-pool)

Status: built on DT2 1.17 as an optional image adapter (`core/voice-pool`, `experimental`, in no default patch set) plus rows in the DIGIKIT menu. Emulator device tests and host tests pass (section 11). **[O]** No hardware run yet.
Written against origin/main `33d09f38` (runtime 0.13.4, which this change leaves as it is: nothing is added to the runtime ABI).
Sources: `ports/fw/voice.toml`, `ports/fw/dsp/voice.toml`, `runtime/platform/voice-pool/`, `runtime/apps/digikit-menu/src/menu.c`, `runtime/core/src/rs/src/package/menu_link.rs`, `services/machines/dks/dsp/dispatch-dt2.s` (`_dv_rtw`).
Marks ([AGENTS.md](../../AGENTS.md)): **[D]** read or measured once; **[O]** open. Nothing here is **[V]**: no second agent has checked the bytes.

## 1. Problem, and what the module does

The Digitakt II has 16 tracks and one voice per track: a new note on a track cuts its last note, so a track cannot play a chord, a held pad under a melody or a release tail under the next hit. The DSP has the voices (16 stereo pairs, most of them idle in most patterns) and the sequencer already stores chords (NOT1..NOT4 of a trig, as on a MIDI track); only the note-to-voice wiring is fixed.

`core/voice-pool` makes the 16 voices one pool, as on the Digitone, with three settings under SETTINGS > DIGIKIT (one row per track each):

- **VOICES** (DYN or 1 to 16, default 1; as on the Digitone II since 2026-12-05). 1 to 16 reserves that many voices for the track (its home voice first, then the next ones after it that no reserving track's home is): no other track uses or steals them, and the track plays on them only; reservations never pass 16 (the menu stops a track at 16 less the others'). DYN plays on the voices no track reserves, shared among the DYN tracks. A note takes a free voice of its set (its home voice first, else the one released longest ago). A reserved track at n sounding notes takes its own oldest releasing note's voice, else its own oldest held note's. When no voice is free it steals release first (as on the Melbourne Instruments Nina): the oldest note in its release phase (gate off, still sounding; a DYN track its own first), and only when none is releasing the oldest held note (a DYN track its own first). A DYN track with no unreserved voice plays no new note (dropped, counted in `vp_stats[3]`). Each voice plays its track's sample and sound with its own pitch, velocity and envelopes: chords from a trig's NOT1..NOT4, from held keys and from MIDI; a held chord records as one trig. Before 2026-12-05 VOICES 2..16 was a count on one shared pool (a track borrowed and stole others' voices); a saved count of that kind loads as DYN.
- **PARA** (menu: OFF, ON = TIME; the module keeps TIME RTRG, DIST and DIST RTRG, archived since 2026-12-05: not in the menu, a saved 2..4 loads as ON; section 7): a note over the pool joins one of its track's voices as a second note with its own sample cursor and pitch, sharing that voice's filter, amp and sends. 32 notes.
- **ANALOG** and **ANALOG VOICES** (section 8): fixed per-voice component offsets and a slow pitch drift, scaled 0 to 127.

With VOICES 1, PARA OFF and ANALOG 0 on every track (the defaults) the frame is the stock one, byte for byte, and the DSP hook adds only its check (section 6).

Why in digikit: it is a firmware adapter (four ColdFire hooks in the block interrupt and the recorder, one DSP call retarget), not something a content module can do with the SDK; it needs `ports/` anchors that resolve by hash; and it is what makes the run-time machines polyphonic (section 9), which no machine can do for itself because a machine renders one voice.

## 2. How the voices are wired in the firmware **[D]**

The voices are hard-wired to frame slots, not to tracks. Every per-track value the DSP uses is in the frame slot.

- ColdFire: the block interrupt (vector 191, `0x4002dd0c`, `cf.link.fn.block_isr`, h_strict `e17112316e2cef97a3ebdd4ec57cc849`) sends the frame built by the previous block (`0x80005348`, 0x802 bytes, at the top of the handler), takes the block's note events (sequencer trigs, the keys, MIDI) and builds the next frame. Per track t it keeps one gate: the note's pitch (`0x8000483c[t]`, note << 16), velocity (`0x800047dc[t]`), amp and filter length counters (`0x80004684[t]`, `0x800046c4[t]`), the note and its priority (`0x47db4560[t]`, `0x47db4310[t]`). A second note-on overwrites them (mono).
- The frame: per track t the words `+0x02` pitch (with the slide), `+0x34` velocity, `+0x54`, `+0x74`, `+0x94` machine type, `+0xb4`, `+0x73c`, `+0x75c`, `+0x77c`, `+0x79c`, `+0x7bc` (`+ 2t` each), the 0x60-byte sound block at `+0xda + 0x60t` (SRC, FLTR, AMP, FX sends, the sample slot at `+6`, AMP VOL at `+0x50`; the slice bounds at `+0x14..0x1f` are written only by a type-6 trig, the rest every block), and the track masks `+0x22` trig, `+0x24` release, `+0x26` filter trig, `+0x28` filter release, `+0x73a` the type-1 machine's event.
- SHARC: `FUN_1c2b24` converts slot k for voices 2k and 2k+1 (`FUN_1c24e9`, per-voice records `0x2506ec + 0xdc v`, voice state `0x2412cc + 0x1d8 v`); the trig bit k arms voices 2k, 2k+1 and the sample-load block reads the slot's sample at the next block (finding 15). Nothing in the DSP knows which track a slot "is": a slot plays whatever the frame puts in it. The pan stage sums the pair (finding 112); FX sends, pan and volume are slot words.
- So the pool itself is a ColdFire-only change: move a note's words, sound block and mask bits to the slot the pool gives it. Only PARA, ANALOG's fine pitch and the release report need DSP code.

## 3. Sites and anchors (DT2 1.17) **[D]**

`ports/fw/voice.toml` (subsystem `voice`, DT2 only, every value `codegen = false`) and `ports/fw/dsp/voice.toml`; resolved in `ports/dt2-1.17.toml` with the sha256 of each site's bytes. A future OS that moves a site no longer resolves the hash and the module is refused for that port.

| Declaration | Rule (function hash + offset) | DT2 1.17 | What |
| --- | --- | --- | --- |
| `cf.voice.site.note_on` | `e1711231…` + 0x794, 8 bytes | `0x4002e4a0` | `movea.l -0x64(a6),a1; move.l 0x38(a1),d1`: a note-on event after the note, velocity and length went into the track words; d2 track, a5 the trig's first note entry (event +0x1c the note pool, +0x20 the entry index) |
| `cf.voice.site.note_off` | `e1711231…` + 0x940, 6 bytes | `0x4002e64c` | `mvs.b 2(a5),d0; move.l d0,-(sp)`: every note-off event, before the stock test whether the note holds the gate |
| `cf.voice.site.frame_end` | `e1711231…` + 0x1456, 6 bytes | `0x4002f162` | `move.w track_gates,d1`: the next block's frame is complete (both USB branches join here) |
| `cf.voice.site.rec_chord` | `352d15c2…` + 0xa6, 6 bytes | `0x40049058` | the recorder's `jsr track_not_midi`: replace (audio track) or chord (MIDI track) for a note recorded while others are held |
| `cf.voice.fn.track_not_midi` | `3c913dbf…` + 0 | `0x4003630c` | the stock answer |
| `cf.voice.site.rec_note` | `73c488fc…` + 0x19a, 6 bytes | `0x40031a60` | the `jsr rec_note` of the UI task's handler of a note played in live recording (FUN_400318c6): ten arguments on the stack |
| `cf.voice.fn.rec_note`, `rec_pattern`, `rec_track`, `rec_quantize`, `rec_remap`, `trig_on`, `trig_note4`, `trig_micro_set`, `track_len` | function hashes + 0 (`ports/fw/voice.toml`) | `0x40048fb2`, `0x400428ea`, `0x4003f304`, `0x4004caf8`, `0x400561ec`, `0x400542ca`, `0x4005680c`, `0x40056d66`, `0x40054a6c` | the recorder, the project's pattern and its track object, quantised or not, a mapped track, a step's trig, its NOT4, its micro timing, the track's length (section 4b) |
| `cf.voice.value.*` | `cf_literal` operands of the handler | frame `0x80005348`, pitch `0x8000483c`, velocity `0x800047dc`, gate `0x47db4310`, lengths `0x80004684`, block ticks `0x402b67fc`, track gates `0x800047c2` | the track words the hooks read |
| `dsp.voice.site.sample_render.call` | reloc hash `47f65f50…` + 0x6d6, 6 bytes | `0x1c6b00` (FUN_1c642a) | the voice loop's CALL of the sample renderer: R4 the voice record, R8 the 32-sample block, R12 = 32, R14 the loop counter |
| `dsp.voice.value.engine` | reloc hash `55a5d845…` + 0x55c | `0x2412c8` | the engine object (the literal of FUN_1c2b24 at its call of the voice loop) |
| `dsp.voice.value.amp_env_offset` | reloc hash `47f65f50…` + 0x60 | `0xd604` | the amp envelopes in the engine object, one 11-word record per voice |
| `cf.link.site.reply_copy_lit` | existing (core/dsp-link) | | the ColdFire's copy of the DSP's last reply record |

Not anchored, constants of the DT2 1.17 DSP image in `src/dsp/para.s` **[D]**: the DSP's copy of the frame (`FRAME_COPY` DM `0x2558dc`), the voice record's size (0x1d8) and the fields the second note uses (section 7), and the first run-time machine type 7 (`TYPE_RT` in `src/pool.c`). The module's `ports = ["dt2-1.17"]` bounds them; a port to another OS checks them with the anchors.

`tools/patchkit/port_resolve.py`: a `cf_literal` may name the 64 KiB internal SRAM at `0x80000000` (the frame and the track words live there).

## 4. Design

Three `replace` hooks with `tail = true` in the block interrupt (`src/hooks.s`: each saves d0, d1, a0, a1, calls C, redoes the displaced instructions) and two `retarget` hooks in the live recorder:

1. `note_on` (`vp_note_on`): queue {track, raw note, pitch, velocity, amp length, flags}; for a pool track also NOT2..NOT4 of a sequencer trig (the entry's next links at pool `+0xd000 + 2i`, note bytes `0x40 + semitones`, 0xff none).
2. `note_off` (`vp_note_off`): queue {track, raw note}.
3. `frame_end` (`vp_frame`), in this order:
   - read the DSP's release report (below) and each track's machine type from the stock frame;
   - count down the lengths of notes that are not their track's latest (the stock counters release the latest), and end the steal fades;
   - run the queue in order: a note-off releases the oldest held note of that track and note; a note-on picks a slot (`pick()`, the order of section 1), except a note-on of a note its pool track already holds without a length (`held_key()`): that note keeps its voice and becomes the track's latest again, with no trig. The stock keyboard is mono with a key stack: letting go of its latest key sends a note-on for the key held before it **[D]** (emulator, KEYBOARD mode). Before this rule each such note-on took a second voice, and the key's one note-off released only the first: the second stayed held for ever (keys have no length), and the stuck voices took the pool (hardware report: stuck notes, fewer than 16 voices);
   - move the stock masks to the slots of each track's latest notes;
   - give a borrowed slot whose note has ended back to its own track;
   - unless every slot holds its own track's latest note (then the frame is left as built, and the slice bounds of a slot written in the last block are put back): copy each slot's track words and sound block (shadowed first), put in the note's pitch (the latest notes follow the track's pitch, slide included, at their interval; older ones keep theirs) and velocity, and write the masks. The stock slice bounds of every slot are kept before a write and restored in the block after the last one.
4. `rec_chord` (`vp_track_not_midi`): 0 (chord) for a track with VOICES above 1, else the stock answer.
5. `rec_note` (`vp_rec_note`, `src/rec.c`, section 4b): the recorder's call, for chords of more than four notes.

### 4b. Live recording of more than four held notes **[D]** (emulator)

A trig stores NOT1..NOT4. The stock recorder (`cf.voice.fn.rec_note`, FUN_40048fb2: project, track, note, velocity, `fresh`, step, micro timing, three more) is called once per played note with the note's own step and micro timing. With `fresh` 0 (other notes are held) on a chord track it adds the note to the step's trig as the next of NOT2..NOT4; when the trig has four notes the note is dropped; when the step has no trig (the note fell past a step boundary) it makes a new trig there with the note as NOT1 and the note's own micro timing. Measured before this change, VOICES 16: 16 notes sent 22 ms apart over three steps record as trigs of 2, 4, 4 and 3 notes on four steps, each at its first note's time, and 3 notes are dropped (the fifth and sixth of the second step, the fifth of the third); 6 notes over one step boundary record as 4 and 2.

`vp_rec_note` stands in the recorder's one call site (`cf.voice.site.rec_note`, a retarget). For a pool track, a note with `fresh` 0 whose step holds a trig with four notes goes to a neighbouring step, with the micro timing that puts it at its own time:

- the next step, micro timed to 1/24 step after the note's own time (notes 5 to 8), then the step before, 1/24 step before it (notes 9 to 12); a chord played before its step's grid line (micro timing below 0) takes the step before first. The pattern goes round at the track's length.
- Never onto the chord's own tick: two trigs of a track that fall on one tick play as one. Measured with the neighbour at the chord's exact time (a chord 5/24 after its grid line, the next step at -19/24): the neighbour's four notes played and the chord's own four did not.
- The micro timing is n / 24 of a step, n from -23 to 23 (the MICRO TIMING menu's 23/384; `cf.voice.fn.trig_micro_set` clamps). A chord on the grid line (and every quantised chord: the recorder then stores micro timing 0) has notes 5 to 8 1/24 step late (5.2 ms at 120 BPM) and notes 9 to 12 1/24 step early. Off the grid by m / 24 the near side is 1/24 step off and the far side is clamped: (1 + |m|) / 24 step off.
- A neighbouring step that already holds a trig is not touched, unless it is the trig this chord made there and it has a free note: the note then goes to the other side, and with no side left to the stock recorder (dropped, as before). So notes 13 and up are dropped as before.
- The recorder stores the note there itself (a new trig with NOT1, then NOT2..NOT4, the velocity); `vp_rec_note` then sets the trig's micro timing, which the recorder leaves out when quantised and for an added note.
- Not done: a track whose steps are mapped (`cf.voice.fn.rec_remap`: the count byte at +0x5a4 of the track's data) and a track of fewer than three steps go to the stock recorder. The note length of a neighbour trig is the recorder's (the note-off path was not read). **[O]** hardware.

Steal fade: a slot that changes track and has played before is released and its AMP VOL word held at 0 for `VP_FADE` = 2 blocks (1.3 ms), then the new note's trig goes out. A slot that stays with its track retriggers as stock does. Measured: no sample step above the steady 16-voice chord's (largest step 0.0043 against 0.0046 before the steal).

Releasing or free comes from the DSP's own amp envelope **[D]**: one 11-word record per voice at DM `0x24e8cc` (the engine `0x2412c8` + `0xd604`, stepped by FUN_1c642a's call of the envelope generator FUN_1cbb57): word 7 the stage (3 sustain, 4 release, 5 done), word 10 the level (negated, -1 full). `src/dsp/para.s` compares the even voice's stage and level of each slot against -60 dB once per block and writes a 16-bit "sounding" mask with the magic 0x5D01 into both reply records at header +0x08. No stock ColdFire code reads header bytes +0x04 to +0x15 (the readers are word 0, +0x16 and the rows from +0x1c; the rows are the Overbridge stream, every byte rewritten each block, so the mask must not go there). The record addresses come from core/dsp-voice's `_dv_rec`, which core/dsp-link's tail fills. The ColdFire reads the mask from its copy of the reply: a released voice is releasing while its bit is set and free once it is clear. Measured (ADSR): REL 0 silent at once, 8 after 50 ms, 16 after 200 ms, 32 after 1 s, 64 after 5.5 s, 96 and 127 still sounding after 6 s; in AHD mode the note-off does not end the envelope and REL has no effect. Without core/dsp-voice in the image (`_dv_rec` is an optional import) there is no report and the ColdFire falls back to an estimate from AMP REL (`release_blocks`), which is wrong for AHD; the default patch sets all hold core/dsp-voice. **[O]** a computed ColdFire read of the header that static analysis misses.

The allocator is one `pick()` and one per-slot record (`voice`); the state the device tests read (`vp_owner`, `vp_gate`, `vp_pair`, `vp_log`, `vp_stats`) is exported from the object.

## 5. Interfaces

Nothing is added to the runtime ABI or to `<dk/gen/imports.h>`; no since-tag changes. The module's own surface:

- **Info entry** `[[info]] voice_pool_info` = { address of `voice_pool_ctl`, version 1 }. The DIGIKIT menu shows its rows only when the entry is in the image.
- **`uint32_t voice_pool_ctl(uint32_t key, uint32_t val)`** (`src/ctl.c`), returns the old value, ignores a value out of range:

  | Key | Value | Meaning |
  | --- | --- | --- |
  | 0..15 | 0, 1..16 | VOICES of track key: 0 DYN, else voices reserved (refused when the reservations would pass 16) |
  | 16..31 | 0..4 | PARA of track key - 16: OFF, TIME, TIME RTRG, DIST, DIST RTRG |
  | 32..47 | 0..127 | ANALOG of track key - 32 |
  | 48..63 | 4, 5, 6, 8, \| 0x80 or 0x40 | ANALOG VOICES of track key - 48; 0x80 = BACKTRACK, 0x40 = RANDOM (the menu sends 0x46) |
  | 64 | 0..127 | ANALOG of every track |

  RAM only: VOICES 1, PARA OFF, ANALOG 0, 6 round-robin virtual voices at every boot, until the menu applies the saved keys.
- **Settings keys** (the runtime's settings record, finding 63; `sdk/sdk.toml` `[[settings.key]] prefix = "voice/"`, value `u8x16`): `voice/reserve` (0 DYN, 1..16; the old `voice/count` is read only without it, 2..16 as DYN), `voice/para`, `voice/analog`, `voice/vcm`, 16 bytes each. Applied when the boot builds the SETTINGS list, saved on every change. Global, not per project (section 14).
- **Package links** outside the runtime ABI in `menu_link.rs`, for the menu only: `dk_app_info(name)` (an entry of the image's info table, null without its module) and `dk_app_settings_get(key, out, cap)`. `jrs/direct-jump` adds the same two; whichever merges second drops its copy.
- **Frame words** (ColdFire to DSP), in the six halfwords of a slot's sound block at +0x14 (the slice bounds; only on machines that do not read them): the second note and the fine pitch for `src/dsp/para.s` (magic 0xD1, section 7) and the note's track for the machines dispatch (magic 0xD2, section 9). Both carry a check halfword (h0 ^ 0x5A5A); a slot without valid words is the stock slot.
- **Reply header** (DSP to ColdFire): +0x08 = 0x5D01 << 16 | the 16 "sounding" bits (section 4).

## 6. Cost and headroom **[D]** (emulator)

- DSP (the DSP's own cycle count of its block handler, reply record word 0, what core/health reads): 209 570 cycles per block with no note, 319 433 with 16 held stock sample voices: about 6 870 cycles per sample voice (a voice pair: interpolation, filter, amp, pan, sends). The block budget is 666 667 cycles (1 GHz, 1500 blocks per second): 347 000 cycles (52 %) are left with all 16 voices playing. The pool adds no voice: it only lets a pattern use the 16 the firmware already budgets for.
- The DSP hook on every voice, with every setting at its default: the slot check (about 25 instructions per voice) and the release report (about 13 instructions per slot, about 230 per block with the write): about 1 000 instructions per block, 0.15 % of the budget.
- PARA: 32 held sample notes take 450 144 cycles per block against 319 433 for 16: about 8 200 per second note (a second stock render and the mix). 216 500 cycles (32 %) are left, so the 16 extra notes need no limit.
- ColdFire: nothing in a stock frame but the queue, the report read and the identity check. With slots moved, the hook copies the words and sound block of each source track (up to 16 x 118 bytes) and writes each moved slot: estimated 2 000 to 5 000 instructions per block, 3 to 7 M instructions per second, a few percent of the ColdFire, in the block interrupt. **[O]** measured cost on the device.
- **[O]** On hardware the cycle counts may be higher than the emulator's (finding 157).

## 7. PARA: a second note per voice (paraphony, 32 notes) **[D]** (emulator)

A per-track mode: OFF (no pairing, the pool above), TIME, TIME RTRG, DIST, DIST RTRG. Each of the 16 voices can carry a second note of its own track: its own sample cursor (pitch, START/LEN/LOOP/direction and the sampler stage's interpolation and decimation of the stock renderer) mixed into the voice before the voice's level, filter, amp, overdrive and sends, as the Sequential/Oberheim "paraphonic" modes and the Melbourne Instruments Delia's 12-note mode do. So 32 notes: the pool first (free voices, then releasing ones); a note over the pool (or over its track's VOICES count) pairs onto one of its track's held voices that has no second note, or whose second note was let go (TIME: the voice whose note started last; DIST: the voice nearest in pitch); a steal only when no voice can take a second note. Never across tracks. The amp envelope of the pair is merged: the voice releases when both notes are let go, and a second note that was let go sounds on until then or until a new note takes its place. TIME and DIST do not retrigger (the note's LFO and filter-envelope trig flags are cleared in the note-on hook, the voice gets no trig); RTRG starts the voice's envelopes again (and with them the first note's sample: the stock trig restarts the voice's cursor) and the track's LFO trig runs as stock. A pair plays at 0.75 (-2.5 dB) so two notes do not clip; a voice without a second note is the stock block, bit for bit. A second note fades in over a block (0.67 ms) when it joins and out over a block when it leaves or is replaced.

- ColdFire (`src/pool.c`): per voice `p_on`, `p_gate`, `p_cur`, `p_gen`, the note, its transposed pitch and length; `n1` the first note held. The second note goes to the DSP in the slot's sound block, the six halfwords at +0x14 (the slice bounds; only machines that cannot be slices pair: types 0, 1, 3, 5; STRETCH and the slice machines do not): g0 = `0xD100 | generation`, g1 = the interval in semitones << 8, g2 = the second note's gain as log2 << 11, g3 = 1 while it plays | its fine pitch << 1, g4 = the first note's fine pitch (1/100 cent, section 8), g5 = `g0 ^ 0x5A5A`.
- DSP (`src/dsp/para.s`, retarget hook `dsp.voice.hook.sample_render.call`): the handler calls the stock renderer, then, for a voice whose slot carries a valid second note, keeps a shadow voice record (a copy of the voice's record at the start of the note, decimator state cleared, the 64-bit position seeded at START (+0x198) or, reversed, at the end (+0x1a0) less a half, as the setter `FUN_1c4afe` does), copies the record's rate, frames, bounds and step (+0x184..+0x1af) and the play flags into it every block, scales the 64-bit step by 2^(interval / 12) and calls the stock renderer on the shadow into a scratch block, then mixes the two with block ramps. The voice index is 32 - R14. Voice record fields read: word 0 the PCM pointer, +0x198 START, +0x1a0 end, +0x1a8 step, +0x1b0 position, +0x1b8 active, +0x1bb reverse, +0x1bc loop, +0x104 decimator state. DSP data: 32 shadow records (15 104 bytes), 1 KiB of state, a 32-sample scratch block.
- Velocity: the second note's sampler level follows its own velocity on stock's curve, measured on single stock notes: 40 dB from velocity 1 to 127, linear in dB (127: 0.0316, 64: 0.00316, 1: 0.000316), so its level against the first note is 10^((v2 - v1) / 63). The ColdFire sends log2(0.75 x that) << 11; the DSP turns it into a gain once per block (one exp2) and ramps to it. Measured: 127/127 equal (ratio 1.0004), 40 against 127 at 0.038 (stock 0.042, -0.8 dB). Whatever else velocity drives (a velocity mod of the filter or the envelopes) stays with the host voice. **[O]** the curve is the one of the default AMP settings; a track setting that changes stock's velocity response is not read.
- **[O]** The pair gain 0.75 is fixed.

### 7b. An amp envelope per note of a pair **[D]** (emulator)

The merged envelope above is replaced: each note of a pair has the track's AMP envelope from its own note-on to its own note-off.

- The stock generator FUN_1cbb57 (`dsp.voice.fn.amp_env`) takes R4 = an 11-word record (0 ATK, 1 HOLD, 2 DEC as table indices, 3 SUS, 4 REL index, 5 the reset flag, 6 the mode, 7 the stage, 9 the hold counter, 10 the level, negated), R8 and R12 = the input and output block, and on the stack the trig byte, the release byte and the count 32. The voice loop calls it once per voice after the filter (`dsp.voice.site.amp_env.call`, FUN_1c642a +0xaff) with byte v of the amp trig bytes (engine + 0xde04) and of the release bytes (`dsp.voice.value.release_latch`, 0x20 bytes on).
- `_vp_render` steps the generator once per block on a scratch block for each note of a voice in pair mode: the voice's own record with the voice's trig and release bytes (the first note), and a record of its own for the second note (`_vp_e2`: the voice's parameter words 0 to 6 copied every block, so p-locks and LFOs follow; trig at the note's start, release when its gate bit falls: g0 bit 7, h3 bit 1 for a run-time machine). The levels after the block are the targets of the block's gain ramps: no multiply per sample is added to the mix loop.
- `_vp_amp` (retarget hook `dsp.voice.hook.amp_env.call`) jumps to the generator for a voice that is not in pair mode and leaves a pair's block alone. So the envelopes of a pair act before the filter. When a voice enters pair mode its level after the filter goes on from the level it had (at least 0.25) and rises to 1 by 2^(1/4) per block (at most 8 blocks), and the first note's gain is divided by it: its output is continuous and its level into the filter falls from the full level it had as a stock voice to its envelope's. The second note's gain is its envelope alone, not divided: it is new, so it comes in with the post level (a rise over at most 8 blocks, 5 ms, on a voice below full level) and is never hotter into the filter than its envelope. Before, both gains were divided: a second note on a voice at a low level went up to 4 times hotter into the filter and the overdrive for those blocks. Pair mode lasts until the second note has ended and the first note's envelope is below -60 dB on its way to 0, so the envelope is never handed back while the voice sounds.
- The first note's pair gain is 1 - 0.25 x the second note's envelope level: 0.75 under a second note at full level, 1 again as it fades.
- ColdFire: the frame's release bit of a slot is the first note's (it was held back until both notes were let go); the slot counts as held while either note is; `p_on` ends when the DSP reports the second note's envelope done or below -60 dB in its release (reply header +0x10, 0x5D03 << 16 | 16 bits, at least 4 blocks after the note-off), so the next note pairs there. On a VOICES 1 track with PARA the stock key stack's note-on for the key held before (sent when the latest key is let go) keeps that key's voice, as on a pool track.
- Run-time machines: `_vp_render` writes the pair's gains into `_dk_para` words 25 to 28 before the render; the machines dispatch ramps the rendered block (both blocks of a stereo machine) to the first note's gain and gives the second note's level as note word 3 (`sdk/dsp/contract/dk_para.inc`); XFADE multiplies its second playhead's gain target by it.
- Measured (emulator, `voice-pool.device.test.ts` "PARA amp envelopes"): a second note's level over 950 ms (ATK 48, DEC 56, SUS 64, REL 40; 400 ms held) against a stock note's with the same settings differs by at most 0.8 % of the peak in ADSR and 0.9 % in AHD; no sample step above the steady signal's when a note joins or is let go.
- Cost (emulator, DSP cycles of a block, budget 666,667): 16 voices with 32 stock PARA notes 461,400 (450,000 with the merged envelope); 32 XFADE notes 293,600 (282,000); 32 stretching XFADE notes, worst block, 381,500 (367,700). About 12,000 cycles (2 % of the block) for the 32 envelopes; no voice in pair mode costs the hook's test, about 2,200 cycles over the 32 voices.
- **[O]** The filter envelope stays the voice's (it releases with the first note). A pair's notes reach the filter after their envelopes, so a filter with drive hears the envelope's level.

## 8. ANALOG: voice component modelling **[D]** (emulator)

After the method of Voice Component Modeling (VCM, https://www.voicecomponentmodeling.com): an analog polysynth's voices differ because their components differ, and the differences are fixed per voice board, not random per note. SETTINGS > DIGIKIT > ANALOG (ALL, then TRACK 1..16, 0..127; ALL sets every track) and ANALOG VOICES (per track 4, 5, 6 or 8 virtual voices, RR or BACKTRACK, or RANDOM; default 6 RR; YES on a track opens its nine values as a list with the current one checked, as the stock pop-up holds only 3). 0 is the stock frame.

- Virtual voices: each track has x of them, each with a fixed, curated offset profile (`src/analog.c`, `PROFILES`, the values at ANALOG 36; 127 is 3.5 times them, a clearly detuned old polysynth; most voices near nominal, two outliers, as in VCM's Memorymoog model; the sets of 4 and 5 keep the outliers): at 127: pitch (at most 35 cents), a key-tracking pitch error that grows linearly away from C4 (at most 12.6 cents at five octaves), FLTR FREQ, FLTR ENV depth, FLTR ATK/DEC/REL, AMP ATK/DEC/REL, AMP VOL and the FX OVERDRIVE (DRIVE), each at most about 14 knob steps. ANALOG scales them linearly (`scaled()`: x * ANALOG * 7 / 254). The largest pitch offset with drift and key tracking (about 50 cents) stays well inside the fine-pitch fields (g3: 15 bits signed, +-163 cents; g4 and `vp_fine`: 16 bits). An offset never moves a word onto the top step from below (127 is "infinite" on the envelope times).
- Drift (VCM's measured VCO jitter): two slow sines per virtual voice (about 14 s and 5.5 s periods, phases fixed per track and voice), 0.25 + 0.20 cents at 127: under 1 cent from the lowest to the highest, smooth (the pitch is sent every block), not per note.
- Allocation: a note's virtual voice is the track's next (round robin, wrapping at x: VCM's key-step reset) or, with BACKTRACK, the lowest one that none of the track's sounding notes holds (Jupiter-8 style). Mono tracks (VOICES 1) advance it with every note; with the pool each slot keeps its note's virtual voice; with PARA the second note gets its own (its own pitch offset), the shared filter, envelopes, level and drive keep the host voice's.
- RANDOM (no virtual voices, the count is ignored): each note-on draws a 32-bit seed from a xorshift generator; the note's eight offsets are drawn from that seed, each uniform between the lowest and the highest value its parameter has in the eight profiles (pitch -10 to +5.9 cents, cutoff -1075 to +742, ... before the scale), then scaled by ANALOG as the profiles are (pitch -35 to +20.6 cents at 127). The seed stays with the note (one of 32 per track), so its offsets are fixed while it sounds; the drift is unchanged. Nothing per sample; a saved 0x46 loads as RANDOM, the saved RR and BACKTRACK bytes as before.
- Where: the ColdFire adds the component offsets to the slot's sound block words (clamped to 0..0x7f00) after the pool built the slot; the pitch goes to the DSP as a fine offset in 1/100 cent in the slot words of section 7 (g4 for the first note, g3 >> 1 for the second), and `src/dsp/para.s` scales the voice's 64-bit step by 2^(cents / 1200) before the stock renderer runs (the stock setter rebuilds the step every block, so nothing accumulates). The pitch word of the frame (1/256 semitone, 0.39 cent) is too coarse for the drift. Machines that the stock sample renderer does not play (STRETCH) or that use the slice words (types 4, 6) get the component offsets but no fine pitch; a run-time machine gets it in its pitch word (section 9).
- Cost: the ColdFire computes the offsets per sounding voice per block (two table reads and a parabola sine for the drift); the DSP scales one step per voice with ANALOG on (an exp2 and a 64-bit float multiply, about 60 instructions).
- **[O]** The profile magnitudes are designed, not measured from a synth; the knob-step offsets act on the stock parameter curves (a FREQ step is not a fixed number of cents). The amp envelope offsets apply to ATK, DEC and REL together.

## 9. Run-time machines **[D]** (emulator)

A track with a run-time machine (a `.dkm` machine module, rendered by the machines dispatch of `services/machines`) pools like a stock one: the slot gets the track's words, the type word too, so the dispatch renders the module on that slot with the slot's own state, gate and block counter. Two things make that right:

- **The note's track.** `dk_voice_in.track` is the track of the sound a machine renders; a machine uses it for whatever it keeps per track (the sample-binding and track fixtures of `tests/fixtures` do; no upstream content machine does yet). On a borrowed slot the dispatch would give it the slot (measured: 3 for a note of track 1 on the fourth slot). So a run-time machine's slot that plays another track's sound gets run-time words in its slice-bound halfwords (`src/pool.c`, `RT_MAGIC`: h0 = `0xD200 | the note's track << 4`, h1 to h4 reserved (0), h5 = `h0 ^ 0x5A5A`), and the dispatch (`services/machines/dks/dsp/dispatch-dt2.s`, `_dv_rtw`, about 20 instructions per rendered voice) puts that track into `dk_voice_in.track`. Without core/voice-pool no slot carries the words and the dispatch behaves as before.
- **ANALOG.** The dispatch gives a machine its pitch as the frame's pitch word, so a run-time machine's fine pitch is rounded into that word (1/256 semitone, 0.39 cent steps); the component offsets go into the sound block as for a stock machine (the machine's own parameter words are knob words there, and are not touched).

PARA: a run-time machine track does not pair; its notes over the pool steal. A second note needs the machine's own second oscillator, which the machine contract has no entry for (section 14).

This part depends on the dispatch reading the right parameter words on tracks 10 to 16 (`_dv_gloc`, branch `jrs/fix-dispatch-knob-mask`).

## 9b. In this build only: PARA for run-time machines (WAVE) **[D]** (emulator)

Not on `jrs/voice-pool` (section 14). The text below is the device-test build's description (commit `48643761d`); where it overlaps section 9 (the note's track), section 9 is the current account.

A run-time machine track pools like a stock one: the slot gets the track's words (the type word too), so the machines dispatch renders the
module on that slot with the slot's own state, gate and block counter. Three additions make it complete:

- The track: a slot that plays another track's sound gets the run-time words in its slice-bound halfwords (`src/pool.c`, `RT_PARA_MAGIC`:
  h0 = 0xD200 | the source track << 4 | generation, h1 the second note's pitch offset in 1/256 semitone, h2 its velocity word, h3 1 while it
  plays, h5 = h0 ^ 0x5A5A). The dispatch (`services/machines/dks/dsp/dispatch-dt2.s`, `_dv_rtw`) gives the machine that track as
  `dk_voice_in.track`, so the track's page words (WAVE's envelope) follow the note.
- PARA: a render offers its second-note entry with `DK_PARA_OFFER` (`sdk/dsp/contract/dk_para.inc`, `_dk_para` of core/dsp-link); after a
  render that returned DK_OK with an offer, the dispatch calls the entry (XFADE's `_xfade_note2`; WAVE's `_wave_note2` on `jrs/wave`) with the 5-word note {generation, pitch =
  the first note's `dk_voice_in.pitch` + h1, gain = velocity / 32512, 0, 0} while h3 is set, and once more with gain 0 (the fade-out) after.
  The second oscillator is added before the voice's filter. `src/dsp/para.s` reports the slots that offered (reply header +0x0c, 0x5D02 << 16
  | 16 bits); a run-time track pairs only once its machine has offered (`g_rt_cap`, cleared when the track's type changes), so a machine
  without a second note steals instead.
- ANALOG: a run-time machine's fine pitch goes into the slot's pitch word (1/256 semitone, 0.39 cent steps) and the second note's into h1.
- Fixed on the way: a slot whose words the pool wrote in the last block gets its stock slice bounds back also when the frame returns to the
  stock identity (before, the last words stayed); every slot's stock bounds are kept before any write.
- Fixed on the way (machines dispatch, also upstream): `_dv_gloc` masked the knob's halfword with 0x1fe (512 halfwords), so the knobs of tracks
  10 to 16 (halfword 109 + 48 t + j > 511) were read from the wrong place: a run-time machine on those tracks got garbage parameter words.
  The mask is 0x7fe (the frame's 1025 halfwords).

Measured with WAVE (its `tests/wave-pool.device.test.ts` on branch `jrs/wave`): see section 10. WAVE is on hold and no longer in this
build (the run-time machine pool and PARA stay: XFADE uses them).

XFADE's second note (`modules/machine/jrs/xfade/README.md` "PARA"): a second playhead of the voice, `_xfade_render` itself on its own state
with the note's pitch and the voice's parameter words, mixed in before the filter at 10^((v2 - v1) / 63) of the voice (the voice's level
follows the first note's velocity on the stock curve; measured ratio 0.0416 for 40 against 127, two single notes 0.0416). A replaced
second note ramps out in the block the new one ramps in (two playheads per voice). Measured
(`modules/machine/jrs/xfade/tests/xfade-pool.device.test.ts`, DT2 emulator, FWD.L with XFD 32): DSP cycles per block idle 213.8k, 16
voices 255.5k (+41.7k, 2.6k a note), 32 notes 288.6k (43.3 % of 666.7k; +33.1k for the 16 second notes, 2.1k each: the stereo read and the
crossfade pass of a second cursor and a 32-sample mix); every note at its pitch, no steal up to 32, the 33rd steals, the join step 0.0013
against a steady 0.0047, the leave 0.0045 against 0.0038, peak 0.059.

## 10. Risks and open items

- **[O]** Hardware: nothing has run on a Digitakt II.
- Sound parameters are per track: all voices of a track follow its knobs, p-locks and LFOs; a p-lock on a later trig changes the earlier notes still sounding. Per-voice p-locks would need a snapshot of the sound block at the trig.
- A borrowed voice comes out of the slot's own channel in USB multi-track audio (Overbridge), until its note ends and the slot goes back to its track.
- The type-1 machine's per-track position (`0x47db41d0`) and the slice bounds are per track: a pool track on such a machine shares one position. The device tests play stock sample (type 0) tracks and the run-time fixture `test/sine`; the other stock types are **[O]**.
- A note-off of a muted track is dropped by the stock code before the hook (the event's mute test): a key held across a mute keeps its voice until its length ends.
- More than 48 note events in one block (0.67 ms) are dropped and counted (`vp_stats[3]`); a dropped note-off of a note without a length would hold its voice until it is stolen.
- Stop: the stock kill (release mask 0xffff) releases every slot; a stop that releases only the gated tracks releases their latest notes, and the older held notes of a pool track keep their own lengths. **[O]** with an infinite length.
- A VOICES 1 track keeps its one voice through its release (a new note retriggers it, as stock), so it never leaves a tail on another voice.
- The PARA note-on decision (clear the LFO and filter trig flags when the note will pair without a retrig) is taken in the note-on hook from the pool as it stands; a note-off later in the same block can change the choice.
- DN2: not read. The Digitone II has its own allocator; the module's ports are `dt2-1.17` only.
- Port: a future DT2 OS moves the sites; the strict hashes then no longer resolve and the module is refused for that port. The unanchored DSP constants (section 3) must be checked by hand.

## 11. Tests

Device tests, DT2 1.17 emulator with the SHARC DSP (`pnpm nx:pilot run core/voice-pool:test-device`):

- `runtime/platform/voice-pool/tests/voice-pool.device.test.ts` (image set `voice-pool`; 440 Hz on track 1 and 300 Hz on track 2 from stock slots 1 and 2 through test/stock-pool, USB MIDI; slot words read from the DSP's copy of the frame, DM `0x2558dc`: what the DSP played):
  - VOICES 1: three held notes, the last one sounds, no slot moves. VOICES 4: C-E-G on three slots with pitch words 0x3c00, 0x4000, 0x4300, sample slot 1 each, the three tones present; the same from three trig keys in the KEYBOARD view. VOICES 16: 16 held notes fill every slot (free slots by release age); track 2's note takes the oldest after the fade and sounds with sample 2; track 1's 17th note takes the next oldest; every note-off releases. Release first: 16 held notes, three let go, two new notes take the oldest releasing slots with no cut. Live recording of a held chord, played back: three notes in one block on three slots. DSP cycles (section 6).
  - Live recording of chords over four notes (each chord one USB transfer), played back: 6 notes as trigs of 4 and 2, 8 notes as 4 and 4 with the next step taken by a trig of its own (which stays), 12 notes as three trigs of four, 16 notes as the first 12; a neighbour trig 1/24 step from its chord and never on its tick, the 12 notes of a chord on its grid line within 2/24 step (3/24 when it is 1/24 off the line).
  - PARA with OVERDRIVE (OVER at its top, ATK 0, SUS 20): a note that pairs onto a voice at its sustain (envelope level 0.16): in the 50 ms after it no block is louder than the same note alone on a stock voice (measured: 0.69 of its peak, over the first note; the note comes in over about 8 blocks).
  - Note starts: a sequencer trig, a MIDI note, the track's key and a KEYBOARD key at VOICES 1 and 4: the same first 96 samples, the same number of samples after the block of the note-on (the pool adds no block and no fade to a key's note).
  - A saved `voice/count` reaches the module at the boot.
  - PARA: VOICES 16 and PARA TIME, 32 held notes: every voice with a second note (no retrig), no steal, all 32 tones present, no clipping; a 33rd note steals. VOICES 2: TIME pairs a third note with the voice of the latest note, DIST with the nearest in pitch; a second note that was let go gives its place to a new note without a steal. TIME keeps the first note's cursor running, TIME RTRG restarts it. The first note let go, the voice stays held by the second; no step above the steady level when the second joins; the slot's second-note words leave the frame with the voice's tail. 32 notes stay below 90 % of the block budget.
  - ANALOG: the profiles reach the frame's sound block words and the voices' steps; BACKTRACK and round robin; 0 is the stock frame.
  - REL sweep: 16 held notes, two let go in turn, a new note: with the first one's envelope below -60 dB it takes that slot (free), else the older releasing note; ADSR at REL 0, 8, 16, 32, 64, 96, 127 and AHD at REL 32 and 127.
  - Overbridge rows: idle, rows 17 to 31 hold the stock silent effect-bus words and the header +0x08 the report; with a chord no row word carries the report's pattern.
- `runtime/core/tests/machines/pool-track-dt2.device.test.ts` (`pnpm nx:pilot run core/runtime-machines-tests:test-device--pool-track-dt2--dt2`, image set `voice-pool`; in the machines test project because a platform module's project names no service): `test/sine` on track 1, VOICES 4, a chord on the home slot and two borrowed slots: each with track 1's machine type, the borrowed ones with the run-time words, the three tones at their pitches, `dk_voice_in.track` (core/dsp-voice's `_dv_in`) 0 at every read, and every slot its own track's again after the tails. Measured once with digikit/shot and the words taken out: the track read 3, the last slot.
- Host tests `runtime/platform/ui/host/tests/menu.rs` (`voices_*`, `para_*`, `analog_*`): the rows only with the module, the saved keys applied once, a turn sets the value and saves all 16.
  - KEYBOARD (`DT2 1.17 KEYBOARD on a pool track`): chords let go in every order, fast re-strikes, overlapping chords, ANALOG 64, the reported settings (VOICES 16, PARA TIME, ANALOG 127), 13 keys and three MIDI notes as 16 notes on 16 slots at their pitches and audible, the 17th steals one; PARA TIME 32 notes without a steal, the 33rd steals; PARA DIST on 4 voices; the sequencer running with track 2's trigs under 13 held keys: no steal. After each, no slot gated, every voice's DSP amp envelope done or below -60 dB, no tone of track 1.
- Not covered: song mode, sequencer stop with infinite lengths, the stock machine types other than 0, hardware.

## 12. Alternatives considered

- **A machine module that plays chords itself** (one voice rendering several notes): needs no firmware hook, but shares one filter and amp envelope for all notes, cannot use the stock sample machines, and costs the DSP in one voice's budget. PARA is this idea done inside the stock voice for one extra note, where it is cheap.
- **Per-track fixed voice groups** (track 1 owns voices 1 to 4): simpler, no stealing across tracks, but it takes voices from tracks that need them and wastes them when the chord track rests. The pool takes only free voices first.
- **Oldest-note stealing** (the first build): cuts held notes while released tails are still using voices. Release-first stealing needs the true envelope state; an estimate from AMP REL was built first and dropped as the main path because AHD envelopes ignore the note-off.
- **The release report in an Overbridge row** of the reply record: read by USB hosts as audio. The header word +0x08 has no reader.
- **The second note and fine pitch as new frame words** after the stock frame: the frame's length and checksum are the firmware's; the slice-bound halfwords are already there, unused by the machines that pair, and restored when the pool lets go.
- **The second note as a second DSP voice** (a hidden 17th pair): the voice loop, the mixer and the frame are sized for 16 pairs.

## 13. How it fits the SDK's patterns

- An optional `core/*` adapter under `runtime/platform/`, like core/direct-jump or core/usb-bulk: sites and hooks declared in `ports/fw/*.toml` with marks and users, resolved by hash; `[[claim]]` on each site; committed objects in `build/`; `status = "experimental"`; in no default patch set.
- The switch is an `[[info]]` entry, the pattern the DIGIKIT menu already uses to show rows only for modules in the image; values are settings keys with a declared prefix.
- Device facts stay in declarations; the C branches on no device name (the module has one port).
- The dispatch change is behind a magic and a check in frame words that only this module writes: with the module absent the dispatch is unchanged.
- Tests at the layer that can see each thing: menu logic in host tests, the frame, the DSP and the sound in device tests whose records name that reason.

## 14. Not in this change; follow-ups

- **PARA for run-time machines.** Built in this device-test build (section 9b); left out of `jrs/voice-pool` because it adds to the machine contract (`DK_PARA_OFFER`, `sdk/dsp/contract/dk_para.inc`, `_dk_para`) and its only user, `jrs/wave`, is not upstream yet. It stacks on `jrs/voice-pool` and `jrs/wave`.
- **Per-project or per-kit VOICES** (Digitone style): needs a place in the kit; the settings keys are global.
- **Per-voice p-locks**: a snapshot of the sound block at the trig.
- **A unit-test seam for the allocator**: `pick()` and the queue are plain C over the frame bytes; a host build with a fake frame would move the allocation-order assertions out of the device test.
