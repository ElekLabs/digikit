# SHARC DSP emulation cost: what was tried and what it showed (2026-12-02 to 2026-12-04)

**[D] [C]** DT2 OS 1.17, `dt2-sample-trig` unless noted. Counts are
DSP-thread host instructions per audio second (G = 10^9) from
`tools/devtools/sharc_cells.py`. Nothing here is second-agent verified
against image bytes. This picks up the thread of
[finding 68](68-sharc-runtime-performance.md), whose October conclusion was
that appended and module code "needs generated-core, fast-tier or JIT work";
it also updates [aot-mask-free](../design/aot-mask-free.md).

## Result

Neither code generation, removable bookkeeping, nor the state design is the
cost. Three independent generators converge at about 46 to 70 host
instructions per SHARC instruction in situ; every bookkeeping ablation stays
above 0.95 of baseline; a lean core (plain registers, flat memory) costs the
same as the PGO engine (1.00x). Module code never runs as AOT, and a
translator tier cannot pay either. What remains are small or unproven leads
(see Open leads).

**[C]** The October figure of 89 to 103 host insns per insn for AOT is
superseded by 46 to 63 in situ. **[C]** The lean-replay normalisation of
0.1 audio s was wrong; the window is 0.0667 audio s.

## Baseline

| Item | Value |
| --- | --- |
| Plain core, host insns per audio s | 25.5 to 25.8 G |
| Time split (xctrace samples) | AOT code 70.7%, interpreter 9%, `Engine::step` 6 to 7% (2.17M block entries/s), fast tier 3.8% |
| AOT host insns per SHARC insn, in situ | about 46 to 63 |
| DT2 PGO core | 0.899 of plain, exact |
| Runtime patch set vs stock | 23.21 G vs 21.13 G (+9.8%) |

## Tried and ruled out

Ratios are B/A of host insns; below 1 is better.

| Idea | Method | Result | Branch |
| --- | --- | --- | --- |
| Dead ASTATX flag elision | rsgen liveness (81.8% weighted dead; second agent corrected compare ops reading CACC; sticky updates keep AV/MV live) | 0.982 | `spike/sharc-dead-flags` |
| Runtime store fast path | store path shortcut in `Mem` | 0.9976 | `spike/sharc-mem-fastpath` |
| Bookkeeping ablations: no undo log 1.000, no code-watch 0.995, normal-word test once 0.962 | each switched off in turn | combined 0.957, the ceiling (the no-dirty-test variant is invalid: it gates first-time stores, 6 s runs hung) | `spike/sharc-mem-fastpath` |
| Hand-written Rust interpreter (26 of 60 forms) | replace interpreter forms | 0.999 to 1.002; 977 down to 185-210 host insns per insn isolated, but register-file conversion and the `Engine::step` loop dominate | `spike/sharc-hand-interp` |
| Cranelift translation of hand-written semantics | translate in situ against PGO host | tier 1.12 (stop rule); 25-33 insns per insn isolated, 67.9 in situ vs AOT 63.1 on the same entries | `spike/sharc-cl-translate` |
| Tiered design / cost split | tier and attribution experiments | cost split fed the table above | `spike/sharc-tier`, `spike/sharc-cost-split` |
| AOT from the as-loaded patched image | barring analysis | 1.6 to 2.3% of DSP time; barred blocks 17% of interpreted insns, 54% of interpreted insns sit in unchanged ranges (cause unsplit), `0x1c06fe` pending-transfer bail 8% | `spike/sharc-tier` |
| Narrow barring | bar fewer patched blocks | 0.45% | `perf/sharc-narrow-barring` (4e6e007dc) |
| Lean core replay | plain registers, flat memory, Cranelift regions, exact replay of a recorded 100-period window (66.7M insns, 2213 events, 0.0667 audio s) | own cost 1.00x the PGO engine after fixes; speculative float no gain | `spike/sharc-lean` (6f93689d0, 3f0a48b77) |
| Module translator tier | T1 translator instead of interpreter; T2 also instead of fast tier | T1 1.003 on B, T2 1.066; stop rule met (below) | `spike/sharc-module-tier` (c73ae46e4, 62b8987d6) |
| Verification rescans after decode-generation bumps | exact decode watch (bump only for stores into decoded spans) | not ruled out: 0.890 on Pluck x4, 0.896 Pluck+Ascend, 0.970 Ascend, 0.938 TB-303 x4, stock 1.010 (the module cost was this storm) | `spike/sharc-decode-watch` (bf249d2be) |

## Line-level AOT attribution

10 hottest regions, 59 host insns per SHARC insn.

| Part | Share |
| --- | --- |
| Memory (bitmap present/dirty tests, nw_band) | 28.8% |
| Control incl. loop stack and undo | 17.8% |
| Float | 15% |
| Rf stores and spills | 13.8% |
| Arithmetic | 11.5% |
| Flags | 4.8% |
| Sticky | 1.2% |
| Address generation | 1% |
| Masks | 0.2% |
| i128 | 0.1% |

## Lean core replay

About 70 host insns per SHARC insn: compute 29.6 (incl. spills and
constants), float 16.4, edges 5.6, flags 3.9, exit stores 3.8, memory 8.4.
11.6% of insns fall back to the reference core (SIMD guard plus about 20
forms). Conclusion: state design is not the cost. This resolves the earlier
[O] on it.

## Narrow barring and the runtime toll

The +9.8% patch-set toll sits in fast-tier fallback roots `0x1c2607` (about
13.4M insns/s) and `0x1c4ed2`, which hold patched PCs, running at about 2.5
times the AOT cost. Closing it needs generator split points (about 8%, open).

## Fast-tier coverage of the top-20 AOT entries

The profile attributes chains to entries. Blockers, as shares of busy SHARC insns at the top-20 entries: entry accepted
but its kernel covers under 5% of the chain behind it about 28%, unsupported
forms about 17%, address range unknown about 10%, loop step unstable about 4%. **[O]** Using `0x1CB407`
as a root: 0.985 (uncommitted config change, lane `sharc-fastroot`).

## Static scout (sharcdb and manuals)

- **[O]** AArch64 FPCR.FZ float is bit-exact for add/sub except NaN, and for
  mul except the sub-normal sliver [2^-126-2^-151, 2^-126) (check: zero
  result with nonzero operands). Arm-side behaviour is from recollection and
  needs a probe.
- Hot code runs RND32=1, TRUNCATE=0, PEYEN=0. Sticky bits and MV/MN/MU/MI are
  never tested, but dropping them breaks state parity.
- About 26% of hot accesses resolve statically. No FIR/IIR accelerator use.
- Hot roles: overdrive `1cb407`, chorus `b82680`, reverb `b81001`/`b80a7c`,
  `powf` `1c0d68`, voice chain `1c642a`, block copies (kernel-replacement
  candidates).

## Module workload

`spike/sharc-module-workload` (3db36d97c), scenarios `mw-stock`/`mw-mod`.
Pinned builds: source 9d684938b, Pluck dkm sha256 416cf226...3a2f, Ascend dkm
41eab3cd...1e80.

| Case | Host insns per audio s |
| --- | --- |
| A: stock machines, 4 tracks | 27.8 G |
| B: Pluck x4 | 38.3 G |
| C: B + Ascend | 39.9 G |

Module code never runs as AOT: about 95% fast tier, 5% interpreter. The fast
tier on module code costs 144 to 187 host insns per insn at about 22 insns
per call (about 10 on tight stock loops); Ascend about 70.

Module translator tier: translator 74 to 89 per insn but runs of only 3 to 9
insns; fast tier plus interpreter are only about 16% of B, so even a free
translator caps at -14%. Stop rule met.

## Module workload overheads (2026-12-04)

**[D]** DT2 OS 1.17, DSP-thread host insns per audio s via `sharc_cells`.

Attribution of Pluck x4 against stock machines (`spike/sharc-module-tier`,
a0cab4aeb): +11.25 G, split as fast-call glue 50% (about 3,300 host insns per
call for about 14 SHARC insns; the kernel is about 190), engine dispatch 33%
(about 700 to 780 per loop iteration), interpreter 32% (about 1,000 per
interpreted insn), less AOT work -17%, module kernels 2%. Module code runs per
block: 48k entries per s is 1,500 blocks x 32 voice slots. The runtime voice
stub `_dv_entry` (patched over stock `render_entry` 0x1c4ecf) and the dispatch
run for all 32 slots once any machine slot is set.

Cause found (`spike/sharc-decode-watch`, bf249d2be): `Mem::dec_gen` is bumped
on any store to a 64 KiB page that holds decoded code, and the fast tier's
`verify_code` rescans code after each bump. The runtime stub's save words
(0x2009b7b8..b7c4, b888) share a page with stub code: 640k to 1M bumps per
audio s with a machine installed, 99.8% hitting no decoded word, about 6.5 G
per audio s of verification on Pluck x4. No verification ever failed.

Exact decode watch (bump only for stores into decoded spans), B/A of host
insns, non-PGO, parity "=" everywhere:

| Scenario | B/A |
| --- | --- |
| stock | 1.010 |
| Pluck x4 | 0.890 |
| Pluck + Ascend | 0.896 |
| Ascend alone | 0.970 |
| TB-303 x4 | 0.938 |

Stock root 0x1c2607 per call falls from 53.6k to 15.5k host insns: its
tripling under modules was this storm. Fast-call cost on module scenarios
about halves. Engine PR in progress (`perf/sharc-exact-decode-watch`).

Other overheads named by static reading: the fast tier refuses form 14a
absolute accesses to runtime data at 0x2001xxxx/0x2009xxxx (`mem_imm.rs:130`),
so stub code is interpreted; the stub and dispatch run for empty voice slots;
fast calls write back all written registers (no liveness). Spike in progress
(`spike/sharc-module-overheads`). TB-303 x4 costs 74.6 G before the fix (2.6x
stock machines); profiling in progress.

**Lesson for future searches.** The large module costs were interaction
overheads visible only in realistic module workloads; stock-only scenarios and
counting interpreted instructions (finding 68) hid them. Start any resumed
search from the module scenarios (`mw-stock`, `mw-mod` and the `dt2-mw-*`
fixtures; pinned builds in Module workload above).

## Operational

- PGO profiles had gone stale and cores fell back silently to plain; retrained
  2026-12-02 (dn2 `d7f6ae48`, dt2 `c5680427`, both `2b0e7a66`).
- The main tree's `coupled-run` was stale against `devices/syntakt.toml`.
- `sharc_cells` "rtf" is audio s per wall s (speed), not load.

## Open leads, ranked

1. Land the exact decode watch (`perf/sharc-exact-decode-watch`, engine PR in
   progress); then re-attribute module workloads (attribution of B-A is in
   Module workload overheads).
2. Remaining module overheads: fast-tier refusal of form 14a runtime-data
   accesses, stub and dispatch for empty voice slots, fast-call write-back
   without liveness (`spike/sharc-module-overheads`); TB-303 x4 profile.
3. `Engine::step` per-entry cost (6 to 7%).
4. Generator split points for patched roots (about 8%).
5. Native float (about 3 to 6%, needs the FZ probe).
6. Kernel replacement of stock FX and block copies.
7. Native module execution (non-exact live mode).
8. DSP-side debug probes (cycle counters, device-vs-emulator dumps).
9. Pause emulation when hidden, stopped and silent; quiet-machine paired
   timing.

## Where the evidence lives

Local spike branches (not pushed): `spike/sharc-dead-flags`,
`spike/sharc-mem-fastpath`, `spike/sharc-hand-interp`,
`spike/sharc-cl-translate`, `spike/sharc-tier`, `spike/sharc-cost-split`,
`spike/sharc-lean`, `perf/sharc-narrow-barring`,
`spike/sharc-module-workload`, `spike/sharc-module-tier`,
`spike/sharc-decode-watch`, `spike/sharc-module-overheads`.

Run outputs sit under the ignored `out/` of the lanes `sharc-ceiling`,
`sharc-lean`, `sharc-modwork` and `sharc-modtier`; lane pruning deletes them.
The numbers needed are in this finding.
