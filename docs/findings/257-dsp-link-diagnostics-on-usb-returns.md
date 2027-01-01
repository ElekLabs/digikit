# 257. The dsp-link diagnostic words are audible on the Overbridge effect returns (DT2 and DN2)

DT2 OS 1.17 and DN2 OS 1.12, 2027-01-01: image bytes and the emulator with `dsp: 'sharc'` (reason: bytes that the DSP writes).
Nothing was sent to or heard on a unit. This is an independent check of finding `244-dn2-record-rows-go-to-usb` (branch
`lane/dn2-samples`). That claim holds, and it holds on the Digitakt II too.

**Result.** `core/dsp-link` writes its diagnostic words into bytes `+0x44` to `+0x4b` of the reply record's slot rows 1 to 16,
in every block. The firmware sends those bytes to the USB host as audio. In Overbridge mode three effect return channels carry a
buzz at the block rate (1.5 kHz) near full scale, with no note playing. Stock firmware gives digital silence there. This breaks
the rule that nothing of ours changes the firmware's sound. Fixed on 2027-01-01 (section "The fix"); a core flashed before that keeps
the buzz until it is flashed again.

**Blocker [C] 2027-01-01.** The header words of "The fix" below are not free on the Digitakt II: the stock sampler reads them.
An image with this fix breaks SAMPLING (section "The header words on the Digitakt II"). Do not flash or merge it. On the
Digitone II the main OS does not call those readers.

## The path on the ColdFire **[V]**

| step | DN2 1.12 | DT2 1.17 |
| --- | --- | --- |
| copy of the 2,748-byte record to RAM | call at `0x40025e9e` to `0x800053a4` | `pea` at `0x4002dd60`, to `0x8000488c` |
| first slot row in the copy | `0x800053c0` | `0x800048a8` |
| calls of the USB packet builder `0x40003118` | `0x40027998`, `0x40027a44` | `0x4002f158`, `0x4002f204` |

- The builder makes 1,012-byte packets: a `0x20`-byte header, then 7 samples of `0x8c` bytes. Each sample is `0x38` bytes of the
  ColdFire's 14 channels, then the **whole** row of `0x54` bytes (`0x40003270` to `0x40003284`). The same code is in both images.
  The packet goes to endpoint index 7 with a `0x3f4` descriptor (Overbridge EP3 IN, finding 42).
- The builder returns at once unless the IN stream runs, and writes zeros while the stream is starting.
- Modes (`0x40006c4a` returns the USB port). **Overbridge** (port 6): DN2 calls the builder only here (`0x400276a2`, `0x4002779a`).
  **USB AUDIO/MIDI** (port 5): the builder is not called; a stereo pair chosen in the USB settings is sent instead. The accessor
  (DN2 `0x400253d0`) reads rows only for channels 14 and up, and the settings code picks track pairs or the external input, so
  the damaged bytes are not sent **[D]**. That no setting value can name channels 34 to 39 is **[O]**. **USB MIDI**: no audio.
- On DT2 the branch for port 5 was read (`0x4002ee92`); a test for port 6 before the builder was not found. The stream only runs
  when the host opens it, so this changes nothing for the result **[D]**.

## The channels

- DSP packing, DN2 `0x1c26b2` to `0x1c26ec` **[V]**: 14 pairs, 32 samples, 24 bits a channel, three halfwords a pair. As the
  ColdFire sees a row, channel `c` is bytes `3c` to `3c + 2`, most significant first.
- DSP packing, DT2 `0x1c29a3` to `0x1c29dd` **[D]**: the same loop (14 pairs, 32 samples, the same three halfword stores, rows
  from `+0x1c`).
- Host channel = row channel + 15 (counting from 1, after the ColdFire's 14). One send at a time in the emulator, stock
  firmware, both devices **[D]**: row channels 20-21 are the **delay** return (host 35-36), 22-23 **reverb** (37-38), 24-25
  **chorus** (39-40). Rows 0-19 are tracks 7-16 and 26-27 the external input (finding 31, `0x400259fa`). The names that
  Overbridge shows were not checked **[O]**.

## The words **[V]**

`runtime/platform/dsp-link/src/dsp/dsp-link.inc`, from `_dl_nost`: 32 words, two in each of rows 1 to 16. No condition skips
them: idle, playing, with or without a transfer, with stats on or off. Words 0 (the constant `0x0020D1A6`), 1 (the block
count), 29 and 30 (record addresses) are always written. The others are written when `core/dsp-voice` or `core/fx` is in the
image. So `core/dsp-link` alone is enough: word 0 puts one sample of -3.1 dBFS into host channel 38 in every block. Only an
image without `core/dsp-link`, or a DSP that stopped, is clean.

The link also writes bytes 68 to 79 of **row 0** (host channels 37 to 41, so also the external input's left channel) while a
transfer is acknowledged or a stats page is sent. This was read, not measured **[D]**.

## Emulator measurement **[D]**

Stock image against the image with the `emulator` patch set. The same keys in both: FX page, DEL, REV and CHR turned to 127,
TRIG 1 held. The record copy was read with `mem.cf.peek` once a block. DT2 had the sample card of
`tools.emulator.gen_test_samples`.

No note, 300 blocks. Stock rows are all zero. Flashed rows differ **only** in bytes 68 to 75 of rows 1 to 16 (38 byte positions
were nonzero). The difference is therefore the whole flashed signal:

| host channel | what differs | DN2 peak / RMS | DT2 peak / RMS |
| --- | --- | --- | --- |
| 37 reverb L | low byte only, inaudible | -90 / -103 dBFS | -90 / -102 dBFS |
| 38 reverb R | all 24 bits | 0.0 / -12.9 dBFS | 0.0 / -14.3 dBFS |
| 39 chorus L | all 24 bits | -3.1 / -17.8 dBFS | -1.0 / -12.8 dBFS |
| 40 chorus R | most significant byte | -9.1 / -19.4 dBFS | -9.3 / -19.9 dBFS |
| 35, 36, 41, 42 | nothing | silent | silent |

Sends at 127, note held. In rows 0 and 17 to 31 the RMS of each return is the same in both images to 0.1 dB. In rows 1 to 16,
DN2 host channels 38 to 40 go from the effect's level (-29.5, -21.4, -21.4 dBFS) to -10.0, -14.3 and -16.3 dBFS.

A read once a block can land inside the firmware's copy, so that one read mixes two blocks. It shows as steps in a plot and does
not change these levels. Moving the read point by 22,000 instructions removes it.

## Since when **[V]** git history

- `92a0cef7ec`, 2026-10-18: first version, 14 words in rows 1 to 7, only with `core/dsp-voice`; later 17 and 24 words.
- `1702fcb742`, 2026-10-29: 32 words in rows 1 to 16, whatever else is in the image.
- The Patch page and the Workbench flash the `device` patch set, which has `core/dyndsp` and so `core/dsp-link` and
  `core/dsp-voice`. digikit has no releases, so every image built from these sets since 2026-10-18 is concerned **[D]** (the
  contents of each older set were not read one by one).

The Syntakt 1.42 has no `core/dsp-link` (its ports are DT2 and DN2), so these words are not there. Whether its own firmware
stream has a place that our code writes was not examined **[O]**.

## Check on a unit (five minutes)

Turn the monitors **down** first: the buzz can be at full scale.

1. Flashed unit, USB CONFIG set to Overbridge, computer with Overbridge or a DAW. Record the main output and the delay, reverb
   and chorus returns. Do not play anything. Record 10 seconds.
2. Expected: a steady high buzz (1.5 kHz and its harmonics) on **reverb right** and on **chorus left and right**. Reverb left,
   delay and main stay silent. Meters show about -13 to -20 dBFS RMS.
3. It is not noise: it is there with the sequencer stopped, it has one pitch, reverb left stays silent beside it, and it does
   not change with any send or return level. A hardware noise floor is far lower and hisses on both sides.
4. Control: the same recording on stock firmware shows digital silence.

## Earlier claims **[C]**

- Finding 31 said that no DSP code writes entries 11 and 12 of a row, and that the coupled emulator sees a cleared record. With
  the current engine the emulator shows the effect returns in those rows on both devices.
- The comment in `dsp-link.inc` calls these bytes unread by the ColdFire for DT2. The packet builder reads all of them.

## The fix

A row takes our words only while somebody asks. What is needed in every block lies in the header of the record, which is never
sent. **[C]** Not true for the Digitakt II, see the two sections below. One declaration, `[dsp.reply]` of `sdk/decl/dsp.toml`; `patchkit gen` writes it for the DSP, the ColdFire reader, Rust,
TypeScript and the Python tools.

| Ours | Where | When |
| --- | --- | --- |
| block count, last breadcrumb, acknowledgement or else fault counts and module step | header words +0x04, +0x0C, +0x10, +0x18 | every block |
| the playhead (as before; **[C]** a fault, see below) | header word +0x08 | every block |
| a page of the stats window | least significant byte of channels 20 to 27, rows 0 and 1 | while stats are on |
| the fault table (32 words) | the same bytes, rows 2 to 17 | in the reply of a block whose frame asks (`ask`) |

The ColdFire asks while a module's tick callback is set (the probe) and for 2 s after a guard counted a fault. A request is a
word in the frame, cleared as soon as nobody asks, so it ends by itself.

A low byte goes up to 255 steps of 24 bits: at most -90 dBFS peak, not -138. Measured idle with the table in every block (the
first form of this fix), both devices: channels 20 to 27 peak -90 dBFS, RMS -99 to -105 dBFS. Now those channels are stock's
digital silence unless asked, and `usb-rows` compares them byte for byte. While the table is asked for, that noise is there; for
the probe it is the developer's choice.

### The header words **[D]**

- Stock, emulator, 300 idle and 600 playing blocks, both devices: +0x04, +0x0C, +0x10 and +0x18 were always 0. (+0x00 is the
  cycle count, +0x14 holds the stock halfword at +0x16.)
- Main OS, static scan of both images for absolute references: of the copy's header only +0x16 is read. The frame driver has
  accessor functions for words of the DMA staging copy (DN2 `0x400cfba4` for +0x04, `0x400cfbb8` to `0x400cfbd8` for +0x0C to
  +0x14, `0x400cfc58` for +0x18); no call of them and no pointer to them was found, only `0x400cfbf4` (+0x16) is called. A call
  through a computed address is not excluded **[O]**.
- USB: the packet builder gets the rows' address, so no header byte is sent in any mode. The updater and the bootstrap hold no
  reference to the record. Test mode is part of the main OS and was scanned with it; none of these was run **[O]**.

## The header words on the Digitakt II **[D]**

This corrects the two "header words" points above that say no stock code reads them: they hold for DN2 1.12 only. **[C]**

Static, both images: every 16-bit position of the main OS was scanned for a branch, a PC-relative operand or an absolute
long that names an accessor of the DMA staging copy (DN2 `0x80001a20`, DT2 `0x80001000`). A computed call is not excluded.

| header bytes | DN2 accessor | DT2 accessor | DT2 callers |
| --- | --- | --- | --- |
| +0x04 | `0x400cfba4`, none | `0x400cd832` | 18 sites, `SamplerView` and its helpers (`0x400202ca` clamps to it) |
| +0x08 | `0x400cfbe0`, none | `0x400cd86e` | `0x40022c26`, `0x40022f88` |
| +0x0C to +0x12 | `0x400cfbb8` to `0x400cfbd0`, none | `0x400cd846` to `0x400cd85e` | `SamplerView::vfunc_4`, `0x40021e66` to `0x40021e90` |
| +0x14 | `0x400cfbd8`, none | `0x400cd866` | four sites |
| +0x16 | `0x400cfbf4`, one (`0x40070414`) | `0x400cd882` | `0x40075d28` |
| +0x18 | `0x400cfc58`, none | `0x400cd8e6` | `0x40030b3c` (`SampleManager`) |

Emulator, DT2, `dsp: 'sharc'`, SAMPLING then YES (record) and YES (stop), stock against the image of this fix:

- Stock: +0x04 counts the recorded samples (`0x37a0`, `0x6fe0`, then `0x7080` after the stop). The screen shows 00:28, 00:58.
- Fix: +0x04 holds the block count (the halves swapped, `0x1cb80000` and up), +0x10 holds `state` (`0xd1a70000`). The screen
  shows 9966:93 and 10581:33, and the recording is drawn wrong after the stop.

The playhead at +0x08 is a second fault, older than this fix: the next section.

The Digitakt II needs another place for the words of every block. Not decided.

## The playhead at +0x08 disturbs the sampler on `main` **[D]** 2027-01-01

On the Digitakt II, header word +0x08 is the stock play position of the preview in the recorder's trim screen. The link's block
tail writes it in **every** block, with 0 when no voice publishes, and stock's value is lost. Since `032d7bc9c4` (16 December
2026: the word) and `41c3029a49` (17 December: the selection generation). The Digitone II has no reader.

Emulator, `dsp: 'sharc'`, stock image against the image of `main` (base `4662fd5498`):

| state | +0x08 as the ColdFire reads it | trim screen preview (FUNC+YES) |
| --- | --- | --- |
| stock | the position, from 0 | the cursor moves |
| `main`, no SHOT, no wave page ever open | 0 | the cursor stays at the left edge |
| `main`, after one visit of a SHOT wave page | 0x2000 (generation 1) | the cursor stays at sample 8192 |
| the same, after a second visit | 0x4000 | stays at 16384 (read; one screen) |

Generation 3 (0x6000) was not run. The recorder itself is not disturbed: lengths are right, and a resample of track 1 gives a
preview that is bit-identical to stock's (134,400 samples), with the same trim screen. With a SHOT voice sounding while the
recorder is opened, the word carries bit 31, the slot and the frame for about 0.1 s after the key, until the page follower
(`services/machines/src/native_page/follow.rs`, one pass in 50 ms) clears the selection; then it holds the generation alone for
the whole recording. Stock's DSP writes the position at PC `0x1c3167` (the same store as the record position at +0x04).

No value that the ColdFire can send cures this in a flashed core: with no selection and generation 0 the tail still writes 0.

## The whole record: who writes and who reads it **[D]**

2,748 bytes; ColdFire offsets. "Copy" is the memcpy of the DMA staging copy (DT2 `0x80001000`, DN2 `0x80001a20`) into the
frame handler's copy (`0x8000488c`, `0x800053a4`) by the driver (`0x400cd420`, `0x400cf922`): it reads every byte, and is not
counted as a reader below.

Method: every 16-bit position of the main OS scanned for absolute references into both copies and for branches, calls and
pointers to each accessor; a read watch (`DIGI_READ_WATCH`) on both copies of each stock image over a tour (DT2: track pages,
sequencer, song, pattern, settings, record, trim, preview, save, assign, sample list, SLICE machine and its slice editor; DN2:
track pages, sequencer, song, pattern, settings); a DSP write watch on the header and trailer of both rings (changes only).

| bytes | DSP writer (DT2; DN2) | ColdFire reader, DT2 | ColdFire reader, DN2 |
| --- | --- | --- | --- |
| +0x00 | block cycles, `0x1c75ad`; `0x1c9e4b` | accessor `0x400cd806` (load), no caller found | `0x400cfb78`, none |
| +0x04 | record position, `0x1c3167`; none seen | `SamplerView` and helpers, 15 call sites | none |
| +0x08 | preview position, `0x1c3167`; none seen | `SamplerView` (`0x40022c26`, `0x40022f86`) | none |
| +0x0c to +0x13 | record peaks (seen in the record, writer not watched); none seen | `SamplerView::vfunc_4` | none |
| +0x14 | recorder state, `0x1c0e91`, `0x1c3167`; `0x1c0d9f` | `SamplerView` and helpers | none |
| +0x16 | with +0x14 | `0x40075d06`; copy read every block and **sent to USB** | `0x400703f2`; copy sent to USB |
| +0x18 | none seen | flag, `0x40030b3a` (`SampleManager`) | `0x400cfc58`, none |
| +0x1a, +0x1b | none seen (written with +0x18 if stock stores the word) | **none** | none |
| rows, +0x1c to +0xa9b | `0x1c291d` and the packing loop | USB packet builder (all bytes); pair accessor `0x4002d36c` | the same, `0x400253d0` |
| trailer, +0xa9c to +0xabb | `0xb88efd` (some words stay 0); none seen | meters and slice playhead (`SourcePageView`, `ManualSliceEditorView`); **all 32 bytes sent to USB** | none |

- **[C]** Header and trailer bytes do reach the USB host. The builder's third argument is an array of 32-bit words (DT2
  `0x40966798`, DN2 `0x4058f7f4`) that it appends to the packet headers. The frame handler copies +0x16 into it (both), and on
  DT2 the trailer, 16 bytes each block in turn (`0x4002f0e6`, `0x4002f10e`). "No header byte is sent in any mode" below is wrong.
- The read watch agrees: the only readers it saw besides the copy are the accessors of +0x04 to +0x14 and of the trailer, and
  the frame handler's reads of +0x16 and the trailer (DT2). On DN2 it saw the copy alone.
- Not proven: calls through computed addresses; the Overbridge and USB audio paths at run time (the emulator has no USB host,
  so no row was read by the builder or the pair accessor); test mode, the updater, the bootstrap, a firmware update; DSP writes
  that do not change a value; DSP readers of the record (none was looked for).

### The breadcrumb after a hang

The header's breadcrumb is the last site a service wrote: stage, voice and machine type, or with bit 31 an effect's stage, site
and row. The module step of the block is in the header too (not during a transfer). The context registers and the guard's words are
in the table, so after a hang they are there only if somebody was asking (a probe loaded).

### Old and new

| Core | Service files | The rows | Breadcrumbs |
| --- | --- | --- | --- |
| new | new | stock's unless asked | header |
| new | from before | stock's: the core gives the old writers a scratch area in DSP memory in place of the records | not seen |
| from before | new | buzz, as that core writes them | that core's whole words |
| from before | from before | buzz | that core's whole words |

The new services tell the cores apart by a word of the slot block, which a new core fills with the address of the header
targets in every block. The old writers of `main` were run once on the rig with the scratch area in their tables: no record
byte changed. An old service's breadcrumb is not carried into the header.

## Older cores, and silencing them from the card (not built)

The flashed DSP tail has no data switch and no slot after it, so a new system package or service cannot stop its writes. A way
that should work, not tried **[O]**: the system package loads at every boot, and its ColdFire code could hook the two calls of
the USB packet builder `0x40003118` and send a copy of the rows with channels 23 to 25 zeroed. The record itself stays, so
`dl_diag` and the other readers keep working. Cost: reverb right and both chorus returns silent in Overbridge (reverb left is
intact), about 1% of the ColdFire's time while Overbridge streams [an estimate], and two hooks on the USB audio path. Cores
without a system package, or which refuse today's package, would need a flash anyway. Owner's decision, 2027-01-01: not built;
users of an older core are to be told instead (follow-up: the install plan, `patchkit-module` `syspkg/install_plan.rs`, knows
the cores; `wb info`, the Firmware page and the update would say it).

## Test

- `dsp-link/tests/usb-rows`: on both devices, an image with nothing loaded gives stock's rows byte for byte, and with a note
  every channel keeps one level over the rows of a block.
- `dsp-link/tests/dsp-stats.rig.test.ts`: what a block changes, asked and not asked.
- `dsp-link/tests/dsp-crumb.rig.test.ts`: each service's breadcrumb writer on a new core and on an old one.
- `dsp-link/tests/test_dsplink.py`: when the ColdFire asks, and what `dl_diag` returns.

Open: a listen on a unit, and the items marked **[O]** above.
