# 191: SHARC probe shapes, cost per instruction shape

`test/sharc-shapes` (`tests/fixtures/modules/sharc-shapes`, [SHARC shapes](../INSTRUMENTATION.md#sharc-shapes)) runs one instruction or
loop shape per value of its PROBE parameter. This file holds what each shape costs on the rig and on the emulator, and what the fast
tier does with it. Skeleton: the rig column is measured; the emulator and tier columns are empty until the calibration runs.

Marks: **[D]** measured or read once. Nothing here is [V].

## Method

- **Rig [D]**: `node tools/devtools/rig_profile.ts test/sharc-shapes --device DEV --param probe=VALUE*256`, instructions of the generated core
  per steady block (32 frames, one voice, note 60), the whole block: the rig's runtime adapter is in the count, so `idle` (probe 0) is the
  floor and a shape's own cost is its row minus `idle`. The output of every shape is pinned by `tests/shapes.rig.test.ts` on both devices.
- **Emulator [O]**: `node tools/devtools/wb.mjs --emu profile calibrate run --profile tests/fixtures/modules/sharc-shapes/calibration.profile.toml`
  (one case per value, `set-param` on PROBE, a held note, a capture window). Columns: the module's DSP row (`dsp_rows`, instructions per
  block) and the fast-tier report of the window (`sharc.tier_report`: the root's `built`/`refused`, `declined_*`, `exit at` pcs).
- **Device [O]**: the same profile with `--port`; cycles per block.

## Rig and emulator, per probe

| PROBE | shape | rig DT2 (insns/block) | rig DN2 (insns/block) | emu DSP row (insns/block) | tier: root state | tier: declines | tier: exits |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | `idle` | 1023 | 1189 | | | | |
| 1 | `mac` | 1641 | 1807 | | | | |
| 2 | `imm` | 2058 | 2224 | | | | |
| 3 | `cnt` | 1511 | 1677 | | | | |
| 4 | `br` | 1578 | 1744 | | | | |
| 5 | `brd` | 1677 | 1843 | | | | |
| 6 | `simd` | 1297 | 1463 | | | | |
| 7 | `abs` | 1496 | 1662 | | | | |
| 8 | `mr` | 1535 | 1701 | | | | |
| 9 | `alu` | 2682 | 2848 | | | | |
| 10 | `call` | 1725 | 1891 | | | | |
| 11 | `ind` | 2113 | 2279 | | | | |
| 12 | `den` | 1603 | 1769 | | | | |
| 13 | `cond` | 1927 | 2093 | | | | |

## Reading

[O] To fill after the runs: which shapes the fast tier refuses or exits early, and which cost more than their instruction count says.
