# SHARC-only rig (`sharc-rig`, T1g slice)

`sharc-rig` (crate `packages/sharc-rig`, outside `packages/emulator` so that an edit is no input of the daemon build key)
is a call harness for module routines on the generated native core. It decodes and runs the loaded code with the engine of
`sharc-native` (`decode_at`, `exec_insn`), like `tools/patchkit/pk_sharc.py` `CallSession` does on the Python core. A JSON
request lists code to load, DM writes and calls; the caller assembles and places the code (`patchkit sharc`) and decides
which words a note or a block sets. The format is in the module comment of `packages/sharc-rig/src/lib.rs`.

```sh
mise run gen:core                                  # the generated core, once
node tools/nx/rust-env.mjs --gen -- cargo build --release -p sharc-rig   # target/release/sharc-rig
sharc-rig request.json > response.json             # or the request on standard input
pnpm nx:pilot run sharc-rig:rust-tests             # unit tests (they need the generated core)
```

A call returns `instructions`, `halt` (`breakpoint`, `max-steps` or `trap: ...`), `final_pc`, the registers and the DM words
asked for. With `watch` ranges (pcs) it also returns the stores of instructions in them as `[pc, address, width]` runs
(the engine's undo log of the instruction; nothing is recorded without `watch`). The op `pokem` changes some bits of a DM word
(a frame halfword, the trig bit, a release byte). `sharc-rig --serve` keeps the core between lines: the first line is a request, every
later line is `{"ops": [...]}` and gets one answer line, so a rig runs a case block by block and stops at its first failure.

The stock DSP image can be the base core. The setup line takes `image`, the loader stream of firmware section 7 as hex. The rig reads it with the sharc-peer crate's own `LoadedMemory::from_stream`
(`packages/emulator/sharc-peer/src/dsp_stream.rs`, compiled into the rig by path: a dependency would change `Cargo.lock`, an input of the device tests) and loads it before `code`, so
linked code and hooks go over the stock bytes. A call takes `stock_reads: [[loader_byte_address, count]]` and answers `stock`, the bytes of the image as loaded (hex, `null` when the stream does not write all of them).
`breaks` on a call replaces the setup's breaks for that call, and `resume: true` continues from the pc the last call stopped at (the stacks and registers stay; `regs` are still set), as `Runner.run` does after a breakpoint. A zero-step
resume reads DM without ending a stopped call. `specials: {"MSF": [mask, bits]}` sets an 80-bit multiplier register (hex strings) before a call and `read_specials` answers it after. An address like 0x2010f000 or 0x80100000 is a byte address: a read count steps by one byte, so a rig that reads words asks for each word.
`packages/sharc-rig-kit/src/stock.ts` finds `out/sections/<id>/section_7_BLOB.bin`, checks its hash and gives the hex; a test that needs it skips with `stockSkipReason` (a describe title) when the firmware was not extracted.
`StereoRig` (`stereo.ts`) is the DN2 1.12 stereo rig on it: `dsp-voice-dn2-stereo.s` linked beside the stock image, the pan hook patched in at 0x1c9af6, `StereoSession` for one core.
The tests are `runtime/platform/dsp-voice/tests/dsp-stereo-*.rig.test.ts` (`pnpm nx:pilot run core/dsp-voice:test-dsp`) and `tests/fixtures/modules/dsp-stereo-proof/tests/*.rig.test.ts` (`core/dsp-stereo-proof:test-dsp`, over `openImageSession`).

A call with `"loads": true` also returns `loads`, the read analogue of `watch`: `[pc, address, width]` for each DM load (1, 2 or 4 bytes; a long-word or SIMD load is one entry per word) of an instruction in the `watch` ranges, in execution order, with the addresses of `stores` (L2 at the loader alias, an image word at its alias). The runtime records the loads (`St::read_log_on`, `packages/emulator/sharc-rt`); while it is on, the call takes the full memory path instead of the plain-RAM fast path. The record is off by default, costs a call without the option nothing and leaves no `loads` key. `StereoSession.raw` and `CallSpec` take `loads: true`. Block code (`_dm_read_b`, the fast tier) is not recorded: the rig runs one instruction at a time.
The check kind is a `LoadRule` (`packages/sharc-rig-kit/src/loads.ts`, host tests `tests/loads.test.ts`): the covered loads (`pcs`, else every load of the call), the byte ranges they must lie in (`within`), and how many bytes they read (`bytes`, `bytesMultipleOf`). `loadFailures(loads, rules)` returns one text per broken rule, so a load of the right instruction at a wrong address fails where a count of executions passes. The shadow replay (`tests/fixtures/modules/dsp-stereo-proof/tests/dsp-stereo-shadow-replay.rig.test.ts`) keeps its read bounds as rule data per group: the table loads of the held and prepared leaves (and the held period `1 < p < 32`), the gain tables, the ring backing of the channel, the source samples and table, the ordered-route phases and the helper resets.

A call with `"profile": true` also returns `profile`, one `[pc, count]` row per pc it executed, in pc order (the counts add up to `instructions`). Without the option
nothing is counted and the answer has no `profile` key. `MachineRig` takes `profile: true` and puts the rows in `MachineBlock.profile`. The rig is a producer for `wb profile report`
([INSTRUMENTATION.md](../../docs/INSTRUMENTATION.md#profiles)), the profiler of the emulator and the device: `packages/sharc-rig-kit/src/profile.ts` writes the counts as a `dk.profile/1` (`rigProfile`, raw SHARC counters
per pc, metric `sharc.blocks`, clock unit `instructions`, the load of the module's DSP image) and the labels of the placed objects as a `dk-addrmap` (`rigAddrMap`; module labels relative to its DSP image).
`tools/devtools/rig_profile.ts` profiles one conformance case of a machine or effect. It adds the
machine's steady blocks or the effect's master test-chain blocks, writes the profile, address map and
module's `.dkm` to `out/runs/rig-profile/<module>/<device>/`, and runs `wb profile report`. The profile
includes the map and the DO-loop analysis when `dkprof.wasm` is available. Run `mise run wasm:dkprof`
once. `--print` prints the report command for later. SHARC core only, a few seconds:

```sh
node tools/devtools/rig_profile.ts digikit/shot --device dt2 --case sample/stereo-fwd-oneshot/note60 --top 4
# run rig:digikit/shot:dt2:sample/stereo-fwd-oneshot/note60 target dt2 clock sharc-rig.insn (instructions)
# metrics:
#   sharc.blocks                       299 blocks
# pc sharc by function (top 4; 944 rows, total 696969):
#           143819  20.6%      481.0/block  _dk_sample_pcm16s_read_right
#            73853  10.6%      247.0/block  _dk_gain_ramp_stereo
#            63687   9.1%      213.0/block  _dv_gcheck
#            41262   5.9%      138.0/block  _dk_sample_pcm16s_run
# pc sharc by loop (self; an inner loop is not in its outer one):
#           181792  26.1%      608.0/block  digikit/shot _dk_sample_pcm16_stereo_linear depth 0 +0x032b..+0x035b count reg R4
#            66976   9.6%      224.0/block  digikit/shot _dk_gain_ramp_stereo depth 0 +0x001e..+0x0030 count lit 32
# pc sharc by owner:
#           356109  51.1%     1191.0/block  digikit/shot
#           340860  48.9%     1140.0/block  runtime
```

`--blocks 40,41` adds only those blocks. The function rows follow the assembler's labels (a label inside a loop splits its cost); the loop rows come from the DO loops of the module's code, so a loop is one row.
`DIGI_RIG_ROOT=PATH` reads the sources, SDK and device files of another checkout (a lane branch) read only; `DIGI_SHARC_RIG` and `DIGI_PATCHKIT` name the binaries when the worktree has no `dist/`.
The counts are instructions of the generated core: the same numbers as the emulator's `sharc.profile` for the same code, without the firmware around it.

```sh
pnpm nx:pilot run sharc-rig:build        # dist/bin/sharc-rig and dist/bytes/sharc-rig.sha256 (shared generated core)
```

When it was built, measured against the Python rigs (`machine_rig.py`, `fx_rig.py`, which still serve the adapter tests) on `test/sine`, `fadedlimes/analog` (DT2 and DN2), `tom/tb303`,
`digikit/pluck`, the FX `digikit/freqshift` and the negative fixture `test/dyn-guard-nan#overrun` (hostile contexts): bit-identical
output words, identical instruction counts in every block, the same store bytes and the same foreign-store texts. On 300 to
500 block cases the harness (process start and 64k setup pokes included) is 45 to 110 times faster.
