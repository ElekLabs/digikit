# The LFO destination mask of a parameter row (T1 word +0x24)

Digitakt II OS 1.17 and Digitone II OS 1.12. Marks follow [AGENTS.md](../../AGENTS.md): **[D]** read once in the image bytes or measured
in one run, **[O]** open, **[C]** corrects an earlier claim. Addresses are ColdFire addresses of the main image (file offset = address -
0x40000400).

**[C]** [Finding 02](02-machines-and-parameters.md) lists word `+0x24` of a parameter table (T1) row as "unknown, used as a bitmask
elsewhere". It is the row's modulation mask: which LFO may name the parameter as its DEST, and, on the three DEST rows themselves, which
LFO the row belongs to.

## 1. The word **[D]**

T1 has 60-byte rows, one per parameter code. The accessor returns word `+0x24` of row `id` (row 0 for an id past the end):

| | accessor | rows | T1 |
| --- | --- | --- | --- |
| DT2 1.17 | `0x400da688` | 0x113 | `0x4020f59c` |
| DN2 1.12 | `0x400dc472` | 0x141 | `0x401f83a4` |

DT2 bytes at `0x400da688`: `202f0004 0c8000000113 55c1 41f94020f59c 7301 c081 2200 e589 ed88 9081 20300824 4e75` (`cmpi.l #0x113`,
`lea T1`, index times 60, `move.l (0x24,A0,D0),D0`). The DN2 function is the same bytes with its own row count and table.

Values of the word over all rows (the same classes on both devices):

| value | DT2 rows | DN2 rows | which |
| --- | --- | --- | --- |
| `0x1e00` | 150 | 190 | the sound parameters an LFO may move (TUNE, PLAY, STRT, the filter, the amp, ...) |
| `0xe00` | 8 | 8 | the parameters of LFO 1 (`0x4b` Speed ...) |
| `0x600` | 8 | 8 | the parameters of LFO 2 (`0x55` ...) |
| `0x200` | 8 | 8 | the parameters of LFO 3 (`0x5f` ...) |
| `0x40000`, `0x20000`, `0x10000` | 1 each | 1 each | the DEST rows: `0x4e` LFO1 DEST, `0x58` LFO2 DEST, `0x62` LFO3 DEST |
| 0 | 98 | 104 | no destination (trig parameters, Machine Type, Sample Slot `0xcd`, ...) |

## 2. The test **[D]**

`SoundParameterSet::vfunc_8` (DT2 `0x4003df1c`; the FX and MIDI parameter sets have the same code at `0x4003e13e` and `0x4003e33c`) handles
a turn of a DEST parameter (codes `0x4e`, `0x58`, `0x62`). It reads the DEST row's own word `+0x24` and picks the mask the list is built
with: bit 18 gives `0x1e00`, bit 17 `0xe00`, bit 16 `0x600` (`btst #0x12 / #0x11 / #0x10` at `0x4003df5e`, `0x4003df68`, `0x4003df72`).
The same three tests are inline at `0x4006c9a2` and the MOD page's list view compares its mask with the three values to pick its title
(`GroupedModDestListView::vfunc_4`, `0x401051ec`: "MOD1" at `0x40242bf7`, "MOD3" at `0x40242c01`).

The list builder `0x4003d9a2` (10 call sites: the parameter sets, the DEST validator `0x400c8f10`, `ModDestListView`'s constructor at
`0x40104cee`) walks the 0x47 entries of the parameter set and keeps a parameter when

```text
(mask & ~T1[id].word_0x24) == 0        jsr (A2) ; not.l D0 ; and.l (0x38,SP),D0 ; bne skip     (0x4003da24: 4e92 4680 c0af0038 ... 66)
```

So LFO 1 (mask `0x1e00`) lists only the `0x1e00` rows; LFO 2 (`0xe00`) also the parameters of LFO 1; LFO 3 (`0x600`) also those of LFO 2;
nothing lists the parameters of LFO 3. The stored DEST value is the mirror index of the chosen row; the validator builds the same list
and looks the stored row up in it. A DEST set by MIDI CC is stored without the list **[D]** (emulator), so a CC is no proof
of the mask.

## 3. Module parameter rows

core/rows makes a module parameter's row from a template row and the device's recipe (`devices/*.toml` `[rows]`). The template is the
stock row of the parameter's glyph (`[modules.templates]`), and word 9 of the recipe (`+0x24`) was "copy the template's" **[D]**:

| Device | template | `+0x24` | module parameter is a destination |
| --- | --- | --- | --- |
| Digitone II | `0xd5` A Env Decay (every parameter) | `0x1e00` | yes |
| Digitakt II | `encoder` = `0xcc`, the dormant Crossfade row (the default glyph) | 0 | **no** |
| Digitakt II | `fader` `0xd1`, `pan` `0x47`, `onoff` `0x32`, `tune` `0xca`, `play` `0xcb` | `0x1e00` | yes |

So on the Digitakt II a module parameter with the default glyph was in no DEST list: the MOD page of a track with such a machine offered
the stock rows only. **[C]** docs/MODULE-AUTHORING.md said the page lists the parameter names. The reserved gap rows (template `0xd1`)
and the effect and send rows (template `0x75`, Feedback HPF) have `0x1e00` from their templates, before and after the fix.

Fix: the Digitakt II recipe takes word 9 from the new spec `0x109`, the constant `0x1e00` (`services/rows/src/lib.rs`,
`LFO_DEST_ALL`), so the mask no longer depends on the glyph. The Digitone II recipe is unchanged: its one template has the mask.
`runtime/core/tests/machines/machine-rows-dt2.device.test.ts` (`test/sine`, parameter Level, default glyph) **[D]**: the row has
`0x1e00`, the DEST list of LFO 1 holds Level, and LFO 1 on Level at full depth swings the word the machine's DSP code gets.

## 4. Open

- **[O]** What the low byte and bits 13 to 15 of the word mean (all 0 in both images).
- **[O]** Whether the remap of stored DEST values at a sound load (indices 25 to 34 on the Digitakt II) keeps a module row's index when
  the sound moves to a track with another machine: the index is the mirror index of the knob slot, the same for every machine.
- **[O]** Nothing here ran on a device.
