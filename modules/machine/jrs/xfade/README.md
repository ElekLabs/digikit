# XFADE

jrs/xfade: a stereo sample player for the Digitakt II, loaded at run time. It is a fork of digikit's SHOT machine (same pool, picker, pages
and reader) with two additions: a crossfade at the loop point, and a time stretch.

| Knob | Parameter | Word | Range and default | Meaning |
| --- | --- | --- | --- | --- |
| A | TUNE | (stock) | the stock tune | folded into the voice's pitch by the adapter; the DSP reads only the pitch (see "TUNE") |
| B | PLAY | 0 | REV, REV.L, FWD.L, FWD; default FWD | the stock PLAY glyph and order, clamped at both ends; .L loops STRT to STRT + LEN |
| C | XFD | 1 | 0 to 127, default 0 | crossfade at the loop point, 0 to half the loop (FWD.L and REV.L) |
| D | SAMP | (stock) | the stock sample slot | the stock ONESHOT SAMP: list, preview, +Drive, quick assign, p-locks, LFO (see "SAMP") |
| E | STRT | 2 | 0 to 127, default 0 | first frame and loop start, spread over the whole sample |
| F | LEN | 3 | 0 to 127, default 127 | the end is STRT + LEN, clamped to the sample's end (as stock); a turn applies at the loop point |
| G | SPEED | 4 | -64 to +57 (fine), 8BAR to 1/4B, default 0 | 0: no time stretch; v: the sample's time at 2^(v / 32) (0.25 to 3.5), the pitch kept; FUNC + turn snaps to the bar lengths (the region lasts 8 to 1/4 bars at the tempo; a bar length plays at 0.125x to 8x). A plain turn sweeps -64 .. +57 with the bar lengths in it, each where its speed falls for the tempo, STRT and LEN (see below; `dk_param_plain`, core/plock-class-step's plain-turn hooks, DT2) |
| H | LEV | (stock) | the track level | the stock LEV |

A project saved with a build before knob D became the stock SAMP (commit `5fd540d41`) holds XFADE's old SAMP word in knob H's Sound word (34), which is now the stock LEV: its XFADE tracks load with LEV at that number (0 for the first sample: silent). Turn LEV up once and save the project. core/voice-pool does not write Sound words (`tests/xfade-pool.device.test.ts` reads all 72 around steals, PARA, ANALOG, the DIGIKIT menu and a project save and load).

SPEED's plain turn (src/speed_sweep.c, the same on the page knob, a held trig's lock and TRK + knob): a bar length whose speed lies inside the free range
sits between the free value just below that speed and the one just above it, one ordinary step: a slow turn passes `-32`, `1BAR`, `-31` (120 BPM, LEN
64 of a 2 s sample). On it the stored value is the bar length (tempo-locked); a step onto or off it changes the speed by at most the step. A step of at
most one unit stops on a bar length it passes; a faster (accelerated) step passes it. The places move with the tempo, STRT and LEN; the stored
value does not. A bar length outside the free range (slower than -64 or faster than +57) is not in the sweep: only FUNC reaches it, and any plain turn
of it goes to the nearest end (-64 or +57). FUNC + turn steps from bar length to bar length (from a free value: the next one in the turn's direction),
skipping those that need less than 0.125x or more than 8x (a bar length within 16 words, 0.14 %, of an end plays at that end); 0 (the free value, no stretch) is one more FUNC stop in speed order among them (1BAR, 0,
1/2B when 0 lies between), stored as the free value 0. A bar length on 0's speed stays a separate stop, just above 0.

SPEED's knob indicator on page 1 (the module draws G's encoder over the stock one, the same circle and needle): the free range -64 .. +57 spans
the whole travel (0 sits a little right of the top); a bar length is drawn at the place of its speed for the tempo, STRT and LEN (with the free
values next to it; at the nearest end when it lies outside the free range), and moves with them while the page is shown.

Page 1 is the stock SRC page with the module's glyphs over it (PLAY icon, SPEED's signed value and indicator under G; TUNE, SAMP and LEV are stock). Page 2
shows the waveform with the dotted START and END markers and the inverted playhead, the mini TUNE, PLAY, XFD and SAMP on top, and STRT,
LEN, SPEED, ZOOM (H, a page-local control) and a mini LEV at the bottom.

## TUNE

The DSP reads `dk_voice_in.pitch`, which holds the note and the stock tune of knob A. Both canvas pages bind A to the stock TUNE with
`dk_page_bind_stock` (runtime 0.13.4, a local SDK addition, `src/stock_tune.h`): A turns like the stock TUNE (FUNC snaps octaves, p-locks),
page 1 shows the stock TUNE widget and page 2 the value in semitones. For an SDK without the binding, drop `src/stock_tune.h`: A then shows
the stock TUNE glyph at its rest value and does nothing, and the pitch follows the note only.

## Crossfade

The loop is [START, END) with END = STRT + LEN. In FWD.L, over the last X frames before END, the X frames before START fade in linearly
(out = A + g (B - A), g rising 0 to 1), so the jump from END to START joins that audio to itself (SFZ `loop_crossfade`). X = round(XFD *
(END - START) / 254). With fewer than X frames before START (STRT near 0), the loop's own head [START, START + X) fades in instead and
the wrap re-enters at START + X, so every wrap is faded and the loop after the first pass is X - START frames shorter; X is then at most
a third of END, which keeps the fade at most half the loop that plays. REV.L does the same at START with the frames after END (the top
of the loop, and at most a third of the frames above START, when the end is near the sample's end). The first pass keeps its attack. FWD
and REV play as in SHOT, and with XFD 0 both loops are SHOT's bit for bit, over the whole sample too (rig cases).

As in stock, a turn of STRT or LEN does not move the loop under the playhead: the playhead carries on and the change applies at the loop
point. FWD.L and REV.L latch per loop cycle (from the note's start, or a wrap, to the next wrap): the end (START in REV.L) and X when the
cycle starts, the loop start the playhead jumps to (END in REV.L) when the block first reaches the fade zone. So the crossfade always reads
one region and the wrap joins it without a click, also while STRT moves the end. A playhead outside the new loop carries on into it.

## Time stretch

SPEED 0 is the plain reader above, bit for bit: the note and TUNE change speed and pitch together. Any other SPEED stretches in the time
domain, per region: a grid cursor runs at the sample's speed times 2^(SPEED / 32) and is the time; a read head runs at the pitched rate
and plays. A splice fades a new head in over L samples with a raised cosine while the old one fades out. SPEED and TUNE are independent.
The grid cursor and the read head that splices back to it are after capicola's Granule (github.com/heavylight-industries/capicola,
`lib/Granule.h`, AGPL-3.0, by heavylight industries). The model is `tests/xfade_model.py` (`stretch`, with the rules in full); the DSP
follows it step by step and the rig compares them.

- **Hits (transient lock).** A detector reads both planes ahead of the cursors (the mean of their sums, so a sound on one side has
  its onsets), in hops of 64 frames (at most 4 a block, up to 2560 samples ahead): a hop whose high-frequency or level sum is 4 times
  its decaying envelope is an onset. When the grid is 64 samples
  before an onset, the head is spliced (64 samples, no search) to 64 samples of its own frames before it: every hit plays once, from its
  attack, on time, at any SPEED. Faster: the hit before is cut short. Slower: the head is taken back between the hits (never over
  the 512 frames after an onset, never past the next one) until the grid arrives.
- **Soft note starts.** A note that enters at the level of the notes still ringing (a plucked line, keys) does not rise 4 times in a
  hop. A second, slow detector sums the last 8 hops (10.7 ms) and compares them with 1.5 times their own envelope of 8 to 16 hops
  before (it falls 1/64 a hop; after an onset it is the hit's own level until the 16 hops of rest end, so a hit's body is no second
  onset). The onset is the first of the 8 hops that is as loud by itself. Both detectors fill the same queue.
- **Reverse (REV, REV.L).** Scanning down, an attack is where two hops are 4 times the two hops below them; its first frame is the loud
  hops' low edge (a one-shot whose first frames are loud ends on one). When the grid is 768 samples before an attack, the head is
  spliced (256 samples) to 768 samples of its own frames above it: the hit's body plays to its cut in one piece and the cut is on
  time. The head never starts above the attack before (it would play that one again), and no search moves it while it runs in.
- **Sustained sound (search).** Between onsets the head leaves the grid; at 1024 frames (not in the 2048 samples after an onset: the
  attack and body play untouched) a search over two blocks picks where the new head starts: of 61 starts 16 frames apart around the grid
  (+-480 frames: a period down to 50 Hz) the one whose 32 points 16 frames apart correlate best with what the head plays next,
  normalised by the segment's energy, then the best of the 17 starts a frame apart around it. The splice is as long as the match is poor:
  256 samples from rho^2 0.81, 512 from 0.36, else 1024, and its sum is lifted by 1 + lift (1 - w) w (lift 0, 0.28, 0.76, 1.44), so
  two grains that do not correlate keep their power (no level dip, no chop at the splice rate). The searches read the mean of the
  two planes. A search that finds the head itself (the head near the next hit, the grid close behind) starts no splice.
- **Loops.** The grid wraps. A loop that starts on an attack (its first hop against its last) wraps like an onset: the head is spliced
  to the audio before the loop's start so that the start is whole and on time (no audio there, as at STRT 0: the start comes in at full
  level while the old head fades out). Any other loop joins its end to its start through the search, in phase. XFD sets the wrap's
  splice: 256 samples at 0, 512 below 64, else 1024 (the search's splice is at least that).
- **SPEED turned while a loop plays.** The grid keeps its place in the loop and runs on at the new speed, so no hit is skipped or
  played again; the loop is back on the bar at the next trig. A wrap is spliced once whatever the grid does meanwhile: a grid that
  slows after the wrap's splice has started wraps when the head reaches the loop's start (the hit that already sounds is the
  downbeat), and a wrap the grid reaches early (it sped up, or another splice still ran) takes an onset's 64-sample splice as soon
  as it can.
- One-shots end when the grid leaves the region. STRT, LEN and PLAY are live (a grid outside a new region moves into it, the head
  follows through a search), and a SPEED p-locked on from 0 starts the stretch at the cursor.

Why not a phase vocoder: an FFT per voice does not fit the voice's block (12140 instructions for 32 samples), and it smears drums.
Why no onset map made at load: the detector costs about 190 instructions a hop on the DSP, needs no table per sample slot and follows
STRT, LEN, REV and p-locked slots as they are.

Measured (model renders, which the rig proves equal to the DSP's; `out/runs/xfade-stretch/`, before: the two-grain overlap-add with
1024-sample splices and a 17-candidate search that this replaces; SPEED +8, +16, +32, -8, -16, -32):

| | before | now |
| --- | --- | --- |
| drum break (20 hits): missed | 1, 1, 6, 4, 15, 16 | 0 at every speed |
| doubled or smeared onsets | 0, 0, 2, 4, 15, 20 | 0 |
| largest timing error | 10 to 15 ms | 0.9 to 2.0 ms |
| weakest attack (peak of the hit's first 4 ms) | down to -23 dB | 0.0 dB |
| bass note 55 Hz: energy off its partials (warble, buzz) | -1 to -13 dB | -43 to -51 dB |
| chord (4 notes, equal tempered) | -6 to -15 dB | -25 to -32 dB |
| harmonic tone 220 Hz | -8 to -16 dB | -42 to -51 dB |
| pitch wobble of the tone's fundamental (rms) | 12 to 39 cents | 0.2 to 0.8 cents |
| envelope ripple of the tone (the ideal stretch: 0.47 dB) | 0.6 to 1.1 dB | 0.47 dB |
| of the bass note (ideal 0.9 dB) | 4.3 to 6.6 dB | 0.8 to 0.9 dB |
| strongest amplitude modulation line, 8 to 200 Hz, vibrato voice | -27 to -37 dB | -51 to -59 dB |
| drum loop: the first hit after a wrap | -0.4 to -4.7 dB | 0.0 to +0.3 dB |

Soft starts, reverse, one side, slow speeds (`out/runs/xfade-stretch-v3/`: a layered 2-bar break of 40 hits, the same reversed and on
the right plane alone, a plucked line of 15 notes that ring over each other; a hit is intact when its first 10 ms correlate at 0.8
with the output near its time; before: commit b39d05ecb; SPEED +8, +16, +32, -8, -16, -32):

| | before | now |
| --- | --- | --- |
| plucked line: notes not intact | 1, 2, 3, 0, 0, 2 | 0 at every speed |
| its spectral distance from the ideal stretch | 3.6 to 5.3 dB | 2.2 to 3.0 dB |
| reversed break: hits not intact | 6, 9, 11, 0, 2, 9 | 2, 3, 3, 0, 3, 4 |
| its level against the sample's own (rms) | 4.9 to 9.9 dB | 1.6 to 4.0 dB |
| break on the right plane alone: hits not intact | 6, 7, 20, 0, 4, 10 | 0, 1, 2, 1, 0, 1 |
| break: largest timing error of an intact hit (hats under a crash) | 8 to 25 ms | 6 to 21 ms |
| the 5-hit test break at -32, -64: searches that splice the head onto itself | 4 of 36, 11 of 92 | 0 |
| SPEED jumped 16 times in a loop from the sample's start (XFD 64, 127; 2016 turns in all): turns with a dropped hit | 134 | 2 |

Cost per block (rig instructions, of 12140 for a voice): the plain reader 2770, a stretch block about 4300 (a stereo sample; the
detector reads both planes), a block that splices 6540, the worst block (a coarse search over all 61 starts) 10542: 13 % stay.
Neither search block runs the detector, and a loop's attack test runs a block before its search.
A SPEED p-locked back to 0 during a splice drops the fading-in grain at once (not measured for a click). Limits: a hit the detector
does not see (a hat under a cymbal, a hit within 21 ms of the last, a note that enters below the notes that ring) is stretched like
sustained sound; much slower than the sample, a tail that decays fast swells again where the head is taken back (the level steps up:
at a quarter of the speed the last hat of the test break counts as one more onset); in reverse a hit's body repeats above its cut
while the grid is slower than the head; above 8 frames a sample (pitched up 3 octaves) the detector cannot keep ahead and the search
works alone.

Envelope gain, an audition build (`XFADE_ENV` in `src/dsp/env.inc`, off: the main build is the same bytes as without it). With it
the head's level follows the level at the grid (review item 3 of `out/runs/xfade-stretch-review`): a tail fades over the stretched
time instead of stepping at each splice. It changes the character: tails scale with time, and a slowed sample's room is lifted
by up to 12 dB. The head, the grid and a splice's new head each keep a level window (mean |x| of the last 24 hops of 64 frames,
8 points a hop, cut at the last onset); the gain is grid level / head level within 1/4 .. 4, none inside 1 dB or for cursors
within 128 frames, one-sided (a head ahead of the grid is only lifted, one behind only lowered), 1 at an onset and during a wrap,
half way to its target a block, as a ramp in the block's gain ramp. Forward only: REV and REV.L are unchanged. The model is
`stretch(..., opts=dict(env=True))`; the rig proved the build equal to it bit for bit on 10 cases, which are not in the tree (they
fail on the main build): `out/runs/xfade-stretch-v3/env/rig_env.py` writes them. Model, envelope error off > on in dB rms: the
break at SPEED -8, -16, -32, +16, +32: 1.5 > 1.0, 2.1 > 1.2, 2.6 > 1.6, 2.4 > 1.9, 3.8 > 2.2 (attacks unchanged); bass 0.9 > 0.8
at -16, 1.0 > 0.7 at +32; pluck, chord unchanged, pad 1.3 > 1.4, voice 0.4 > 0.5. Cost: the worst block 10556 (10542), a
voice's state 2312 bytes (1280). To build it: uncomment the define, `mise run module:pack -- jrs/xfade --device dt2 -o FILE`,
comment it again. The file has the module's id, so it takes the main build's place.

## Onset maps (device-test build)

The stretch takes its sync points from a list of the sample's onsets when the sample's slot has one, and from its detectors when
it has none. A list is exact where the detectors guess: every hit of a break is taken on its frame (timing within 1 to 3 ms where
the detectors are 6 to 21 ms off), hats under a crash and the second hit of a flam are onsets, and a SPEED that jumps from step to
step no longer drops or repeats hits (model: 114 dropped and 165 doubled of about 9600 hit plays, with the list 4 and 0).

- The scan (`src/map_scan.c`; the model is `tests/xfade_map.py`): one pass over the PCM in 64-frame hops, integers only. A hard
  onset is a rise of the level, the first or the second difference against the last 8 hops and the last 43 ms; a soft one is
  the stretch's slow detector; the next period of a low note is told from a hit by comparing it with the frames one gap back.
  At most 256 onsets a sample; past them the stretch runs its detectors.
- Where it runs (`src/map.c`, the module's tick): the keys of the pool's slots are polled; a slot with a new sample is scanned by
  a job on the loader's worker, 4 KiB a step, the slot of the page and of the 16 tracks first, then the pool. A sample that
  sits in several slots is scanned once.
- The DSP (`src/dsp/xfade.s`, `_xfade_map`: the object's first bss, 68 KiB): a directory word a slot and a heap of lists, written
  by the ColdFire with `dk_dsp_data_write`, the list before its word. A voice reads its slot's word every block, so a list that
  arrives, changes or goes away takes effect at once, also under a playing note. All tracks and SAMP p-locks share a slot's list.
- With a list a head that reaches the next onset long before the grid waits for it in silence: a flam or a kick right after a hat
  keeps its second hit on the grid at slow speeds and in reverse, and the first hit's tail is cut instead.
- The cache: `data/jrs/xfade/map-XX.bin` in the digikit store, 64 buckets of at most 16 KiB, keyed by the sample's hash and
  size, most recently used first. A sample is scanned once; a bucket that does not read as one is scanned again.

It needs runtime 0.13.7 (`dk_sample_stock_key`, `dk_sample_stock_read`, `dk_dsp_data_write`). Checks: `tests/test_map_scan.py`
(the C scan against the model), `tests/test_map_cache.py`, the rig cases named "onset map" in `tests/rig/xfade.toml`, and
`tests/xmap.device.test.ts` on the emulator (the pool's scan, two tracks on one list, the next boot from the cache).

## SAMP

Knob D is the track's stock SAMP, as on the stock ONESHOT machine (manual 9.7, 9.7.1, 13.6.1): both canvas pages bind it with
`dk_page_bind_stock(page, DK_PAGE_STOCK_SAMPLE, 3)` (`src/stock_sample.h`, a device-test SDK addition), so the firmware's
`SourcePageView` runs its own flow: a turn of D opens the project's sample list and scrolls it, the track's TRIG previews the outlined
sample, YES selects, NO leaves, FUNC + YES goes to the +Drive (quick assign: preview, YES loads to the track and the pool). SAMP takes
p-locks and the LFO's Sample Slot like stock. The DSP's note-on reads the track's slot from the frame copy (knob 3, `& 0x3ff`) and plays
it from the stock DSP slot table (`src/dsp/stock_sample.inc`; core/dyndsp exports the table and its pool base). SAMP OFF is silent (it
falls back to the module pool's entry 0, which only the DSP rig fills). The module pool, list and picker of the upstream build are gone;
page 2 draws the stock slot's waveform from `dk_sample_stock_peaks` (a device-test import: core/sample-pool reads the file the slot's key
names in the background, `src/stock_view.c`; a zoom stretches that overview), with the markers and the playhead (the DSP stores it as a
Q24 fraction of the sample).

## PARA (device-test build)

With core/voice-pool's PARA on the track, a note over the track's voices joins one of them as a second note: `_xfade_note2` (the entry
the render offers with `DK_PARA_OFFER`, `sdk/dsp/contract/dk_para.inc`) runs `_xfade_render` once more on a second playhead of the voice,
with the note's pitch and the voice's parameter words (the same sample, PLAY, STRT, LEN, XFD loop and SPEED stretch), and adds it to the
voice's block before the filter. The voice's level follows the first note's velocity on the stock curve (40 dB over 1 to 127), so the
second note plays at 10^((v2 - v1) / 63) of it (at most 24 dB above). A new second note ramps in over a block; the one it replaces ramps out
in the same block (two playheads per voice), and the last block of a note ramps it out. A first note that ends (FWD, REV) keeps the voice
while its second note sounds. The voice state is three playheads (1280 bytes); a note-on clears only the first.

## Playhead and the upstream SDK

The page-2 playhead uses the track word, a local SDK addition (`dk_dsp_link_track_word`, `DK_TRACK_WORD_STORE`). It sits in its own
files: `src/playhead.c`, `src/playhead.h` and `src/dsp/playhead.inc`. For an SDK without it, drop `src/playhead.c` from module.toml,
delete `src/playhead.h` (pages.c and module.c test for it with `__has_include`) and empty `src/dsp/playhead.inc`: the module builds and
plays without a playhead.

## Checks

- `mise run module:check -- jrs/xfade`: conformance on the rig, the DSP cost (`[uses.dt2]`) and the device tests.
- `pnpm nx:pilot run jrs/xfade:test-dsp`: `tests/rig/xfade.toml`. SPEED 0 equals SHOT's loop table bit for bit; the crossfade and stretch
  cases match `tests/xfade_model.py` within 1e-6 (STRT turned both ways mid-note in FWD.L and REV.L with XFD 64, STRT 0 with XFD 64 and
  127, and the stretch at half, double and quarter speed, an octave up, in REV, REV.L and FWD.L: the tables are continuous, the largest
  step at most 1.5 times the steady sine's, which `rig_refs_gen.py` asserts; pitch kept within 5 to 10 cents, the length 1 / rate).
  The stretch on drums and a chord (`tests/stretch_metrics.py`: a break with hits at known frames, as a one-shot at SPEED +32 and -16
  and as a FWD.L and REV.L loop; a triad at +16): `rig_refs_gen.py` asserts on the tables that no hit is missed or doubled, each is
  within 2 ms of its time with its attack within 1 dB, the chord's envelope ripples no more than the sample's and the energy off its
  partials stays below -18 dB; every stretch case keeps its worst block under 10926 instructions (90 % of a voice's).
  Onsets the drum detector does not see (`rig_refs_gen.py` ONSETS, asserted on the model's cursors): a plucked line (each note after
  the first found, started within 2 ms), the break in REV at SPEED +16 and -16 (each hit's cut within 2 ms, once), the break on the
  right plane alone (the hits as on both, the left silent), the break at a quarter of its speed (each hit once, no splice of the head
  onto itself).
  Tables: `uv run python -m tools.devtools.rig_refs modules/machine/jrs/xfade`.
- The ends of the bar lengths (`tests/stretch-ends.device.test.ts`: 16 hits 125 ms apart, the tempo and LEN set so a bar length plays at exactly
  0.125x, 0.25x, 4x and 8x): every hit once, its attack within 0.01 dB of the first's, the largest sample step 1.07 times the sine's at its
  level (no click) at all four; the worst block with 16 stretching voices 294k (4x), 314k (8x), 322k (0.25x), 325k (0.125x) of 667k cycles,
  one voice the same as at the old ends. Timing without an onset map: the detector places a rise at its first loud point (4 frames apart, not
  the start of its 64-frame hop) and t starts as far before it as the grid is (whole frames, 64 samples at least): on the device every hit
  within 0.02 ms of the next at 0.125x, 0.25x and 4x, 8x within 0.6 ms (the detector reads 4 hops a block, as fast as the grid moves at
  8x); the model at 0.5x to 2x within 0.15 ms. With a map (the model, `tests/xfade_model.py` with `xfade_map`) every hit is within 0.33 ms at both ends.
- `pnpm nx:pilot run jrs/xfade:test-device`: the stretch on the track's voice and its cost (`tests/stretch.device.test.ts`: 8 hits at
  SPEED about +32 and -16, each once, within 2.5 ms and 2 dB; the DSP's block with 16 voices and 32 PARA notes that all stretch keeps
  10 %), the playhead on page 2 (`tests/playhead.device.test.ts`), and
  the stock SAMP (`tests/samp-list.device.test.ts`: the same keys on XFADE and on a stock ONESHOT track give the same screens and slot,
  quick assign, preview, a p-locked slot), page 2's waveform against ONESHOT's on the same slot (`tests/waveform.device.test.ts`) and
  pattern changes to another kit, DIRECT JUMP, STOP / PLAY and fast picks against a stock ONESHOT track (`tests/xfade-jump.device.test.ts`).
  Note starts (`tests/note-start.device.test.ts`, SPEED 0 and +8): a note after a knob turn is the same note, at the same place after
  its block, as one without (no early start, no doubled first block), and a live note (MIDI, the track key, a KEYBOARD key) is the
  sequencer trig's note: the same samples, level and place after its block (the other tracks muted: their step-1 trigs sound with PLAY). Onset maps
  while playing (`tests/xmap-play.device.test.ts`): a held note started before its slot is scanned (the hits stay on time across the switch to the list),
  32 PARA notes stretching from a mapped slot against the DSP block.
