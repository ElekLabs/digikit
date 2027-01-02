# 257. The dsp-link diagnostic words are audible on the Overbridge effect returns (DT2 and DN2)

DT2 OS 1.17 and DN2 OS 1.12, 2027-01-01: image bytes and the emulator with `dsp: 'sharc'` (reason: bytes that the DSP writes).
Nothing was sent to or heard on a unit. This is an independent check of finding `244-dn2-record-rows-go-to-usb` (branch
`lane/dn2-samples`). That claim holds, and it holds on the Digitakt II too.

**Result.** On `main`, `core/dsp-link` writes its diagnostic words into bytes `+0x44` to `+0x4b` of the reply record's slot rows 1
to 16, in every block. The firmware sends those bytes to the USB host as audio: in Overbridge mode three effect return channels
carry a buzz at the block rate (1.5 kHz) near full scale, with no note playing. Stock gives digital silence there. A second fault
on `main`: on the Digitakt II it overwrites the stock sampler's preview position (section "The playhead"). Both are fixed by
"The fix" below; a core flashed before keeps them until it is flashed again.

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

The stock firmware reads or sends to USB every byte of the reply record but two, `+0x1a` and `+0x1b`, on both devices (the map
below). Only those two are written in every block (ColdFire byte `+0x1a` the block and fault count, `+0x1b` who runs now; the DSP
addresses the same two bytes the other way round). One declaration, `[dsp.reply]` of `sdk/decl/dsp.toml`; `patchkit gen` writes
it for the DSP, the ColdFire reader, Rust, TypeScript and the Python tools.

| Ours | Where | When |
| --- | --- | --- |
| who runs now: 1 + the machine registry row, 17 + 2 x effect row + route, else 0 | byte `+0x1b`, both records | the services write it at a module call and 0 on return |
| block count (4 bits) and the guards' fault count (4 bits, wraps) | byte `+0x1a` | every block, the block tail |
| the playhead | header word `+0x08`, stock's | while a track is selected, and 0 in the two blocks after |
| acknowledgement of a transfer | least significant byte of channels 20 to 27 of the rows | while a transfer is active |
| a page of the stats window | the same bytes | while stats are on |
| the fault table (32 words), with the full breadcrumbs and the module step | the same bytes | in the reply of a block whose frame asks |

- The ColdFire rebuilds the 32-bit block count from the 4 bits, so the stop watch reads it as before (`src/cf/beat.c`).
- It asks for the table while a module's tick callback is set and for 2 s after the fault count changed, counted on the frames
  that ask (`ask.c`). The count is four bits that wrap. The ColdFire looks in every frame, so 16 faults (or a multiple) between
  two looks, which read as none, need more guards faulting inside one block than a block has calls in practice, or a ColdFire
  that missed 16 blocks; the next fault is seen. A word of a table that has not come is "not known" in the log, the crash record and `dklog`, never 0
  (`table.c`, `DK_REPLY_UNKNOWN`).
- After a DSP hang the who byte names the module, with no request. The stage, the voice and the module step are there only if
  somebody was asking.
- A low byte goes up to 255 steps of 24 bits: at most -90 dBFS peak. While nobody asks, the rows are stock's.
- **[D]** "While a track is selected" is longer than "while the wave page shows". The selection ends when the recorder opens
  (within about 0.1 s) and when another track's page is drawn. It does **not** end on another parameter page of the same track
  (AMP, FLTR): the follower (`services/machines/src/native_page/follow.rs`) still finds the same top view. No stock code reads
  the word there. Open: a follower that also ends on a page change (a card service, no flash).
- **[D]** The trim screen reads stock's word all the same, also when the recorder is opened from the wave page or from another
  page of the track while a SHOT voice sounds and publishes (`wave-trim-preview`). Stock keeps where its last preview ended and
  writes it into `+0x08` again on the next trim screen (0 before any preview), so our word does not stay there.
- The playhead answer is read only after the DSP has taken the selection (`Link::playhead_applied`): until then the word is
  stock's. With nothing selected, any applied answer releases the selection's generations (`Selection::observe`).

### Old and new

| Core | Service files | The record | Who or breadcrumb |
| --- | --- | --- | --- |
| new | new | the two bytes | the who byte |
| new | from before | the two bytes: the core leaves the old writers' record pointers 0, and they write nothing | who is 0: not known |
| from before | new | as that core writes it (buzz, playhead) | that core's whole words |
| from before | from before | the same | that core's whole words |

The new services tell the cores apart by a word of the slot block, which a new core fills with the address of the two who bytes.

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
| +0x04 | record position, `0x1c3167`; none seen | `SamplerView` and helpers, 18 call sites **[C]** | none |
| +0x08 | preview position, `0x1c3167`; none seen | `SamplerView` (`0x40022c26`, `0x40022f86`) | none |
| +0x0c to +0x13 | record peaks (seen in the record, writer not watched); none seen | `SamplerView::vfunc_4` | none |
| +0x14 | recorder state, `0x1c0e91`, `0x1c3167`; `0x1c0d9f` | `SamplerView` and helpers | none |
| +0x16 | with +0x14 | `0x40075d06`; copy read every block and **sent to USB** | `0x400703f2`; copy sent to USB |
| +0x18 | with +0x16, `0x1c324b` (DT2) **[C]**; none seen (DN2) | flag, as a word (`tst.w` `0x400cd8e6`, called from `0x40030b3c`) | `0x400cfc58`, none |
| +0x1a, +0x1b | none seen | **none** | none |
| rows, +0x1c to +0xa9b | `0x1c291d` and the packing loop | USB packet builder (all bytes); pair accessor `0x4002d36c` | the same, `0x400253d0` |
| trailer, +0xa9c to +0xabb | `0xb88efd` (some words stay 0); none seen | meters and slice playhead (`SourcePageView`, `ManualSliceEditorView`); **all 32 bytes sent to USB** | none |

- **[C]** `+0x18` has a DSP writer on the DT2 **[D]** (read in the SHARC database, once): at `0x1c3208` `I5 = I3 + 0x16`, and
  `0x1c324b` stores 32 bits there, the byte at `0x2528e8` in the upper half, so stock writes up to `+0x19`, directly beside our
  bytes. The write watch saw no change there. Our stores are byte stores at `+0x1a` and `+0x1b`, disjoint from it, so the order
  of the two writers does not matter (the rig tests check that a block and a module call change no other header byte).
- **[C]** An earlier form counted 15 call sites of the `+0x04` accessor (`0x400cd832`): there are 18, in 9 functions.
- **[C]** Header and trailer bytes do reach the USB host. The builder's third argument is an array of 32-bit words (DT2
  `0x40966798`, DN2 `0x4058f7f4`) that it appends to the packet headers. The frame handler copies +0x16 into it (both), and on
  DT2 the trailer, 16 bytes each block in turn (`0x4002f0e6`, `0x4002f10e`). An earlier form of this finding said that no header byte is sent.
- The read watch agrees: the only readers it saw besides the copy are the accessors of +0x04 to +0x14 and of the trailer, and
  the frame handler's reads of +0x16 and the trailer (DT2). On DN2 it saw the copy alone.
- Not proven: calls through computed addresses; the Overbridge and USB audio paths at run time (the emulator has no USB host,
  so no row was read by the builder or the pair accessor); test mode, the updater, the bootstrap, a firmware update; DSP writes
  that do not change a value; DSP readers of the record (none was looked for).

### Proof that +0x1a and +0x1b are free **[V]** static part, **[D]** the emulator runs, 2027-01-01

Probe images: stock with `core/dsp-link` alone, its block tail replaced by two byte stores into `+0x1a` and `+0x1b` of a
counter that changes every bit (not committed). Each was run beside the stock image, both booted cold, `dsp: 'sharc'`, same
keys; the screens were compared as images.

- DT2 1.17: boot, track pages, sequencer play, song, pattern, settings, recorder, record (TRK 1), trim, preview, save, assign,
  SLICE machine and its slice editor, project save, USB CONFIG in all three modes. Every screen equal, except the recorder's
  running time once (1:48 against 1:47) and the preview cursor (1 pixel): the note lands one block apart. The preview audio of
  the recording is equal sample for sample between trigger edges, and 64 samples (one block) apart across them.
- DN2 1.12: boot, track pages, sequencer play, song, pattern, settings, project save, the three USB modes. Every screen equal.
- The rows were equal and zero when idle in each USB mode. The words that the USB packet builder appends to its headers
  (`0x40966798`, `0x4058f7f4`) differed only in meter bytes the ColdFire makes itself and in the block parity flag.
- Not in the emulator: USB packets themselves (no host, the builder does not run), the updater and the bootstrap. Static for
  those and for test mode: no absolute address of `+0x1a` or `+0x1b` of either copy (DT2 `0x8000101a`, `0x800048a6`; DN2
  `0x80001a3a`, `0x800053be`) is in any section of either image; the accessor beside them reads only `+0x18` (DT2 `0x400cd8e6`,
  DN2 `0x400cfc58`).
- A second, independent check against the image bytes (2027-01-02) did not refute the place **[V]**: on DT2 1.17 and DN2 1.12 no
  stock read covers `+0x1a` or `+0x1b`, apart from the copy of the whole record (`0x400cd420`, `0x400cf922`). Its bases were
  the DMA buffer (`0x80001000`, `0x80001a20`) and one copy (`0x8000488c`, `0x800053a4`); the USB builder gets the rows from
  `+0x1c` on; `+0x18` is read as a word only, with no long read there. What no static check sees: computed or stored pointers
  into the record, and a dump or checksum of the SRAM.
- The DT2 UPDATER holds the bytes `80 00 10 00` twice (file offsets `0x5d27`, `0x5f03`), at odd offsets, so they are no operand
  of an instruction, and a scan finds no reference. It is loaded at `0x80000400` to `0x80008400`, over the DMA buffer and the
  copy, so no reply record is there while it runs **[D]**.
- **[O]** On silicon: that a byte the DSP stores into the record is what the DMA sends when the core has stopped (the emulator
  has no cache model).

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

- `dsp-link/tests/reply-record`: on both devices, with nothing of ours asked for, every byte of the record but `+0x1a`, `+0x1b` and
  word 0 (the DSP's block time) is stock's, idle and with a note. With a note two runs cannot be compared sample for sample, so
  there: the header but `+0x16` (a level that the DSP measures), each channel's level over all rows, the least significant byte of
  every sample of every row (no constant or counter unless stock's is the same one: a word of ours would be), and the trailer only
  in the bytes that stock holds at zero (the rest are meters). With a fixture machine on a track and a fixture effect loaded, the
  header and the rows are stock's at rest, byte for byte but `+0x16`. On the Digitakt II the trim screen's preview cursor is
  stock's.
- `digikit/shot` `wave-playhead`: the line follows the voice, and the word is stock's again after another track's page.
  `wave-trim-preview` (DT2): the trim screen after the wave page, with a voice sounding, and after another parameter page of the
  track. Its reference is the preview of the same image before any wave page was drawn, which `reply-record` holds to stock's.
- `dsp-link/tests/dsp-stats.rig.test.ts`: what a block changes, for each of the cases of the table above.
- `dsp-link/tests/dsp-crumb.rig.test.ts`: each service's writer on a new core and on an old one.
- `dsp-link/tests/reply-state.hostc.test.ts` and `test_dsplink.py`: the ColdFire owners and `dl_diag`.

Open: a listen on a unit, and the items marked **[O]** above.
