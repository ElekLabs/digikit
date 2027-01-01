# 257. The dsp-link diagnostic words are audible on the Overbridge effect returns (DT2 and DN2)

DT2 OS 1.17 and DN2 OS 1.12, 2027-01-01: image bytes and the emulator with `dsp: 'sharc'` (reason: bytes that the DSP writes).
Nothing was sent to or heard on a unit. This is an independent check of finding `244-dn2-record-rows-go-to-usb` (branch
`lane/dn2-samples`). That claim holds, and it holds on the Digitakt II too.

**Result.** `core/dsp-link` writes its diagnostic words into bytes `+0x44` to `+0x4b` of the reply record's slot rows 1 to 16,
in every block. The firmware sends those bytes to the USB host as audio. In Overbridge mode three effect return channels carry a
buzz at the block rate (1.5 kHz) near full scale, with no note playing. Stock firmware gives digital silence there. This breaks
the rule that nothing of ours changes the firmware's sound. Fixed on 2027-01-01 (section "The fix"); a core flashed before that keeps
the buzz until it is flashed again.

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

Our bytes are only the least significant byte of channels 20 to 27 of a row (below -138 dBFS), declared once in `[dsp.reply]` of
`sdk/decl/dsp.toml`: the link's words (acknowledgement or stats page) and the 32 diagnostic words. `patchkit gen` writes the
layout for the DSP, the ColdFire reader, Rust and TypeScript. `core/dsp-link` sets the marker word of its slot block, and the
`machines` and `fx` services write their breadcrumbs in the layout of the core that runs: on an older core they write whole
words as before.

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

`runtime/platform/dsp-link/tests/dsp-stats.rig.test.ts`: "a block changes nothing of the record but our bytes and the playhead
word of the header", on both devices.

Open: a listen on a unit, and the items marked **[O]** above.
