# 252: Can a snapshot save and recall a track's knob values? (DT2 1.17, DN2 1.12, Syntakt 1.42)

Probe for the snapshot design (save the knob values of a track, recall them through the stock setter `cf.param.fn.set_value`, flags `(0, 0, 1)`, [238](238-set-value-without-page.md)). Emulator only, DSP mode `link`. Marks: **[V]** verified here, **[D]** measured or read once, **[O]** open. Nothing here is [V]. Syntakt: tracks 1 to 8 only; tracks 9 to 12 and the FX track were read in code only.

Method: a throw-away raw module (not committed) with a mailbox that the host writes; its `tick` (UI task) calls `object_of`, the reader (vtable 0x28) and `set_value`. Times are emulated instructions (132,000 = 1 ms), taken from write guards on two marker words. They are emulator times, not device times.

## 1. Knobs of a sound track **[D]**

A knob is one stored value: `(owner, mirror index)` of the stock parameter rows. Sample bank and sample slot are left out.

| Group | DT2 (ONESHOT) | DN2 (FM TONE) | Syntakt (track 1, BDMD) |
| --- | --- | --- | --- |
| source (machine) | 7 | 38 | 8 |
| filter type knobs | 3 | 3 | (in filter) |
| filter | 11 | 11 | 12 |
| amp | 10 | 10 | 13 |
| FX sends and track FX | 8 | 8 | (in amp) |
| LFO 1 to 3 (Syntakt 1, 2) | 24 | 24 | 16 |
| portamento | 2 | 2 | 2 |
| **total** | **65** | **96** | **51** |

- By machine type (static, from the tables): DT2 61 to 65; DN2 65 to 96 (machine rows 38, 25, 30, 8; FM TONE 96, FM DRUM 88); Syntakt 47 to 51.
- One of ours: the module's knobs replace the source group. `pluck` has 4 knobs, `shot` 5 (static count of `dk_module_parameters`), so a DT2 track with `pluck` is 55 + 3 + 4 = 62. Module knobs were not run here; [238](238-set-value-without-page.md) set `shot` and `test/sine` knobs.
- The design's limit of 85 parameters in one stored value is **too small for DN2** (FM TONE 96, FM DRUM 88).

## 2. What names a knob **[D]** (static, the MAIN images)

Rows of the sound owners only (machines, filter types, amp, filter, FX, LFO, portamento).

- **`(owner, long name)` is not unique.** LFO `Multiplier` is two rows on every device (maximum 5888 and 2816, one value). Sample Slot is two rows (excluded). Syntakt adds `Filter Type` (47) and `Mode` (45).
- **`(owner, mirror index)` names the stored value.** Rows that share it share one value: Balance/Pan, Slew/Start Phase, the two Multipliers, Syntakt Gain/Resonance. It is what the sound saves.
- A snapshot that stores one entry for each `(owner, mirror)` must pick one row. With the narrower Multiplier row a larger value is clamped: take the widest range.
- Machine and filter types reuse names (`TUNE`, `Frequency`, `LEV`) with their own scales. The owner is the machine or filter type, so the owner must be part of the key.
- Across versions (DT2 1.15C to 1.17, DN2 1.10E to 1.12): no sound row changed its code, mirror index, CC, NRPN, name or maximum. Syntakt has one version here **[O]**.
- CC and NRPN numbers are not names: many rows have none (-1), and rows share them.
- The filter type is one byte of the sound (DT2 `+0xa3`, DN2 `+0xdf`; [148](148-filter-machines.md)).

## 3. Read, set the same value, set other values and back **[D]**

On every sound track (DT2 and DN2 1 to 16, Syntakt 1 to 8), for every knob of section 1 plus the sample bank on DT2:

| | DT2 | DN2 | Syntakt |
| --- | --- | --- | --- |
| knobs run | 1056 | 1536 | 408 |
| sound record words changed by setting the read value | 0 | 0 | 0 |
| words that differ after other values and back (first 256 bytes of each record) | 0 | 0 | 0 |
| values that did not read back | 32 | 16 | 6 |

- The values that did not take: the DT2 sample bank (no bank to set) and an LFO `Destination` given 256 on an otherwise valid track (DT2, DN2, Syntakt); the setter's acceptance check refused it, and the stored value stayed.
- So a recall must compare or accept that a refused value leaves the knob as it was.

## 7. The project-only write **[D]** (DT2 only)

`settings_put(Project, Owner::module("digikit/snapshots"))`, called from a throw-away change of the runtime's `dk_settings_put` (not committed). Values of 1,000 bytes, the project service and the `fx` service with `test/dyn-fx-gain` on the card.

- A project that was never saved has no project to write to: the put is refused (`-98`, `E_SET_OFF`).
- With a saved project the put is `0`, the value reads back in project scope, and the device (card) record has no such key (`E_SET_NOKEY`).
- After a save the `.dkp` holds the owner and the 1,000 bytes. A second project keeps its own value; loading the first gives the first value again.
- Full: 13 values of 1,000 bytes and one of 500 fit, then `E_SET_FULL` (`-67`); the file is 13,999 bytes. This is with a small effect; an effect with more data keeps a larger reserve.
- On that full project an effect knob was set, saved and loaded back with its value: the effects' data still saves.
- Not run on DN2 and Syntakt **[O]**.

## 8. The setter's clamp on the Syntakt's analog tracks **[D]** (read only, not run)

- `set_value` (Syntakt `0x40012b6e`) reads the range with `FUN_400a6340(code)`: the minimum, maximum and default of the code's row (table stride 0x34). The track is **not** an argument, so an analog track is limited by the row of the code, as a digital track is.
- It then asks vtable slot 0x24 (`0x40014ad8`), which refuses a value only for codes of two value classes (bits 16 and 17 of the class word: a list check), and writes through slot 0x78 (`0x40013304`): mirror index of the code, refused silently above 0x46, `sound + 0x14 + 2 * index`. Nothing there reads which track it is.
- So a caller must pick the codes of the track's own groups. The Filter and Amp rows of owners 53 and 54 differ from the digital owners 47 and 45 (54 has `DRIVE`); that they are the analog tracks' rows is an inference **[O]**. With a digital code on an analog track the digital range would apply.
- A knob turn does not call `set_value` for a sound knob: the encoder step goes through `ParameterSet` vfunc 11 and then a clamp against the same row range ([149](149-lfo-waveforms.md)). Whether the page adds a limit of its own for an analog track was not read **[O]**.

## 4. Time of a recall while a pattern plays **[D]**

All 16 trigs on every sound track, sequencer running, the calls made by the module's `tick`. A "call" is `object_of` plus `set_value`, the value changed each time. Emulated time.

| Calls, one UI pass | DT2 | DN2 | Syntakt |
| --- | --- | --- | --- |
| 60 (Syntakt 49, one track) | 3.4 ms | 4.0 ms | 2.0 ms |
| one track, all knobs (DT2 62, DN2 93) | 3.4 ms | 6.5 ms | (49) |
| 60 knobs x 16 tracks = 960 (Syntakt 49 x 8 = 392) | 53 ms | 62 ms | 19 ms |
| all knobs x 16 tracks (DT2 992, DN2 1488) | 54 ms | 98 ms | (392) |
| per call | 55 µs | 65 µs | 40 to 48 µs |
| the same 960 or 392, one track for each UI pass | 16 passes, 273 ms | 16 passes, 256 ms | 9 passes, 183 ms |

- **Sequencer steps.** DT2 and DN2: step intervals in every run are the baseline's (124.66 to 125.34 ms). Syntakt: baseline 159.2 to 160.2 ms; with 392 calls in one pass some steps were late, up to 6.7 ms (166.9 ms); with 49 calls none (161.3 ms maximum in 40 rounds). The cause is not isolated **[O]**.
- **Audio blocks** keep running during the pass (the block clock advances 1500 a second: 79 blocks in 53 ms). The frame for the DSP is built in the audio interrupt, so one UI pass is **not** one instant for the sound: a 53 ms recall spans about 80 blocks, and a trig inside it can play a mixture.
- The UI task does nothing else during the pass: no redraw and no key handling for its length.
- Spread over passes, one track is one pass of about 3 to 4 ms; a UI pass comes about every 17 ms, so 16 tracks take a quarter of a second and are heard track by track.

## 5. Heard at once, or at the next trig **[D]** (DN2 only, PCM)

DN2 1.12, DSP mode `sharc`, track 1 (FM TONE): a trig key held, the value set 0.4 s into the note, then the key released and struck again. PCM level and brightness of the held note and of the second note, against runs with no set.

| Knob set during the note | Held note | Next note |
| --- | --- | --- |
| source: `RTOC` (ratio C) | changes at once | changed |
| filter: `FREQ` | at once | changed |
| filter: `BASE` | at once | changed |
| amp: `VOL` | at once | changed |
| track FX: `OVER` (overdrive) | at once | changed |
| amp envelope: `ATK` | no change | changed |

- `HARM`, `MIX`, `ALGO`, `RESO` and `FDBK` set on this default sound gave no measurable difference in either note, so they say nothing.
- Envelope times act at the next trig. Sends, LFO, portamento and envelope shapes of the filter were not measured **[O]**. DT2 and Syntakt were not measured **[O]** (the Syntakt's peer voice takes its frame at the next trig for AMP and FLTR, [197](197-syntakt-peer-voice-pre-amp.md)).
- So a recall during a sounding note is heard in that note, and a one-pass recall is heard as the values arrive (section 4).

## 6. A pattern change during a recall **[D]** (DT2 only)

A01 playing, A02 queued (PTN + TRIG 2), track 1, 62 knobs. A01 holds marker values, A02 the defaults, the recall writes a third set. The working kit of a pattern is its own buffer: the sound record moves (here `0x426532ec` to `0x42658860`), and `object_of` finds the current one at each call. Without a recall the change arrived 1.6 s after the queue.

| Recall | Result |
| --- | --- |
| one UI pass, stretched by a delay loop to 7 s across the pattern end | all 62 values in A01; the working kit changed only after the pass |
| one value for each UI pass, across the change | **split**: the first 22 values in A01, the other 40 in A02 |

- A recall in one UI pass cannot be split by a queued pattern change: the kit follows only after the pass. Whether the sequencer had already started A02 during the long pass was not measured **[O]**.
- A recall spread over passes can be split. The values go to whatever kit is current at each call, with no error. A spread recall has to remember the kit (or the record) it started on and stop, or finish on that kit, when it moves.
- A kit load from the menu is UI work, so it cannot land inside one pass; not run **[O]**. A MIDI program change was not run **[O]**. DN2 and Syntakt were not run **[O]**.

## 9. What the snapshot design has to change **[D]**

- A track needs up to 96 values on DN2, not about 60. The limit of 85 per stored value fails for FM TONE and FM DRUM: use smaller entries (`(owner, mirror)` instead of an 8 byte name) or two values a slot.
- Name a stock knob by `(owner, mirror index)`; `(owner, long name)` is not unique.
- A recall is safe from a queued pattern change only when it is one UI pass. Spread over passes it needs a check that the kit is still the same.
- One pass is not one instant for the sound, and on the Syntakt some sequencer steps were late with all 8 tracks.
- Saving needs a saved project: the page has to say so.
