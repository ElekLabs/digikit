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
