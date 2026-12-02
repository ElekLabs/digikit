# core/voice-pool

Optional. On the stock Digitakt II every track has one voice: a new note cuts the last one. With this adapter in the image, **SETTINGS > DIGIKIT > VOICES** gives each track a voice count (TRACK 1 .. TRACK 16, 1 to 16; default 1). The 16 voices are one shared pool, as on the Digitone: a note takes a free voice, and when none is free it takes the oldest note that is releasing (Nina style), only then the oldest held note. A track at VOICES 4 plays chords from its trigs (NOT1..NOT4), from held keys and from MIDI, each note with its own pitch and envelope; another track still plays its notes on whatever voice is free. VOICES 1 is the stock track. DT2 1.17 only; in no default patch set.

## How it works

The DSP plays block-frame slot k on its voice pair 2k, 2k+1; the block interrupt (vector 191) fills slot t from track t. The pool moves notes between slots on the ColdFire (`ports/fw/voice.toml`, `src/`):

- `cf.voice.hook.note_on` (`0x4002e4a0`) and `cf.voice.hook.note_off` (`0x4002e64c`) record every note event of the block (a trig's NOT2..NOT4 too, for a pool track).
- `cf.voice.hook.frame_end` (`0x4002f162`) runs the allocator (`src/pool.c`) on the finished frame: each new note gets a slot (at its count: its own oldest releasing, else held, note; else the home slot when free, else the slot released longest ago, else the oldest releasing note, else the oldest held note; releasing = the DSP reports its amp envelope still above -60 dB), and every slot gets the words and the sound block of its track with the note's own pitch and velocity; the trig, release, filter trig, filter release and type-1 masks move with the slots. A slot that changes track is faded first: volume 0 for 2 blocks (1.3 ms), then the new note.
- `cf.voice.hook.rec_chord` (the recorder's `track_not_midi` call): a held chord records as one trig with NOT2..NOT4 on a pool track, as on a MIDI track.
- `cf.voice.hook.rec_note` (the recorder's call, `src/rec.c`): a trig holds four notes, so of a held chord of more the notes 5 to 8 are recorded on the next step and 9 to 12 on the step before, micro timed to 1/24 step after and before the chord (two trigs of a track on one tick play as one; a chord played early takes the step before first; the far side of a chord off the grid is clamped at 23/24). A neighbouring step with a trig of its own is left alone; notes without a place (13 and up) are dropped, as stock drops a fifth.
- While every slot holds its own track's latest note the frame is not touched: VOICES 1 everywhere is the stock frame.

`voice_pool_ctl(track, count)` sets a count (the info table entry `voice_pool_info`); the DIGIKIT menu shows the VOICES rows only when the entry is there, applies the saved key `voice/count` (16 bytes) when the boot builds the SETTINGS list and saves it on every change.

ANALOG (SETTINGS > DIGIKIT > ANALOG: ALL and TRACK 1..16, 0..127; ANALOG VOICES: per track 4, 5, 6 or 8 virtual voices, RR or BACKTRACK, or RANDOM) is voice component modelling after voicecomponentmodeling.com: each virtual voice has a fixed, curated set of component offsets (pitch up to about 10 cents, a key-tracking pitch error, filter cutoff, filter envelope amount and times, amp envelope, level, drive) and a slow pitch drift under 1 cent, all scaled by ANALOG; 0 is the stock frame. RANDOM has no virtual voices: each note draws its own offsets, every one uniform within the span its parameter has over the eight profiles (a xorshift draw at the note-on; the drift as before). The offsets go into the slot's sound block (`src/analog.c`); the fine pitch is applied by the DSP hook to the voice's step.

## Include it

```sh
mise run patch -- --firmware firmware/Digitakt_II_OS1.17.syx \
  --modules core/runtime,core/rows,core/dyndsp,core/ui,core/voice-pool \
  -o out/patch/digikit-dt2-voices.syx
```

## Scope

- KEYBOARD: the stock keyboard is mono with a key stack (letting go of the latest key sends a note-on for the key held before it); on a pool track that key keeps its own voice.
- The sound parameters (knobs, p-locks, LFOs) are the track's: every voice of a track follows them. Only pitch and velocity are per note (the latest notes also follow the track's slide). A p-lock on a later trig changes the earlier notes still sounding.
- A borrowed voice comes out of the slot's own channel in USB multi-track audio.
- A note-off of a muted track is dropped by the stock code before the hook: a key held while its track is muted keeps sounding until its length ends or the track plays again.
- PARA (SETTINGS > DIGIKIT > PARA, per track: OFF, TIME, TIME RTRG, DIST, DIST RTRG): a note over the pool pairs onto one of its track's voices as a second note with its own sample cursor, pitch and amp envelope, sharing the voice's filter and sends (Delia style), so 32 notes. Each note of a pair has the track's AMP envelope (ADSR or AHD, the values the voice gets, p-locks and LFOs included) from its own note-on to its own note-off: the DSP steps the stock envelope generator once per block for each note and ramps the note's gain to the level, before the two are mixed into the voice's filter (`src/dsp/para.s`; the voice loop's own envelope call leaves such a voice alone). A second note let go fades alone and gives its place to the next note once it is silent; the voice stays open until both envelopes have ended. TIME/DIST pick the voice of the latest note or the nearest in pitch, RTRG restarts the voice's envelopes. The second note plays at its own velocity (stock's 40 dB curve); velocity modulation of the filter or envelopes stays with the host voice. The filter envelope is the voice's (it releases with the first note). The DSP side is `src/dsp/para.s` (a retarget of the voice loop's sample render call and of its amp envelope call).

## Tests

`tests/voice-pool.device.test.ts` (`pnpm nx:pilot run core/voice-pool:test-device--dt2`): track 1 plays a 440 Hz sine and track 2 a 300 Hz sine from stock slots 1 and 2 (test/stock-pool); MIDI notes on channels 1 and 2. VOICES 1: mono, no slot moves. VOICES 4: a held C-E-G is three slots with their own pitch words and the three tones in the output; the same with three trig keys held in the KEYBOARD view. PARA amp envelopes: a second note's level over 950 ms against a stock note's with the same ADSR and AHD settings, a second note let go while the first sounds on, its place free for the next note, a second note held after the first. VOICES 16: 16 held notes fill the pool, track 2's note takes the oldest one after a fade (no sample step above the steady chord's), track 1's next note the next oldest; every note-off releases; with three of 16 held notes let go, new notes take the releasing slots, oldest first, and the held ones stay. A recorded chord plays back from its trig as three notes in one block; chords of 6, 8, 12 and 16 notes play back from their neighbouring trigs within about 1/24 step. PARA with OVERDRIVE: a note that pairs onto a voice at a low level is never louder than the same note alone. A sequencer trig, a MIDI note and a key start alike. The DSP's cycles per block are read with no voice and with 16. A saved `voice/count` reaches the module at the boot. The menu rows are host tested (`runtime/platform/ui/host/tests/menu.rs`, `voices_*`).
