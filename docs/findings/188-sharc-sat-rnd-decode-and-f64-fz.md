# SHARC core: SAT/RND accumulator bits were swapped, and FZ flushed 64-bit denormals (2026-12-06)

**[V]** Both found against the public manuals; a second agent verified them (2026-12-05 to
12-06). Method: it read the SAT and RND rows of PGR Table 12-5 from the manual's page text and
assembled forms and compared them with the oracle's decode; it scanned the aligned instruction
words of the DT2 1.17 and DN2 1.12 images for the twelve affected opcodes and, for each hit,
checked the image bytes around it. Every DN2 hit lies in lookup-table data outside any function
(no function decodes one), so the stock paths do not run the affected forms. The double
behaviour is shown by the differential tests below. Manuals:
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

Audit of every f64 operation the core emits or `sharc-rt` provides for 64-bit data (a 64-bit
operand or result can be a denormal double), with FZ set:

| Operation | Verdict |
| --- | --- |
| add, subtract, multiply (`_double_binary`, `mult_double_multiply*`) | fixed: `dadd`, `dsub`, `dmul` |
| compare (`_double_compare`) | **was wrong** (native `==`, `<` read a denormal as zero); now `_d_cmp`/`dcmp`, an order of the bits |
| scalb, scaled fix and trunc (`_scale_double_input`), scaled float (`_ldexp`) | **was wrong** (native multiplies in `scalbn`; only exponents below -900 left FZ); now `dscalb`: native, result checked, exact cold path |
| negate, abs, pass | exact: sign-bit ops that FZ does not touch |
| fix, trunc (`_trunc_int`, `_round_even_int`) | exact: a denormal rounds to 0 either way, and the result is an integer |
| float, float-scaled from fixed | exact; the scaled form goes through `dscalb` |
| double to single (`_float32_bits`, `_float32_result`) | bits exact (any denormal double rounds to a signed zero); the underflow flag read the denormal as zero, now tested on the bits (`is_zero`); the opcode ignores that flag |
| single to double (`_f32_from_bits`) | exact: the single is flushed first and a widening is exact |
| `_f64_from_words`, `_double_pair_bits` | exact: bit moves |
| NaN and infinity tests | exact: a denormal is neither |
| native float compares in `bnd.rs` (`a != 0.0 && b != 0.0` in `_float_multiply` and `_float_multiply_parts`, the `raw` tests of the test reference `result_ref`) | exact: operands are singles flushed by `ftz32` (zero or at least 2^-149) or a product of two singles (at least 2^-298), never a 64-bit denormal |
| `value != 0.0` in `_float32_bits` | **could take a 64-bit denormal** (`cvt F:W`); result was the same, but the test now reads the bits (`fz::is_zero`), so it no longer depends on the compare; the case is in `double_data_paths_keep_denormals_under_fz` |
| min, max, recip and rsqrt seeds, logb | single precision only; the 64-bit unit has none |

`dcmp` assumes its caller has excluded NaN (`_double_compare` returns before `_d_cmp` on a NaN operand); a debug assertion in `dcmp` states it.

Tests: `scalbn_keeps_denormal_doubles_under_fz`, `compare_reads_denormals_under_fz` and
`double_data_paths_keep_denormals_under_fz` (each against the same call with FZ clear, edge
samples around 2^-1022 and the check thresholds, debug and `--release`),
`checked_double_ops_keep_denormals_under_fz` (differential against FZ clear, debug and
`--release`) and `shared_helpers_on_f32_origin_operands_ignore_fz` (the range argument: f32-origin
operands give identical results with and without FZ, edge and random).

The multifunction forms have their own cold underflow block (a 32-bit product that underflows);
`fast_multifunction_multiplier_matches_the_interpreter` (from the review after #971) runs it in
the fast tier and compares it with the interpreter.

## 3. The oracle's multiplier table check

`test_fixed_point_mult_ops_match_the_manual_row_by_row` expands every row of
`compute_table.json` (PRM Table 18-7, the transcription `sharcspec` builds) and checks each
opcode's kind, destination, source accumulator and y/x/f/r bits against the oracle's specs, and
that no spec lacks a row. The decode bug of section 1 fails it. `_build_mult_ops` still builds
the specs from the same bit layout by loops: `sharc_core` is a restricted subset that the
transpiler reads, and it imports nothing from `sharcspec`, so a derivation from the table would
cross that boundary; the test is the guard instead.

## Regeneration and measurement

`out/` of a lane is the main tree's, so the new cores went to `dist/regen/` of the lane and the
main tree's gens were not touched. Generated for CORE_FINGERPRINT `ba708e97...`, from the recipes in
the gens' PROVENANCE.txt (DN2: `sharc_rsgen dn2-1.11` with the send-FX coverage; DT2: `dt2-1.16` with
the r4 coverage): 2789 and 1241 blocks, identical to the 2026-11-15 gens; only `core_g.rs`,
`core_i.rs` and the tables differ (the `_d_*` call sites, the SAT/RND specs, function ids). The
shared core is the same fingerprint.

`tools/devtools/sharc_cells.py`, one host binary, A = the main tree's gens (core built from the
lane's runtime with `DIGI_ALLOW_STALE_GEN=1`, so the runtime changes of this PR are in both labels
and the pair measures the generated code), B = the regenerated gens, 20 and 24 s, DN2 `trig1-hold`
and DT2 `dt2-sample-trig`:

| Device | DSP host insns per audio s, A | B | B/A | PCM, DSP state, CF state |
| --- | --- | --- | --- | --- |
| DN2 | 33.801 G | 33.792 G | 0.9997 | equal at both lengths |
| DT2 | 25.258 G | 25.252 G | 0.9998 | equal at both lengths |

Stock audio and state do not change, as expected: no fix reaches a stock path. The runtime side
of the change is one multiply and compare in `_ldexp` and a bit test in `_float32_result`, neither
on a hot stock path.
