# Page words: values of a machine's page for its DSP code, and a read of a pool sample

Status: proposal for upstream. Section 2 is built in the device-test build (branch `jrs/device-test`, runtime 0.13.5) as a core/dsp-link
service: 2.1 to 2.3 describe what is built; 2.4 keeps the first design (a record kind per module) as the alternative. Section 3 is not started.
Written against origin/main `33d09f38` (runtime 0.13.0, DT2 1.17). It comes from `jrs/wave`
(`modules/machine/jrs/wave` there), which ships without the parts that need it. WAVE is on hold and not in the device-test build; the page
words and the LFO destinations stay in its runtime (0.13.5). Marks follow [AGENTS.md](../../AGENTS.md): **[D]** read once in
the source or measured in one run, **[O]** open.

## 1. Problem

A machine gets its values into its DSP code only as parameter words, and a device gives it few: six on the Digitakt II
(`[modules.knobs] param_slots`, `devices/digitakt-ii.toml`) **[D]**. A canvas page can bind any number of page-local controls
(`dk_page_bind_local`), but their values stay in the ColdFire: no import writes a word of a module's DSP data, and `dk_param_set` reaches
only the declared words, in the flow of a click **[D]**.

WAVE needs both kinds. Its six words are the modulation targets (POS A, POS B, BLND, WARP, DET, TBL). What is left over is set once per
sound and never p-locked, and has no way to the DSP:

- an envelope of its own: ATK, DEC, SUS, REL, AMT and a destination (POS A, POS B, BLND, WARP);
- the entry of table B (today TBL picks a pair, table A in entry 2n and table B in entry 2n + 1).

Any machine with more settings than the device has knobs has the same gap (an oscillator's wave select, a filter type, a voice mode).

The second gap is on the way in: a module cannot read the PCM of a pool sample in the ColdFire. WAVE converts a sample into a wavetable
with `dk_sample_pool_peaks_window`, asking for as many columns as frames (128 at most): a column of one frame is {min(0, v), max(0, v)},
so its sum is the sample **[D]**. That is exact for mono only, and a 64-frame table is 1024 to 2048 round trips through the loader worker
(seconds). It also takes the module's one window, so its page cannot draw the sample meanwhile.

## 2. Page words

### 2.1 The write (ColdFire): an import of core/dsp-link

```c
/* <dk/gen/imports.h>, service dsp_link, since runtime 0.13.5, context any; without core/dsp-link DK_E_MISSING (the module goes on without). */
int32_t dk_dsp_link_page_word_set(dk_dsp_link *dl, uint32_t track, uint32_t index, int32_t value); /* 0, or DK_E_RANGE (track > 15, index > 7) */
```

- 8 words per track (`DK_PAGE_WORDS`), no clamp and no unit: a page word is the module's own 32-bit value (a float's bits, an index, a
  rate looked up in the ColdFire so the DSP does not call `exp2` for a setting).
- The module keeps its own copy for drawing (WAVE keeps them per track in its settings, `src/wave_env.c`), so no `get` import.
- Not a modulation target and not p-lockable: that is what parameter words are for.

### 2.2 The way to the DSP and the DSP side **[D]**

`dk_dsp_link_page_word_set` keeps the 16 x 8 words in core/dsp-link's ColdFire state and marks the track. While no transfer runs (no
module load, no row write), `dl_tick` puts one marked track's eight words into the frame tail as a chunk of its own: w0 = 0xD15E | track << 16,
the eight words, the check of a transfer chunk (s1 ^ s2); each change goes out three times, one track a block (round robin). The DSP's block
tail (`src/dsp/dsp-link.inc`) copies a chunk whose check holds into `_dk_page_word + 32 track` and leaves the acknowledgement alone (the
chunk needs none: the frame is sent every block and the three sends cover a bad check). A block without a chunk costs one compare.

```asm
#include "dsp/contract/dk_page_word.inc"   // .EXTERN _dk_page_word: 16 tracks x 8 words, exported by core/dyndsp; zero at the boot
```

The machine reads its track's words through `dk_voice_in.track`: `_dk_page_word + 32 * track` (bytes). A word is one aligned store on the
DSP: the render of the next block reads the old or the new value, never a torn one; a module that needs several words to change together
writes a generation word last and latches on it. With core/voice-pool a note on another track's slot gets its own track in `dk_voice_in.track`
(docs/plans/voice-pool.md 7b), so the words follow the note. The SHARC rig has a `page_words = { index = value }` key on a step (the case's
track). Fixture `test/page-word` (assembly: the import resolves against each device's dyndsp table; rig: the words reach the render).

Why not the first design (2.4) here: it needs a new DSP section record kind, a pack and a load change and a service queue for one feature,
and its writes share the one-at-a-time table queue of the samples service (a pool publish delays a knob turn). The chunk is a few lines in
the one module that owns the tail and reaches the DSP within one to three blocks.

Upstream trade-off **[O]**: the table is shared by track, not owned by the module, so two machines on one track over time see each other's
words until they write them (a machine writes all of its words at load and at its first note on a track); a page word of a track whose machine
changes keeps its last value. The 2.4 form scopes the words to the module and is the one to propose if that matters more than the size.

### 2.4 Alternative: the words as a run of the module's DSP data

```c
void dk_machine_page_words(dk_machine *m, uint32_t count, const int32_t *defaults);   /* in init, after the pages */
int32_t dk_page_word_set(uint32_t track, uint32_t index, int32_t value);               /* UI task */
int32_t dk_page_word_get(uint32_t track, uint32_t index);
```

The words are `.PKDATA _<id>_page_words` of the module (16 tracks x 16 words); `module.toml` names the symbol, `patchkit pack` writes a record
of a new kind (3: byte offset, words per track) into the DSP section, and the machines service writes a track's words with the queue that
carries the pool records to L2 (`services/samples/src/writes.rs`, `next_write`). `dk_page_frame` grows by the words. Cost: nothing in the DSP
when no machine declares page words; one queued write per changed word.

### 2.3 Persistence **[O]**

The words belong to the sound: they should travel with the kit and the project, as the parameter words do. Two ways:

- the project service keeps them per track in the settings overlay (`<module>/pw.<track>`, 64 bytes), restored when the track's machine
  is set: no firmware record changes, but a sound that is copied to another track or saved as a preset loses them;
- they ride in unused bytes of the machine row (the Digitakt II row holds ten engine slots and a page shows eight,
  [finding 100](../findings/100-module-limits.md)): two words only.

The first is the plan; the second is noted because it would follow copy and paste.

## 3. `dk_sample_pool_read`

```c
/* Copies frames [first, first + frames) of a READY entry into `out` as PCM16, `channels` interleaved (1: a mono mix of a stereo
   entry, 2: both planes; a mono entry gives the same sample twice). The runtime reads in the background, as the peak window does:
   returns `frames` when `out` is filled, 0 while it reads (call again with the same arguments), or a negative error (a stale token).
   frames is at most DK_SAMPLE_READ_MAX (4096). One read per module at a time, apart from its peak window. UI task only. */
int32_t dk_sample_pool_read(dk_sample_pool *p, uint32_t index, uint32_t token, uint32_t first, uint32_t frames, uint32_t channels,
                            int16_t *out, uint32_t capacity);
```

The Digitakt II adapter already has the read: `dkpool_window_step` reads the source in 4 KiB pieces on the loader worker and reduces
them to columns (`runtime/platform/sample-pool/src/cf/dt2/pool.c`, `read_peaks`) **[D]**. The read call skips the reduction.

## 4. What WAVE does with them

- The envelope: ATK, DEC, SUS, REL, AMT and DEST as page words; the DSP runs it once a block (the gate is `dk_voice_in.gate`) and adds
  AMT times its level to the destination's target before the ramps, so it glides like any other move. Branch `jrs/wave-env` has both
  sides and lacks only the write; the device-test build has the write (2.1) and the DSP reads `_dk_page_word`.
- Table B becomes its own page word (the entry of table B, any of the 16), and TBL the entry of table A.
- CONVERT reads 4096 frames a call: a 64-frame table in 32 to 64 reads, exact for stereo.

## 5. Found on the way: a machine takes two canvas pages **[D]**

A third canvas page (`dk_machine_add_page` four times: the knob page and three canvas pages) makes the load of the module fail with
`E_FORMAT` on the DT2 1.17 emulator, with 31 builder records or fewer; docs/MODULE-AUTHORING.md names a limit of 8 pages. The envelope
therefore shares page 2 on `jrs/wave-env`. Either the limit or the status is wrong.

## 6. Found on the way: the base of a mono pool entry **[D]**

Not an SDK gap, a defect to report with this plan. On the DT2 1.17 emulator the record of a mono pool entry has `base_l` 1024 bytes past
the first PCM sample: the stock block holds the file as it is (the 64-byte header, byte-swapped in pairs like the PCM, then the PCM),
and `sp_geometry` (`runtime/platform/sample-pool/src/cf/pool_core.h`) gives `pool_base + block + 64`, which lands 1088 bytes past the
header. Read from the DSP's memory for a 32,768-frame mono file: the words at `base - 1088` are the header (48000, the 0x7f of byte 0x14,
the PCM byte count), the samples from `base - 1024` are the file's first 512, and the file's last sample is at `base + 65536 - 1026`,
followed by five guard samples. A sample player starts 10.7 ms late; `jrs/wave` looks for the header at note-on and moves its table
start (`_wave_shape`, `modules/machine/jrs/wave/src/dsp/wave.s`). The stereo case was not measured.

