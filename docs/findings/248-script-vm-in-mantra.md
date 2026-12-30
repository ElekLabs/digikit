# 248: The Rust interpreter inside mantra, and a new script while it runs (spike)

A proof for step 1 of the generator language plan (`docs/plans/generator-language.md`; the language spike is finding 247). Measured in the **emulator** (DT2 1.17), not on hardware; DN2 and Syntakt not run. Marks: [D] measured or read once, [O] open. Code: lane `script-spike`; **not merged**: the paths below (`cases.json`, `tests/script.device.test.ts`, the joined object in patchkit) exist only there. `packages/script-vm` on main is a later, restructured interpreter (plan step 2), not this spike code.

## 1. Can C in a .dkm call Rust? Not as two objects; yes as one [D]

- Two `[[object]]` entries are refused by the packer: `packages/patchkit-module/src/pack.rs:346`, "has 2 ColdFire objects; a .dkm packs exactly one". The services' extra objects are per device or peer images, never two in one file.
- The change: a C object's `sources` may also list a `Cargo.toml`. The crate is built as before (one relocatable ELF, its own symbols exported, helpers local) and the `ld -r` that already merges the C objects joins it (`patchkit-build`: `cf::merged_of_sources`, `rust::elf_of`; the source hash takes the crate's). About 25 lines; no linker, packer or loader change. A probe module's C called `probe_rs(41)` and logged 42.
- A second change was needed: the interpreter's opcode `match` compiles to a jump table inside `.text`, which the ISA check refuses (services avoid `match` for this reason). `[package.metadata.patchkit] no-jump-tables = true` adds `-Cllvm-args=-fno-jump-tables` for that crate, in its own cargo target dir (about 20 lines). Other Rust objects keep their bytes.

## 2. Masks [D]

The table of cases `packages/script-vm/cases/cases.json` (the "wander" script of finding 247 and a second one, lengths 16, 64 and 128, 8 passes each, a runaway and a recursion) passes the host test. The device test `tests/script.device.test.ts` reads the same table on DT2: all 8 masks of both scripts it sends are equal, from `Preview` (the second at 16 and 128; the runaway and recursion are host only). The checksums of pass 19 on the guest (0xa2371, 0x49ed0a, 0x9a56b9) equal finding 247's.

## 3. Cost [D]

Guest instructions for 20 passes, interrupts masked, a write watch on a marker word (finding 247's method; bytecode counts are finding 247's, same bytes and semantics).

| | len 16 | len 64 | len 128 | per bytecode instruction |
| --- | --- | --- | --- | --- |
| C port (finding 247) | 0.83 M | 3.35 M | 7.38 M | 45 |
| Rust, `opt-level = "s"` | 1.99 M | 8.01 M | 17.6 M | 108 |
| Rust, `opt-level = 3`, fetch inlined | 1.15 M | 4.63 M | 10.2 M | 62.5 |

The second row's cost was mostly the word fetch: a call with four bounds checks. Pass 0 of the third row is 146 k, 553 k and 1.29 M instructions. Not profiled further [O].

Size of mantra's DT2 `.dkm`: image 19,420 to 32,652 bytes (+13.2 KB), bss 2,548 to 12,160 (+9.6 KB), file 24,876 to 40,428. The Rust interpreter and verifier are 7.7 KB of text and `core` 0.6 KB (3.6 KB of `core` at `opt-level = "s"`, panic formatting); the C owners and the query are about 2 KB. bss: arena 4 KB, stack 3 KB, program 1 KB, inbox 1.1 KB. The C port's interpreter was 2 KB of text, without a verifier.

## 4. A script while mantra runs [D]

`SendScript` (mantra.proto) carries 128 bytes with the FNV-1a of the whole file, its length and the offset. On DT2: a half-sent script answers "waiting" and changes nothing; a byte that does not give the hash answers "damaged"; an unknown opcode answers "refused"; a whole good one replaces the masks with no restart. The loaded script replaces the generator of track 1 only.

Owners: `ScriptVm` (Rust: the loaded script and its run memory), `script_inbox.c` (pieces), `script_track.c` (which script plays), `script_generator.c` (a script as a `dk_generator_info`; a failed pass keeps the mask before). The script's hash sits in `values[0]`, so mantra's "settings changed" rule republishes by itself. `generators_mask` gained the mask of the pass before (`dk_generator_inputs.previous`). Opcodes and limits: `packages/script-vm/isa/isa.mjs`, written out by `generate.mjs`.

## 5. What chaining masks showed [D]

- mantra republished the next pass on a settings change, not on a length change. With pure generators that only left one stale mask; chained masks built three wrong passes on it. It now compares the length too.
- While pass 0 is in force (stopped), a changed script's next pass must build on the new first mask, not on the mask heard before (host tests in `tests/track/mantra_track-driver.c`).
- A sequencer mask has every step past the length set. As `previous` after the track gets longer, those bits read as trigs [O]: a product's `PreviousPass` must keep the list, not the mask.

## 6. What a product needs [O]

- `PreviousPass` with the list, a scheduler (`Preview` now runs up to 31 script passes in one query), storage on the card, params (the run uses the defaults), several scripted tracks, the four-parameter limit (the spike script has five).
- A decision: keep the joined object, or let the packer merge two. A test of the joined build in patchkit, and pack inputs for the crate, are not written.
- A freshness check for the generated `isa.rs` and `script_vm_limits.h`; the TypeScript compiler moving onto `isa.mjs`.
- Speed (section 3), hardware timing, DN2 and Syntakt.

## Reproduce

In the lane `script-spike`:

```text
cargo test -p script-vm
pnpm exec vitest run --config vitest.host.config.ts --project module-host-c modules/tool/digikit/mantra/
mise run dk:dev -- --test modules/tool/digikit/mantra/tests/script.device.test.ts --device dt2
node packages/script-vm/isa/generate.mjs
```

The instruction counts came from temporary code in `mantra_module.c`'s tick (not kept) and `DIGI_WRITE_WATCH=ADDR+4`.
