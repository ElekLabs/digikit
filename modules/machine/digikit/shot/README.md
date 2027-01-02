# SHOT

digikit/shot: a sample-playback machine for every device, loaded at run time. It is stereo where a SHARC DSP plays the audio and mono where the secondary ColdFire (the peer) does. It plays one entry of its sample pool
once per note (a one-shot) through the per-module pool of API 1.5 (`<dk/sample/pool.h>`): 16 entries, kept per project. The parameter SMP
picks the entry. The picker adds PCM16 files (mono or stereo) to the pool through the runtime and sets SMP to the chosen entry; SHOT reads the pool.

| Word | Parameter | Knob | Range and default | Meaning |
| --- | --- | --- | --- | --- |
| 0 | SMP | D | 0 to 15, default 0 | pool entry that plays; turning steps through the pool, p-lockable; a modulated value above 15 selects 15; an empty entry plays the nearest published entry below it, else above, and is silent only when none is published |
| 1 | START | E | 0 to 127, default 0 | first frame, spread over the whole sample: frame = round(frames * v / 127) |
| 2 | END | H | 0 to 127, default 127 | end frame (exclusive) the same way; a knob turn never crosses START and END, but a value set another way (p-lock, LFO, CC, an old project) can put END at or before START, and SHOT then plays the piece between them (START 70, END 40 plays 40 to 70, in the direction of PLAY), never shorter than the knobs' closest gap (about 0.5 ms of a 1 s sample, 15 ms of a 30 s one, at least 2 frames), also with END one frame after START; the wave page marks that piece. With fine values (p-locks, LFO) END can come nearer to START than the knobs allow while still ahead of it: the piece then gets as short as that distance (2 frames at least); at START and behind it the knobs' shortest piece holds |
| 3 | PLAY | B | REV, REV.L, FWD.L, FWD; default FWD | stored 0 REV, 6 REV.L, 7 FWD.L, 3 FWD: .L loops from LOOP to END and fades by XFD. Stored 1 and 2 are the loops of older sounds: they loop START to END, show the same names, are not offered, and a turn of PLAY, LOOP or XFD goes on to 6 or 7. 4 and 5 play as FWD |
| 4 | TUNE | A | 0 to 127, default 64 | 64 is the played note unchanged; each unit is 3/8 semitone, so -24 to +23.6 semitones |
| 5 | LOOP | F | 0 to 127, default 0 | where the loop begins; 0 or before START, and at or after END, means at START. Heard by REV.L and FWD.L; an older loop first switches to them on a turn of LOOP or XFD, both at their defaults |
| 6 | XFD | G | 0 to 127, default 0 | length of the fade at the loop; 127 is half of the loop, never longer than the sample beside the loop. Equal power: the end of a pass fades into what lies one loop length before it (backwards after it). A new length holds from the next pass |

On the Digitakt II LOOP and XFD are words 29 and 30 of the sound. An LFO that aims at one of them keeps its aim when the track changes to a stock sample machine, where the two words are the sample bank and slot (the screen says `SRC SLOT`), as with any destination after a change of machine. A p-lock on them stays too and does nothing there.

All devices use the same ColdFire part (`src/module.c`, `pages.c`, `sample_view.c`): the same parameters, the same two opt-in pages and the same 16 pool slots, so a saved selection means the same entry everywhere. The voice differs (see Voices). The two opt-in pages (machine contract 1.5). The control page binds TUNE A, PLAY B, SMP D, START E, LOOP F, XFD G and END H,
with the native left LEV fader. A bounded overlay uses code-native tune/sample boxes and a portable PLAY mark. TUNE displays signed whole
semitones and an exact fractional row, without changing pitch's 0..127 range or 3/8-semitone scale. An empty selected pool slot is a dotted
sample box at D; a ready box shows its local index, with compact loading/missing marks. There is no center status text. START is bottom-left E LOOP F, XFD G and END
bottom-right H on both pages. The waveform page has ZOOM at C. One detent is one step; 8 steps double the zoom (ratio 2^(steps/8)), up to one frame per pixel
(at most 16 doublings); one turn event moves at most 16 steps. The label is `x1.0` to `x9.9` with one decimal, `x10` and up without, `xMAX` above 9999. Zoom is UI-local per track.
It shows the loaded sample's min/max overview, a permanent zero line and contrasting trim flags. Zoom is anchored on the active marker (START, LOOP or END): START each time page 2 is entered, then the marker turned last on page 2 (START wins when both changed). Its value is underlined. When the zoom
changes, that marker keeps its screen position, and 1x shows the whole sample. Turning START, LOOP or END pans the view only when the marker is outside it,
just far enough to put it 1/8 of the span from the edge it came from. A marker outside the view is drawn as a small solid arrow at that side of the plot
(at its flag row) instead of a line. The waveform is scaled vertically to the visible peak, up to 8x (display only; silence stays flat). When one pixel covers less than one overview bin, the page asks the runtime for a detail
window (`sample_pool_peaks_window`, 95 columns of the viewport, computed in the background); until it is ready the previous detail window stays on screen (rescaled) where it covers the viewport, and the overview is drawn stretched elsewhere. The
ready sample box shows its local slot index; the waveform page keeps its upper area free for the graph. The plot is 95 x 31 pixels from row 9 of the canvas, with the zoom readout above it, under knob C. Under the plot are the names and values of START, LOOP, XFD and END, under knobs E to H; LOOP and XFD are shown only for a loop that uses them, and the value of the knob turned last is underlined. The LOOP marker is drawn when the loop begins after START, and the two pieces of the fade are hatched. SRC/SYN cycles the two pages.
The ordinary `DK_PAGE` remains the storage/parameter schema; its fixed knob slots do not constrain these custom bindings.

- Pool: click SMP at D (release without a turn) to open entries 00 to 15 with name and state. The current entry is marked with `>` and selected.
  YES on a slot that holds a sample (or is queued or loading one) selects it: SMP is set and the page is back, nothing is loaded. YES on an empty slot, or on a
  slot whose load failed, opens its file browser; YES on a file loads that slot, sets SMP and returns to the control page. A browser for a slot that has a file
  opens in the file's folder with the cursor on it (a folder that is gone gives the nearest one above). Slots retain their indexes when cleared. RIGHT on a slot
  in use gives REPLACE (the browser for that slot), CLEAR and INFO; on an empty slot CLEAR and INFO; NO goes back one level. The pick writes SMP of the clicked track with
  `param_set` (API 1.6); while TRK, FUNC or PAGE is held it writes nothing and the page shows `RELEASE KEY TO SET SMP`. The chooser is described in
  `docs/design/ui-rules.md`. `on_click = shot_smp_click` of the SMP parameter follows the custom D binding; the test route `test/track-select` fills the
  pool in tests.
- Pitch: MIDI note 60 plays the sample at its own speed; the cursor rate is `srcrate / 48000 * 2^(semitones / 12)` in Q16.16, limited to 1/65536 to 64
  frames per sample. As in the stock one-shot, SMP is read at note-on; END, PLAY, PITCH and the note follow every block. A one-shot reads the START
  of note-on, so a moved START counts from the next note. FWD reads from the cursor to END; REV reads down to START.
- A PLAY change under a note turns at the current cursor (or switches between loop and one-shot): the old reading fades out under the new one over
  about 3 ms (`src/voice/shot_fade.h`). A change during that fade waits for its end, and a loop keeps its markers until then: a marker that moves during the fade is read when it has ended, so that nothing moves the cursor under it. On a SHARC device both readings are read the direct way
  (exact frames or six points, no half-band filter) during the fade, and the fine reading takes its history in the block after it.
- A one-shot whose END comes down to the cursor (or behind it) ends by the same fade: it reads on while it falls silent. A note that reaches END by
  itself ends as the stock one-shot does, in one block.
  REV.L and FWD.L loop in the direction of play: the cursor starts at END - 1 (REV.L) or START (FWD.L) and wraps by the loop's length at the other
  end. The loop is [LOOP, END), with the fade of XFD; in the loops of older sounds (stored 1 and 2) it is [START, END) with no fade. One rule gives the
  frames of the loop and of the fade to the page and to both voices: [`<dk/sample/loop_piece.h>`](../../../../sdk/include/dk/sample/loop_piece.h), tested
  against one table of cases (`sdk/tests/sample/loop_piece_cases.txt`). A looping voice never ends by itself (a new trigger restarts it). Loop play modes behave like the stock Digitakt II: the voice keeps looping silently under a released AMP
  envelope, and the playhead line keeps moving. (An optimisation that ends the silent voice is parked on the branch `parked/loop-end-amp-fade`.) A sample of fewer than 2 frames does not loop.
- Markers moved under a looping note count from the next pass: the pass that plays ends where it was going to end (forwards at the old END, in reverse
  at the old loop start). START, LOOP and XFD (in reverse END and XFD) are taken until the reads reach the seam, and at the seam itself, so that a loop of about a millisecond can be left too. A loop that moved wholly out of the
  pass that plays begins at the next round, by the short fade. A loop that a block covers whole is taken at once. One rule for both voices:
  [`<dk/peer/loop_markers_in_force.h>`](../../../../sdk/include/dk/peer/loop_markers_in_force.h), tested against
  `sdk/tests/sample/loop_markers_in_force_cases.txt`. The page shows a moved marker at once. After a change of PLAY, a cursor behind the region (below
  it forwards, above it in reverse) plays on into it; one past the far end goes to its first frame (in reverse END - 1). A rate above the region length in frames per sample ends the voice (one wrap per frame).
- Peer devices (the Syntakt): the peer voice plays mono: the sample store of the peer folds a stereo sample to (L + R) / 2 when it copies it, and the voice plays that one plane, centred. All parameters work as on the other devices. It computes with the SDK verbs of `<dk/fixed/q31.h>` and `<dk/peer/pcm16_reader.h>`; which markers and which fade are in force are `<dk/peer/loop_markers_in_force.h>` and [`<dk/peer/loop_in_force.h>`](../../../../sdk/include/dk/peer/loop_in_force.h) ([finding 254](../../../../docs/findings/254-syntakt-peer-voice-cost.md)).
- Stereo (SHARC devices): a stereo sample gives distinct L and R through machine contract 1.2 (`out_r`). A mono sample plays centred (`base_r = base_l`). On the
  Digitakt II R goes to the odd voice of the stock voice pair. On the Digitone II L and R are both heard: all pre-pan stages have R twins
  (`docs/design/dn2-stereo.md`, phase 2); the fallback to R = L is only a guard.
- Lifecycle: `note_on` takes the pool index from the SMP word and copies that entry's `dk_sample_pool_entry` record under the admission and epoch macros; every
  `render` checks the epoch and acquires and releases the entry. A stale token (clear, a new load, a stock reset) or an entry that is not ready gives
  a silent block and `DK_DONE`.
- Packing: `patchkit pack digikit/shot --device DEVICE`. On a SHARC device the pack carries the pool table in the DSP section (kind 2 record) and declares API 1.5 and machine
  contract 1.5; the runtime reserves it when the module loads and writes the records over the DSP link once the DSP image is in. On a peer device the pack carries the peer voice (`shot_desc`, `shot_pool`) and the host writes the records into the state of each voice.
- Filling the pool in a test: the fixture `test/track-select` (`tests/fixtures/modules/track-select`) calls the pool API for the
  first table in the image (handle 1). Request 0x3e with body `[1, 0x61, ...path bytes]` is `sample_pool_add` (the reply body is the pool index);
  `[1, 0x63, index]` is `sample_pool_clear`; request 0x3f with body `[1, index]` returns the BE32 status (3 = ready) and, when ready, frames,
  rate, channels, token.

## Sources

- `src/module.c`: the machine, parameters, page and the pool table declarations; `init`/`fini` open the pool handle and start the picker;
  `shot_smp_click` (the SMP click action) opens the pool list with the current entry marked; `smp_pick` sets SMP.
- `src/pages.c`: the two native pages (draw and event callbacks). The short name and page name are SHT.
- `src/sample_view.c`, `src/sample_view.h`: the view of one pool slot (info, peak copy and the detail window cache).
- `src/shot.h`: internal header shared by the C sources.
- `src/shot_params.h`: parameter word indexes shared by C and both voices.

## Voices

The manifest chooses the voice object by the `[capabilities] dsp` of the device (`requires = { dsp = "sharc" | "peer" }`, resolved by `patchkit pack` against `devices/*.toml`), so each pack holds one voice.

| Voice | Devices | Source | Output |
| --- | --- | --- | --- |
| SHARC | `dsp = "sharc"` | `src/voice/dsp/shot.s` | stereo, every sample read by the SDK's fine reader `_dk_sample_pcm16_stereo_fine` (`sdk/dsp/sample/pcm16_stereo_fine.inc`: exact frames at the original pitch, else six frames at twice the rate and a half-band; a mono sample passes `base_r = base_l`) |
| peer | `dsp = "peer"` | `src/voice/peer/shot.c` | mono, the one plane of the pool entry (the store folds stereo to (L + R) / 2), read linearly |

- `src/voice/shot_voice.h`: what both voices share: the pool size, the decoding of START, END, PLAY and PITCH, the rate limits and the stock gain and end ramp. `shot.s` writes the same numbers as literals.
- `src/voice/peer/shot.c`: the machine contract in C for the secondary ColdFire. Position-independent, integer arithmetic only (no FPU, table, library call or 64-bit type); the floats of the block are built from their bits. It exports `shot_desc` and `shot_pool` (the pool table is in the state of each voice, outside the bytes that note_on clears). Every render reads `ready` and `token` of the pool record again and reads the PCM only through the base of that moment; a stale or not ready entry gives a silent block and `DK_DONE`.
- `src/voice/dsp/shot.s`: `render`, `note_on`, the table storage and the descriptor.

## Tests


- `tests/sweep.rig.test.ts` (both SHARC devices) and the last case of `tests/shot-peer-voice.hostc.test.ts` (peer): the settings of `tests/sweep-cases.ts`, which are the ends of START, LOOP, END, XFD, PLAY and TUNE plus 300 seeded random settings with knobs that move under the note, on samples of 1 to 200,000 frames. No load or read is outside the sample, no value is one that nothing set, and the output is within full scale. A failure names the case by its number and settings.
- `tests/long-loop-cases.ts`: loops and fades of 32,767 frames to a sample of 32,465,920 frames (all of the Syntakt's sample memory), in both directions, at pitches below and above 1, and with XFD and LOOP moved, on both SHARC devices (`tests/long-loop.rig.test.ts`) and the peer voice (`tests/shot-peer-voice.hostc.test.ts`), against the ideal signal of `tests/loop-ideal.ts` in double precision. A case puts the cursor at the places it looks at. The peer voice is within 2.5e-4 of full scale; the SHARC voice adds 3 / fade and 2 * fade / 2^31: the step of its fade is floor(2^31 / fade), short by at most 1 part in that number (0.5 % at 10,821,640 frames; the case of the longest fade measures 0.28 % of full scale).
- `tests/turn_ending_cases.txt`: what a turn of PLAY does and when a marker ends a one-shot. The peer voice (`tests/turn-ending.hostc.test.ts`), the SHARC voice and the model of the reference tables (`tests/test_shot_turn_ending.py`) are tested against it; the model's markers against the SDK's table (`tests/test_shot_markers_model.py`).
- `tests/jump-cases.ts`: markers moved again while a short fade runs must not step the output, on both SHARC devices (`tests/jumps.rig.test.ts`) and the peer voice (`tests/shot-peer-voice.hostc.test.ts`).
- `tests/play.hostc.test.ts`: what each PLAY value plays. `tests/loop-{words,play,load,long}.device.test.ts`: the switch from an old loop, the loops and fades on the emulator, the SHARC load and a long looped note.
- `tests/pages.hostc.test.ts`: C host test of the pages and the pool view (`tests/pages-host.c`). The SDK widget and region tests live in `sdk/tests` (run by `sdk:test-host`).
- `tests/dsp/shot.dsp.ts` and `playback.dsp.ts`: the one case table of both voices. The SHARC voice runs it on the SHARC-only rig through the real adapter (`digikit/shot:test-dsp`), against reference tables of a float32 model (SMP picks the record). Where the two voices' readers differ, the peer's table is in `tests/dsp/ref/peer/`.
- `tests/shot-peer-voice.integration.test.ts`: the same cases on the peer voice, compiled for the host (`tests/voice-host.c` plays a script of pool entries, parameters and notes) and judged by `dsp-motion --judge`. The sample planes serve as the mono entry (the left plane; the fold of the store is the store's own test) and the output is compared with the left tables within 5e-7, because the peer voice computes in fixed point. A recording does not show the read position, the playhead or the cost, and the case that closes an entry through the SHARC control words is not run.
- `tests/shot-user-samples.device.test.ts`, `tests/shot-{pool-planes,stereo-audio,supersede}.device.test.ts`: the pool API, the stereo output and an SMP phase on the emulator.

```sh
mise run module:check -- digikit/shot
```

## Syntakt emulator

The Syntakt 1.42 emulator prepares the peer link automatically when you select the stock SYX with Runtime enabled in Workbench. Install the SHOT pack and its machines and samples services through the usual module flow. Select SHOT in the native machine list on a digital audio track and choose samples with the SMP picker as on the other devices: on the SYN page click the SMP encoder (release without a turn) to open the pool list, also while the pool is empty. TRK, FUNC and PAGE held, a turn, or any other key cancels the click. Upload samples into the digikit sample store, not into the stock Syntakt numbered slots.

The peer voice plays the chosen pool entry in mono on every digital track whose machine is SHOT (the track's machine type selects the voice, as on the other devices). A track left on SHOT's type when it is unloaded plays silence until its machine changes.
