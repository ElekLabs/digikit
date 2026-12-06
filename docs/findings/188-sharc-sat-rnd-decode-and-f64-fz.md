# SHARC core: SAT/RND accumulator bits were swapped, and FZ flushed 64-bit denormals (2026-12-06)

**[V]** Both found against the public manuals and checked by a second agent (2026-12-05 to
12-06); the decode table was compared with the manual's page text and assembled forms, the
double behaviour by the differential tests below. Manuals:
SHARC Processor Programming Reference rev 2.4 (PGR) Table 12-5 and the SHARC+ Core Programming
Reference (docs/sharc/SOURCES.md).

## 1. SAT and RND multiplier rows decoded to the wrong accumulator

PGR Table 12-5 (page file p0576) gives the multiplier rows

| Row | Bits |
| --- | --- |
| `Rn = SAT MRF mod2` | `0000 f00x` |
| `Rn = SAT MRB mod2` | `0000 f01x` |
| `MRF = SAT MRF mod2` | `0000 f10x` |
| `MRB = SAT MRB mod2` | `0000 f11x` |
| `Rn = RND MRF` ... `MRB = RND MRB` | `0001 100x` ... `0001 111x` |

so bit 2 is "the destination is an accumulator" and bit 1 is "the source is MRB".
`sharc_core/compute_mult.py` had them the other way (bit 2 source, bit 1 destination). Twelve
opcodes decoded wrong: 0x02-0x05, 0x0a-0x0d and 0x1a-0x1d (`Rn = SAT MRB` ran as `MRF = SAT
MRF`, `MRF = SAT MRF` as `Rn = SAT MRB`, and so on). The other multiplier rows, and
`sharcspec/compute_tables.py`, were right. The old oracle tests passed because they used the
same wrong bits (`0x0b` as `mrf = sat mrf`, `0x1a` as `mrf = rnd mrf`).

No live code uses the affected forms: a census of the aligned instructions of DT2 1.17 and
DN2 1.12 finds the 12 opcodes only in lookup-table data, never in a function, so stock audio
and DSP state do not change (parity below). The fast tier lowers only `Rn = SAT MRF (SF)`
(`fast/lower/move_misc.rs`), which was and is right.

Fixed in the oracle (the generated cores follow). Tests: `test_sharc_compute_mr_decode.py` (all
eight forms in every format, values worked out from Table 3-5 and p.3-11, a decoy in the other
accumulator, and a check that exactly the named destination is written) and
`sat_rows_use_the_named_source_and_destination` on the generated core (`R5 = SAT MRB (SI)`,
`MRF = SAT MRF (SF)`).

## 2. AArch64 FZ flushed f64 denormals in the shared float helpers

The generated core runs under FPCR.FZ so 32-bit SHARC floats flush as the hardware does. The
helpers `fadd`, `fsub` and `fmul` serve both that and the 64-bit float unit, where FZ reads a
denormal double as zero (a double result near 2^-1022 came out zero or off). The 64-bit edges
are `_double_binary` and `mult_double_multiply_single`; every 32-bit caller (`_float_binary*`,
`_float_multiply`, the widening multiply, `_f_avg`, the fast helpers in `bnd.rs`) takes operands
that are zero or at least 2^-126 (the f32 flush) and is one operation deep, so no result reaches
2^-1022 and FZ cannot change it.

Fix: the 64-bit ops call their own checked `dadd`, `dsub`, `dmul`
(`sharc-rt/src/rt/fz/double.rs`), through the boundary functions `floats._d_add`, `_d_sub` and
`_d_mul`. A result whose square is zero, denormal or NaN is repeated with FZ clear; the shared
helpers are back to the unchecked code (no cost on the 32-bit path). Two lessons kept in the
code: the arithmetic must pass `black_box` inside the FZ-clear scope (a release build moved it
across the FPCR write), and bit tests of a double go through an opaque register move (LLVM turned
them into float compares, which read a denormal as zero).

Tests: `checked_double_ops_keep_denormals_under_fz` (differential against FZ clear, debug and
`--release`) and `shared_helpers_on_f32_origin_operands_ignore_fz` (the range argument: f32-origin
operands give identical results with and without FZ, edge and random).

## Regeneration and measurement

`out/` of a lane is the main tree's, so the new cores went to `dist/regen/` of the lane and the
main tree's gens were not touched. Generated for CORE_FINGERPRINT `3f80d4b0...`, from the recipes in
the gens' PROVENANCE.txt (DN2: `sharc_rsgen dn2-1.11` with the send-FX coverage; DT2: `dt2-1.16` with
the r4 coverage): 2789 and 1241 blocks, identical to the 2026-11-15 gens; only `core_g.rs`,
`core_i.rs` and the tables differ (the three `_d_*` call sites, the SAT/RND specs, function ids).
The shared core is the same fingerprint.

`tools/devtools/sharc_cells.py`, one host binary, A = the main tree's gens (core built from the
lane's runtime, whose `rt.rs` is origin/main's; the new code is additive and unreferenced by A),
B = the regenerated gens, 20 and 24 s, DN2 `trig1-hold` and DT2 `dt2-sample-trig`:

| Device | DSP host insns per audio s, A | B | B/A | PCM, DSP state, CF state |
| --- | --- | --- | --- | --- |
| DN2 | 33.811 G | 33.791 G | 0.9994 | equal at both lengths |
| DT2 | 25.043 G | 25.024 G | 0.9992 | equal at both lengths |

Stock audio and state do not change, as expected: neither fix reaches a stock path. B is at or
below A within the repeat band of the counter, so the 64-bit helpers cost nothing on the stock
paths and the shared 32-bit helpers carry no check.
