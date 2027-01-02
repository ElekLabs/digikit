# Stage profile: a total per stage in `wb profile report`

Status: agreed with Em, 2026-12-22 (eight parts; the parts live in `[[chain.stage]]` of the device files; every function list is checked against the image by a second agent before it counts as [V]). **Built** (2026-12-23): anchors in `ports/fw/dsp/stage.toml` (one function per row, `len` = the whole function, 42 on DT2 and 49 on DN2, all resolved on DT2 1.17, DN2 1.12 and DN2 1.11), parts in `devices/digitakt-ii-chain.toml` and `devices/digitone-ii-chain.toml`, the sum in `packages/dkprof/src/stage.rs`, shown by `wb profile report FILE --stages dt2-1.17`. The chain tables moved to `devices/<stem>-chain.toml` (Em, 2026-12-22; plan section 7), and the parts go there. It serves step 2 of section 7 "How much room there is" of
[signal-path](signal-path.md) and [finding 231](../findings/231-headroom.md), whose stage sums were made by hand with a scratch
script (`out/runs/headroom/scratch/stage_sum.py`, not committed).

## The gap

`wb profile report --cpu sharc` gives self counts per function and per owner (`packages/dkprof/src/report.rs`: `Func`, `Owner`).
On stock firmware the functions are mostly unnamed (`0x1cb407`), so the report cannot say how much of a block the voice, the filter,
the sends or the master take, which is the question that decides where a feature has room. The device files already name the stages
of the stock path (`[[chain.stage]]`: `tracks`, `sends`, `master`; `packages/device-model` (`chain`)), but that table is for placement (buses, sites)
and has no link to functions.

## Design

**One new owner of the fact "this function belongs to this stage": the stage table of the device file, extended.** Each
`[[chain.stage]]` gets an ordered list of cost groups (a "part" in the report), and each group lists firmware function anchors (names of `ports/fw/dsp/*.toml`,
resolved by hash per image, so one list serves DT2 1.16/1.17 and DN2 1.11/1.12 whose DSP blobs are byte-identical, finding 53):

```toml
[[chain.stage]]
id = "tracks"
...
  [[chain.stage.cost_group]]      # a cost group: a name in the report, the functions that belong to it
  id = "filter"
  fns = ["dsp.filter.fn.coef.svf", "dsp.filter.fn.process.svf"]   # anchors, not addresses
```

Each group also says what it belongs to: `nodes = [..]`, the nodes of the topology (`[[topology.node]]`, [device model](device-model.md)) that its
functions run for, or `outside = "reason"` for a group that is no step of the sound. A group with neither is refused. A row of the report carries the
same, and both views (`wb profile report` and the workbench) show a sum that several nodes share with all their names, or the reason of
`outside`, and never divide it. The sends are split into the driver, chorus, delay and
reverb, the master into mix and compressor, and the voice chain into saturator, amp, srr and level (2027-01-02; the groups cover the same functions as
before, so the sums do not change).

Placement keeps reading `id`, `reads`, `writes` and ignores `cost_group`. The parts that no stage owns (the frame copy, the maths
helpers that several stages call) are declared the same way under a stage `shared` (cost only, no buses) so that every row of the
report has an owner and a name. A function with no part lands in `unassigned`, shown with its share.

**dkprof computes, nothing else does.** A new `packages/dkprof/src/stage.rs` (`StageTable` from the loaded device file,
`StageReport` per series and CPU) takes the resolved function rows that `report::build_with` already has and adds their `self_count`
per part. The sum of the parts, `shared` and `unassigned` equals the series total by construction (a debug assertion and a unit test over
made-up rows, not a safeguard against bad input). The loader is the one of `[chain]` (`packages/device-model`, `ChainData`), and the anchors are read
by `dkports::anchors_of`: `wasm.rs` takes the *text* of the chain file and of the port's `dsp/stage` file, so neither format is parsed in
TypeScript. The stage section is its own result in the report: a stage failure (no chain file, no `dsp/stage` port file, an anchor the image does
not resolve, an unknown device) leaves the functions and loops intact and sets `stages_unavailable` to the reason, which `wb profile report`
prints and the workbench shows in place of the table. `wb profile report` prints the table below, `--format json` adds `stages`, the workbench shows the same rows.
No second implementation in TypeScript.

**What it needs first:** anchors for the functions that carry the weight. About 45 functions cover 99% of a block on each device
(finding 231). Most have no anchor today (only hooked sites do). They are authored once from sharcdb with the closure of each stage
root (`tools/sharc_dev`, run once, the result committed as `[[fn]]` rows with `reloc_hash`, mark **[D]**). A part lists its functions
explicitly: no closure is computed at report time, so the report never depends on the call graph.

**Rules that keep it honest.**

- A shared helper (a power function, a divide, the saturator called by the voice chain and by the master) is its own row
  `shared`, never split by a guess. Where a split is known from call counts it is a note in the stage doc, not a number in the table.
- The SHARC profile credits a fast-tier or block-tier dispatch whole to its entry address ([INSTRUMENTATION.md](../INSTRUMENTATION.md)
  "DSP profile"): a part is right to the function that holds the entry, not to the instruction. The report prints
  `unassigned` and the unmapped share so the reader sees the error bound (under 3% on both devices in finding 231).
- With a calibration (`--calibration`) the table adds `est. cyc/blk` and `% block` per part, using the same factor as the function
  rows; without it the unit is emulator instructions and the header says so. A calibration that cannot apply (the profile is not in
  instructions, `insn` or `instructions`; it has no `sharc.blocks`; the calibration has no DSP section) is never dropped silently: the report
  has `calibration_note` and the text view prints `calibration: not applied: <reason>`.

**Tests** (decision logic only): the part lookup over made-up function rows (a function in two parts is refused when the table is
loaded; a function in none goes to `unassigned`; the sum equals the total); the table refusing an unknown anchor, and the report keeping its functions with a reason when the table cannot be made. No test of file
layout or CLI text.

**Not in this design:** call-graph inclusive costs, per-instruction attribution, the ColdFire side (`cf.profile` has its own
function split and its own stage question), a stage table for the Syntakt peer (its handler is one function: finding 171).

## Example (DT2 1.17, no module, nothing playing; `out/runs/headroom/dt2/idle.profile.json`, the capture of finding 231, with the groups before the split)

```text
$ wb profile report dt2-idle.profile.json --stages dt2-1.17
pc sharc by stage part (self counts of the functions of each part; unit insn):
  tracks   frame          60419536  11.1%      23167.0/block
  tracks   voice         102257072  18.7%      39209.0/block
  tracks   filter         66206688  12.1%      25386.0/block
  tracks   chain         104004432  19.1%      39879.0/block
  sends    sends         102797258  18.8%      39416.1/block
  master   master         16837248   3.1%       6456.0/block
  master   output         30662256   5.6%      11757.0/block
  shared   maths          54971424  10.1%      21078.0/block
  unassigned               7423430   1.4%       2846.4/block
  total                  545579344 100.0%     209194.5/block
```

The placements that are open in the function list stay in the part the second check left them in and say so in their anchor's doc (`ports/fw/dsp/stage.toml`): the voice driver
holds the filter and chain dispatch loops (counted as voice), and the saturator is called by the master as well (counted as chain). `unassigned` is the kernel, interrupt and task code
that no stage calls. The unit is emulator instructions. With `--calibration` the table adds the estimated cycles per block and the share of a block; when the calibration cannot apply the report says why.

## Decisions for Em

1. Stage granularity: the eight parts above, or fewer (voice, sends, master, rest)? More parts mean more anchors to keep.
2. Extend `[[chain.stage]]` (one table, as designed) or a separate `[[profile.stage]]` table next to it? One table is one owner;
   the cost is that a profiling-only part appears in the planner's data (ignored there).
3. Anchors for non-hooked functions: authored once from sharcdb, **[D]** until a second agent checks the lists against the image.
