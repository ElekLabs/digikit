# 243. LFO destination masks across the stock rows

**[D]** The stock row counts and emulator experiment from [#1058, finding 162](https://github.com/ElekLabs/digikit/blob/79071311a4030761153c022892cae48bf89d1f2a/docs/findings/162-lfo-destination-mask.md) complement [237](237-lfo-destination-list.md). That finding describes the current machine-row fix and covers Syntakt too.

## Census

Read word `+0x24` at stride 60 for each T1 row, starting at `0x4020f59c` on DT2 1.17 and `0x401f83a4` on DN2 1.12. For each LFO, all the bits of its list mask must be set in the candidate word.

| Word | DT2 | DN2 | Lists that accept the word |
| --- | ---: | ---: | --- |
| `0x1e00` | 150 | 190 | 1, 2, 3 |
| `0xe00` | 8 | 8 | 2, 3 (LFO 1 parameters) |
| `0x600` | 8 | 8 | 3 (LFO 2 parameters) |
| `0x200` | 8 | 8 | None (LFO 3 parameters) |
| `0x40000`, `0x20000`, `0x10000` | 3 | 3 | None. One DEST selector each for LFO 1, 2 and 3 |
| `0` | 98 | 104 | None |
| Total | 275 | 321 | |

## What to observe

The original finding on #1058 reports that a CC write can bypass list selection. The list builder (`0x4003d9a2`) and the validator (`0x400c8f10`) use eligible mirror indices. Reading a stored index after a CC write leaves open whether that entry appears on the MOD page.

The [DT2 test](https://github.com/ElekLabs/digikit/blob/79071311a4030761153c022892cae48bf89d1f2a/runtime/core/tests/machines/machine-rows-dt2.device.test.ts#L101-L134) used a CC to start on TUNE. It then turned D on the MOD page and pressed YES to select the default-glyph Level knob of `test/sine`. It checked the row word (`0x1e00`), the stored Level mirror index and a spread greater than `0x1000` in the DSP parameter at full LFO depth. That last threshold belongs to this fixture. The test did not send a CC for an excluded row.

**[C]** The branch's template assumptions predate the current on/off template. Use [237](237-lfo-destination-list.md) for the current templates and the machine-only change in `services/machines/src/module_records/apply.rs`. The older test measured a different implementation.

**[O]** Stored mirror indices after reloading a sound onto a different machine, and physical-device behaviour.
