# 246: Berry as the language of mantra generators on the device (spike)

Spike, about half a day, measured in the **emulator** (DT2 1.17, DSP `link`), not on hardware. Berry 1.1.0 (MIT) at commit
`9f6fbc97da31` (source under `out/spikes/berry/`, unmodified; our port files under `out/spikes/berry-port/`; the device fixture is
`tests/fixtures/modules/berry-spike`, not merged; the spike code stays out of the tree). Marks: [D] measured once, [O] open.

**Status:** the spike code and its scratch folders are not in this repository. This note is carried by the plan [generator language](../plans/generator-language.md); the paths below name the spike lane, not files you can open here.

## Result

A generator written in Berry (the hypothetical `generate(ctx)` script) compiles on the host, its bytecode runs unchanged on the
big-endian ColdFire and gives the same patterns as the host (checksums equal for length 16, 64, 128). A `while true` loop, runaway
recursion and a memory-filling loop are each stopped, the VM is deleted and the module goes on. Cost: about 65 KB of code without the
parser, 25 KB of heap for length 128, and a high cost per VM instruction. Berry needs a C library we must supply.

## 1. Host [D]

- The generator script compiles and runs **as given**: no syntax fixes (trailing comma in the list, several statements on a line,
  `a ? b : c`, `for k: 1 .. n`, `return` before `end` on one line all parse).
- Eight passes, length 16 (`x` = trig): `...x..xxx...xx.x`, `x..x..xxx...xx.x`, `x.xx..xx...xxx.x`, `x.xx.xx...xxxx.x`, then the loop
  of 4 repeats. Compiled bytecode (script plus our `ctx` glue): 2644 bytes; same output from source and from bytecode.
- **The snapshot does not build as shipped** [D]. Without Berry's code generator (`BE_USE_PRECOMPILED_OBJECT 0`):
  (a) `be_lexer.c`: `token_strings[]` has `":="` last, the enum puts `OptWalrus` before `KeyIf`, so every keyword is off by one
  (`def` is "unexpected symbol"); (b) `be_object.c` (`be_vtype2bstring`) and `be_undefinedlib.c` use names that do not exist in
  this mode; (c) the tables the generator would emit (`be_class_table`, `be_module_table`) are missing; (d) `format` is registered
  by the base library but lives in the string module. We built with three patched copies (`out/spikes/berry-port/patched/`, never
  the originals) and stubs (`be_stubs.c`). This is the "non-precompiled" path; expect to pin a Berry version and carry patches, or
  use the generator (needs `tools/` and `default/` of the Berry repository, not fetched).
- `berry_conf.h` of the spike: 32-bit `int`, single-precision real, no string/math/json/os/time/sys/gc/debug modules,
  `BE_USE_PERF_COUNTERS 1` (for the observability hook), `BE_DEBUG_RUNTIME_INFO 1` (line numbers in errors).

## 2. ColdFire build [D]

Flags of a module (`-mcpu=54418 -Os -ffreestanding -fno-builtin -nostdlib`, plus `-Wall -Wextra -Werror`). Berry's files are
wrapped one by one (`src/c/berry/w_*.c`: warnings off, `#pragma GCC optimize("no-jump-tables")` because the ISA check decodes jump
tables in `.text` as code) and include the originals by relative path.

What Berry needs and how it was supplied (`src/c/be_cf_libc.c`, `arena.c`, `be_port_cf.c`, headers in `src/`):

| need | supplied |
| --- | --- |
| malloc, realloc, free | fixed arena (first fit, address-ordered free list, merging), 96 KB from `dk_alloc`; counts, peak, failures |
| setjmp, longjmp (exceptions, every `for` over a range ends in one) | 10 lines of ColdFire assembly (saves d2-d7, a2-a6, sp, return pc); the toolchain has none |
| memcpy, memmove, memset, memcmp, memchr, strlen, strcmp, strncmp, strchr, strcpy, strncpy, strncat | plain C |
| snprintf (`%d %u %x %p %s %c %g`) | 40 lines; only error texts and `str()` use it |
| fmodf, float helpers | none written; libgcc soft float (`__addsf3`, `__mulsf3`, `__floatsisf`, `__extendsfdf2`, ...) from `libgcc-cf54418.a`, pulled in by the VM's real arithmetic; `__popcountsi2` also from libgcc. The script uses no floats. |
| abort, exit | trap |
| files | one in-memory "file" (the bytecode blob, `be_fopen` of any name) |

Sizes, standalone `-Os` objects with our libc and libgcc (text includes rodata) [D]:

| build | text | data | bss |
| --- | --- | --- | --- |
| core with parser, all libraries | 105,789 | 28 | 32 |
| core without parser (bytecode only) | 79,550 | 28 | 32 |
| without parser, without `bytes` (fewest libraries: base, list, map, range, string basics) | 65,254 | 28 | 32 |

Parser, lexer and code generator are 25 KB. The packed fixture (no parser, no bytes, plus module code, diagnostics and 3.5 KB of
bytecode blobs) is a 90 KB `.dkm`; its load took no more than the 96 KB arena plus 12 KB for an own C stack (see 4).

## 3. Bytecode portability [D]

`be_bytecode.c` writes every integer byte by byte, little endian, and the header holds a size byte (is `int` 8 bytes, is real 8
bytes) and a version (4). So host bytecode (arm64, 64-bit pointers) loads on the big-endian ColdFire when the two builds agree on
`BE_INTGER_TYPE` and `BE_USE_SINGLE_FLOAT`: checksums of three lengths equal the host's. Three traps:

- The bytecode is tied to the **built-in set** of the compiling VM: a VM with fewer built-ins refuses it ("inconsistent number of
  builtin objects"); builtin indices are not remapped. The workbench compiler must register the same libraries and natives in the
  same order as the device.
- The loader checks counts and the global table, **not operands**: a hostile `.bec` can index registers and constants out of range.
  Shipping bytecode means trusting its producer or writing a verifier; shipping source needs the parser on the device (+25 KB) and
  gives safe code.
- Our data check refuses address-like words in module data; the blobs are stored xor 0xA5 and decoded in `be_fread`.

## 4. Device run [D]

Fixture `test/berry-spike` (tool module, `tick` runs one `generate` per UI pass, 20 passes for each length), `dk:dev` on dt2, DSP
`link`, log through `digikit/debug`. Berry runs on a 12 KB C stack of its own (assembly stack switch); high water mark **1.1 KB**.

| length | VM insns / pass | guest insns / pass: fresh pass (phase 0), drift passes | arena peak | GC runs / 20 passes |
| --- | --- | --- | --- | --- |
| 16 | 1,564 | 737 k, 250-280 k | 21.0 KB | 3 |
| 64 | 5,986 | 2.31 M, 750-880 k | 22.8 KB | 4 |
| 128 | 12,868 | 4.92 M, 1.38-1.63 M | 25.2 KB | 3 |

- Guest instructions come from `DIGI_WRITE_WATCH` on a marker word the module writes before and after each pass (event `ic`), with
  interrupts masked during the pass (SR 0x2700, works: the UI task is in supervisor mode) so the DSP-link handler (about 56 % of
  the CPU) is not in the count. Only 47 of the 60 passes were logged by the watch in the run window; phase means are over 2 to 5
  passes. Unmasked, the same pass takes 1.5 to 2 times as many instructions and 9, 28 and 55 blocks (6, 18, 37 ms) of emulated time.
- About **240 guest instructions per VM instruction**, far above what a bytecode VM should need. Not explained: word-wise
  memcpy/memset changed nothing (under 1 %); the allocator is called about 20 times a pass. Suspects: call frames and the
  exception used to end every range loop. [O] profile before judging.
- Results equal the host's for every length; the arena is empty after `be_vm_delete` (mallocs = frees).
- The spike's own first bug (popping two Berry stack slots after a call with no arguments) gave wrong patterns and bad frees; it was
  ours. It shows how easily the C side of the API goes wrong.

## 5. Runaway scripts [D]

Berry has two hooks: `debug.sethook` (line, call, return; needs `BE_USE_DEBUG_HOOK`) and the observability hook
(`be_set_obs_hook`, `BE_USE_PERF_COUNTERS`): `BE_OBS_VM_HEARTBEAT` every 2^(S-1) instructions (`BE_VM_OBSERVABILITY_SAMPLING`
S = 8, so 128), GC start/end, stack resize, malloc failure. The hook counts heartbeats and calls `be_raise` over budget.

| script | outcome |
| --- | --- |
| `while true end` | stopped after 2001 heartbeats (256,088 VM insns), `budget_error`; VM deleted, arena back to 0 |
| unbounded recursion | Berry's own `stack overflow (maximum stack size is 2000)` after 2,992 insns; peaked at 65.9 KB of heap (the Berry stack), so the arena must hold that or `BE_STACK_TOTAL_MAX` be lowered |
| loop that fills memory | 2 allocation failures, exception, 9,242 insns, peak 91.5 KB of 96 KB; VM deleted clean |

After each, a fresh VM ran the generator and produced the host pattern. The hook costs one call per 128 instructions; its price
was not measured. A compile-time refusal of `while` is not needed.

## 6. Follow-up: where the instructions go, and how low they get

Same fixture, device (DT2, DSP `link`), method and three lengths as section 4 (guest instructions between the two mark writes,
interrupts masked, `DIGI_WRITE_WATCH` on the mark); each cell is the median over 3 to 6 complete 20-pass groups (the module now
loops the three length stages, and the mark sits in the first word of the module image so the watch address is the same for every
build). The numbers repeat exactly from run to run (same code, same instructions). Marks: [D] measured once, [O] open.

**Pass types.** The script's `loop` is 4, so every fourth pass is a fresh one (`phase == 0`: `none()` plus `density` = 6 `add_one`
calls) and the three between are drift passes (one `remove_one`, one `add_one`). Section 4 timed only pass 0 of 20 as "fresh"; the
means below are over all 20 passes.

### 6.1 Build as the maintainers do (coc tables) [D]

`tools/coc/coc` (Python, run from outside its folder with paths as arguments) reads `src/` and writes 23 headers (`be_const_strtab*.h`,
`be_fixed_*.h`, `be_const_bytes*.h`) into a folder that must sit beside `src/` as `generate/` (Berry's sources include
`../generate/...`); `BE_USE_PRECOMPILED_OBJECT 1`. The three patched files of section 1 are **not needed**: the lexer keyword table,
`be_vtype2bstring` and the undefined library compile and run as shipped, and the host output equals the first spike's (patterns and
checksums for 16, 64, 128). What was still needed:

| need | why | what |
| --- | --- | --- |
| `be_module_table`, `be_class_table` | the `default/` folder of the Berry repository (which we did not fetch) defines them | 3 lines of our own (`stubs.c`) |
| `strstr` | the string module (on in the maintainers' conf) needs it | one line in our libc |
| `be_nfunc_open`, `be_str_format` | `m_builtin` lists `open` and `format` unconditionally; they come from the file library and the string module | build those two libraries (+22 KB), or stub both (lean build) |
| `be_class_bytes` | same table, the bytes class | build `be_byteslib.c` (+14 KB), or a 64-byte zero object (lean build; the script uses no bytes) |
| **one patched header, `be_map.h`** | `bmapkey` declares `type:8` before `next:24`; on a big-endian CPU `type` is the top byte, so every const map key word reads `0x10xxxxxx`, which the pack guard takes for an address in the flash window `[0x10000000, 0x10020000)` and refuses the module (`section .rodata.m_builtin_map_slots at offset 0x14 holds 0x10000010`). Swapping the two lines (`next:24` first) makes the word `0x00001010`. Nothing else names the order. | 2 lines |
| `no-bit-tests` for `be_strlib.c` | `format` tests a character set with a bit mask: `andil #0x00821001` followed by `tstl` is read at an odd offset as a long `0x10014a81` by the guard's every-2-bytes scan. `-fno-jump-tables` (still needed, see 6.3) is what makes GCC emit the bit test. | pragma in the wrapper |
| headers of the generated files | the generated files include `be_constobj.h` by bare name, so the Berry headers are copied beside them | build step |

So: no `.c` file of Berry is edited; one header is, because the format is not endian-neutral, and two pack-guard false positives
(a const table whose key word starts with `0x10`, and a compare mask) each refused the module at pack time. A Berry port for a big-endian CPU with a
guard like ours should carry the `be_map.h` swap; the guard could also learn to skip sections that carry relocations of the same
table, [O]. The full `.dkm` limit also matters: the runtime stages 131,072 bytes, the default build (bytes, files, string module) is
127 KB and every `-O2` variant of it is refused (138 KB with the hot files at `-O2`, 157 KB with everything).

### 6.2 Configurations, one change at a time [D]

Base `A`: precompiled tables, `-Os`, perf counters and heartbeat hook on (`BE_USE_PERF_COUNTERS 1`, sampling 8), no string hash
cache, the spike's word-wise memcpy/memset. `L0` is `A` without bytes, files and string module (stubs): the executed code is the same
and the counts are identical to the instruction (checked), so the rest is measured on `L0`. VM instructions per 20 passes (host and
device agree to 5 in 400,000): 31,285 / 119,715 / 257,350.

| configuration | guest insns / 20 passes, len 16 / 64 / 128 (M) | guest insns per VM insn, 16 / 64 / 128 | change at len 128 |
| --- | --- | --- | --- |
| spike (section 4, non-precompiled tables) | n/a (pass 0 only) | about 240 | |
| A: precompiled, `-Os`, default libraries | 6.80 / 20.55 / 41.46 | 217 / 172 / 161 | base |
| L0: A without bytes, files, string module | 6.80 / 20.55 / 41.48 | 217 / 172 / 161 | 0 |
| B: `-O2` for vm, api, string, map, vector, class, list, exec, func | 6.40 / 19.45 / 39.31 | 205 / 162 / 153 | -5.2 % |
| C: perf counters and heartbeat hook off | 6.49 / 19.47 / 39.07 | 207 / 163 / 152 | -5.8 % |
| D: string hash cache on | 6.73 / 20.50 / 41.42 | 215 / 171 / 161 | -0.1 % |
| E: word-wise `strlen`, `strcmp`, `strncmp`, `memcmp` | 6.91 / 20.93 / 42.22 | 221 / 175 / 164 | +1.8 % |
| **F = B + C (best configuration)** | **6.11 / 18.46 / 37.04** | **195 / 154 / 144** | **-10.7 %** |
| G: F with a rewritten script (while loops, step weights cached) | 4.88 / 17.62 / 36.89 | 215 / 220 / 222 (22.7k / 80.3k / 166.4k VM insns) | -0.4 % |
| M: F, a script of integer arithmetic in a `while` loop only | 9.55 / 38.12 / 76.21 (8.2k / 32.8k / 65.5k VM insns per pass) | 58 / 58 / 58 | the floor |

- **Precompiled tables** do not change the cost (A equals the spike within the noise, same VM) [D]. Their gain is the build, not the speed.
- **`-O2`** on the hot files: 5 %; `-Os` elsewhere. The code is 6.6 KB larger.
- **Counters and hook**: 6 % (about 9 instructions per VM instruction). Almost all of it is the inline `counter_ins++` and its mask test
  plus five other counters (calls, gets, sets), not the hook: the hook runs once per 128 VM instructions (an estimated 20 guest instructions,
  0.15 per VM instruction). With the counters off there is no heartbeat, so no budget against a runaway script and no VM instruction
  count; the guest-side stop would need another way (a call-depth and time check in a native the script must call, or the count on
  a path that is cheap). [O]
- **Hash cache and word-wise string helpers**: no gain. The strings are 4 to 10 bytes; the helpers' set-up costs what they save.
- **Floats**: the script does no real arithmetic (`accent / 2` is integer division in Berry; `BE_INTGER_TYPE 0` is 32-bit, reals are
  single precision) and the profile shows no libgcc float function. Berry has no integer-only switch; the soft-float helpers the VM
  references cost 1.8 KB of text. A double build would only matter for scripts with reals. [D]
- **Memcpy, memset**: already word-wise in the spike; no byte loop is among the top functions.
- **Jump tables**: `-fno-jump-tables` is required (a table in `.text` reads as code to the ISA check). Without it `vm_exec` dispatches
  with `moveq`, `cmpl`, `beq`, `bcs` per level of a compare tree (about 6 levels) instead of a bounds check, a `movew` and a `jmp`:
  an estimated 15 to 20 of the 58 floor instructions. A check that knows the GCC table layout would give that back. [O]

### 6.3 Where the instructions go [D]

`cf.profile` (PC histogram, sampled every 64 instructions in `run_fast`, DT2 `--dsp zero` on the no-DSP daemon, because the link
daemon of `dk:dev` is built without `cf-profile`), module functions named with the `addrmap` of `patchkit pack`; shares are of the
module's instructions. The sampling can alias with short loops (the 20 rows of the dispatch loop in `vm_exec` all show 3.4 %), so
read the shares to about 5 points.

| A (original script, `-Os`) | share | G (best configuration, rewritten script) | share |
| --- | --- | --- | --- |
| `vm_exec` | 40.9 % | `strncmp` | 18.5 % |
| `strncmp` | 13.1 % | `vm_exec` | 16.7 % |
| `precall` | 8.3 % | `eqnode` (map key compare) | 16.1 % |
| `_hashcode` (map) | 6.9 % | `be_newstrn` | 11.7 % |
| `str_hash` (FNV-1a) | 6.1 % | `find_conststr` | 10.0 % |
| `be_strhash` | 5.9 % | `be_strhash` | 9.6 % |
| `be_newstrn` | 5.5 % | `be_indexof` | 7.9 % |
| `be_vector_push` | 5.2 % | `be_map_findstr` | 5.2 % |
| `be_indexof` | 5.1 % | `be_eqstr` | 2.1 % |

Reading: (1) in the first row of the table `vm_exec` is 41 % and its dispatch loop (counters, heartbeat test, opcode fetch, compare
tree) is most of it; (2) what remains once the VM insns are fewer is **string handling**: about 75 % of the module's instructions in G
are in name lookup and interning: Berry looks up `item` and `setitem` by `be_newstr` on every `list[i]` and `list[i] = x`
(`be_vm.c`: `str_literal(vm, "item")`), `init` on every instance, and every method or member by a map lookup on the class chain. The
generator indexes lists on every step, so each step pays about 2 string interns. That is why G, with 35 % fewer VM instructions, costs
the same: the removed instructions were the cheap ones. (3) the floor of an integer `while` loop is 58 guest instructions per VM
instruction at best: the interpreter cannot get below the 40 to 60 range here.

### 6.4 Size, best configuration (no parser) [D]

Standalone link (our libc, arena and port, libgcc, `--gc-sections`): text including rodata 71,690 bytes, data 28, bss 68, without
bytes, files and string module (`-Os` everywhere: 65,066; with those libraries and `-Os`: 83,692). The packed `.dkm` with 3.5 KB of
bytecode blobs, diagnostics and module code is 106 KB (limit 131,072).

### 6.5 Budget for 16 tracks of 128 steps in one UI pass [estimate, O]

Clock: the main core runs at 264 MHz (bus 132 MHz, core = 2 x bus; `docs/plans/extension-model.md` section on shape LFOs, findings 07
"ColdFire instruction rate" and 08), at 1.5 to 3 cycles per instruction (finding 07): 88 to 176 million instructions a second. Not
measured on hardware here.

| 16 tracks, 128 steps | guest instructions | time at 176 / 88 M insns/s |
| --- | --- | --- |
| fresh pass (best configuration, original script, 3.85 M each) | 61.6 M | 0.35 to 0.70 s |
| drift pass (1.19 M each) | 19.1 M | 0.11 to 0.22 s |
| average over the 4-pass loop (1.86 M each) | 29.7 M | 0.17 to 0.34 s |
| the same grid with a script of 8 VM insns per step and nothing else (floor of M) | 1.0 M | 5.4 to 11 ms |
| one track, drift pass, G | 1.16 M | 6.6 to 13 ms |

A few milliseconds is 0.26 to 0.5 M instructions for the whole grid: the generator as written is 60 to 240 times over, and a loop
that does nothing but 8 VM instructions of arithmetic per step is already over. Unmasked, the DSP-link handler adds 1.5 to 2 times
in the emulator (section 4).

### 6.6 Verdict

Not a clear yes. Configuration brings 161 down to 144 guest instructions per VM instruction (-11 %); the interpreter floor is 58 and
the generator's calls, list indexes and name lookups put it at 150 to 220. Per-step logic in Berry costs 1 to 2 orders of magnitude
more than the budget of one UI pass at 16 tracks. Berry stays a **maybe** only as glue: a script of a few tens of VM instructions per
track that calls natives which do the per-step work (fill, rotate, euclid, weights as C helpers), or a script run off the UI pass.
The biggest remaining risk is that the per-step cost is in the language's model (string-keyed lookups, method calls through the
class chain, `list[i]` through a named method), not in our build.

## Risks and open points

- [D] High instruction cost per VM instruction: profiled and tuned in section 6 (161 down to 144, floor 58, string handling about 75 %
  of the rest). Per-step scripts at 16 tracks are 60 to 240 times over a few-millisecond budget.
- [D] The precompiled path (section 6.1) needs no patched `.c` file; one header swap (big-endian bit-field order) and two pack-guard false positives remain.
- [O] Bytecode is unverified: ship source (parser, +25 KB) or write a verifier.
- [O] Memory: 25 KB typical, up to about 70 KB for a recursing script unless the stack limit is lowered; the module arena is 512 KB
  shared.
- [O] Not done: hardware, DN2, sorting/strings/natives of the `ctx` API (our `ctx` here is a Berry class plus one native), `str()` and
  `format` (stubbed), several VMs.

## How to reproduce

```text
out/spikes/berry-port/host/build.sh                 # host Berry + driver (cc)
out/spikes/berry-port/host/berry_host run out/spikes/berry-port/spike.be 16 8     # script, 8 passes
out/spikes/berry-port/host/berry_host compile spike.be spike.bec                  # bytecode
python3 out/spikes/berry-port/bc_header.py bec_main spike.bec                      # C array (xor 0xA5)
sh out/spikes/berry-port/gen_wrappers.sh tests/fixtures/modules/berry-spike        # wrappers
mise run module:build -- tests/fixtures/modules/berry-spike
mise run dk:dev -- digikit/debug,test/berry-spike --device dt2 --boot --keys 'wait:9000'
mise run dk:log -- --emu --run-dir RUNDIR follow --once        # the module's MOD_LOG lines
DIGI_WRITE_WATCH=ADDR+4 DIGI_WRITE_WATCH_OUT=F.jsonl ...       # ADDR from the log line "spike mark at"
```

Section 6 (scratch under `out/spikes/berry-pre/`, all outside the tree; Berry's `tools/` and `src/` unmodified except the `be_map.h` copy):

```text
python3 out/spikes/berry/tools/coc/coc TREE/src -o TREE/generate -c conf/berry_conf.h   # run from outside tools/; then cp TREE/src/*.h TREE/generate/
LEAN=1 PRAGMA='#pragma GCC optimize ("O2")' PRAGMA_FILES="be_vm.c be_api.c ..." CONFSED='s/...PERF_COUNTERS  1/...  0/' SCRIPT=spike_s1.be \
  sh out/spikes/berry-pre/run_cfg.sh LABEL     # wrappers, bytecode, module:build, dk:dev with the write watch on the mark (0x4504584c), analysis
DIGI_EMUD_DT2=dist/bin/digi-emud-nodsp mise run dk:dev -- digikit/debug,test/berry-spike --device dt2 --boot --dsp zero --keys 'wait:1500'
mise run emu:ctl -- --run-dir RUNDIR call cf.profile enable=true && mise run emu:ctl -- --run-dir RUNDIR step 264000000
node tools/devtools/wb.mjs profile record --since-boot --run-dir RUNDIR --out X.profile.json   # PCs; names from patchkit pack's .addrmap.json
```
