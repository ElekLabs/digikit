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

## 6. Cost and headroom for paraphony **[D]** (emulator)

- DSP (the DSP's own cycle count of its block handler, reply record word 0, what core/health reads): 206 852 cycles per block with no note, 316 589 with 16 held stock sample voices: about 6 860 cycles per sample voice (a voice pair: interpolation, filter, amp, pan, sends). The block budget is 666 667 cycles (1 GHz, 1500 blocks per second): 350 000 cycles (52 %) are left with all 16 voices playing. A paraphonic sample player (interpolation only, mixed into an existing voice before its filter and amp) costs a part of the 6 860 (the renderer `FUN_1c4f81` is the largest share, [O] how much): on the order of 50 more players by this budget, fewer on hardware if the emulator's cycle count is low (finding 157; [O] on the device).
- ColdFire: nothing in a stock frame (the identity check). With slots moved, the hook copies the words and sound block of each source track (up to 16 x 118 bytes) and writes each moved slot: estimated 2 000 to 5 000 instructions per block, 3 to 7 M instructions per second, a few percent of the ColdFire, in the block interrupt. [O] measured cost on the device.

## 7. Paraphony follow-up (not built)

Notes over the pool limit, Nina style: extra sample players that share an existing voice's filter and amp. Needs DSP code: a hook in the per-voice render (`FUN_1c4f81`, the dsp-voice hook site of core/dsp-voice) that renders N extra sample cursors into the voice buffer before the filter, and a per-voice table of {sample, start, step} that the ColdFire writes through core/dsp-link. The pool then gives a note over the limit to the voice of its track's latest note as an extra cursor instead of stealing. The cost budget is section 6.

## 8. Risks and open items

- **[O]** Hardware: nothing has run on a Digitakt II.
- Sound parameters are per track: all voices of a track follow its knobs, p-locks and LFOs; a p-lock on a later trig changes the earlier notes still sounding. Per-voice p-locks would need a snapshot of the sound block at the trig.
- A borrowed voice comes out of the slot's own channel in USB multi-track audio (Overbridge).
- The type-1 machine's per-track position (`0x47db41d0`) and the slice bounds are per track: a pool track on such a machine shares one position. Only stock sample (type 0) tracks were tested; run-time machines (dsp-voice) and the other stock types are [O].
- A note-off of a muted track is dropped by the stock code before the hook (the event's mute test): a key held across a mute keeps its voice until its length ends.
- Stop: the stock kill (release mask 0xffff) releases every slot; a stop that releases only the gated tracks releases their latest notes, and the older held notes of a pool track keep their own lengths [O] with an infinite length.
- Releasing or free: a released voice counts as releasing for an estimated tail length from its track's AMP REL (measured at REL 32: 60 dB down after about 5.5 s, 8250 blocks; assumed to double every 16 steps of REL; REL 127 never ends). [O] the REL curve is not measured beyond REL 32; a short REL is treated as longer than it is (it only orders the choice).
- A VOICES 1 track keeps its one voice through its release (a new note retriggers it, as stock), so it never leaves a tail on another voice.
- DN2: not read. The Digitone II has its own allocator.
- Port: a future DT2 OS moves the sites; the strict hashes then no longer resolve and the module is refused for that port.

## 9. Tests

- Device test `runtime/platform/voice-pool/tests/voice-pool.device.test.ts` (slot words read from the DSP's copy of the frame, DM `0x2558dc`, halfwords little endian: what the DSP played; a peek of the ColdFire frame can land between the stock build and the hook) (`pnpm nx:pilot run core/voice-pool:test-device--dt2`, image set `voice-pool`, about 4 minutes): 440 Hz on track 1 and 300 Hz on track 2 (stock slots 1 and 2 through test/stock-pool), USB MIDI. VOICES 1: three held notes, the last one sounds, no slot moves. VOICES 4: C-E-G on slots 0, 1, 2 with pitch words 0x3c00, 0x4000, 0x4300, sample slot 1 each, the three tones present. KEYBOARD view, TRIG 9, 11, 13 held: notes 60, 64, 67 on three slots, released when let go. VOICES 16: 16 held notes fill every slot (order 0, 3, 4, ..., 15, 1, 2: free slots by release age); track 2's note takes slot 0 (the oldest) after the fade and sounds with sample 2; track 1's 17th note takes slot 3 (the next oldest); every note-off releases. Release first: 16 held notes, three let go (the 4th, 6th and 9th), two new notes take the 4th's and the 6th's slots (the oldest releasing notes) with no cut, the 13 held notes keep their slots. Live recording of a held chord, played back: three notes in one block on three slots. DSP cycles: section 6. A saved `voice/count` reaches the module at the boot.
- Host tests `runtime/platform/ui/host/tests/menu.rs` `voices_*`: the rows only with the module, the saved key applied once, a turn sets the count and saves all 16.
- Not covered: run-time machines, song mode, sequencer stop with infinite lengths, hardware.
