# Extensibility: Phase 0 facts (readers of the row tables, row pointers, park facts, hook map)

Facts gathered before the extensibility plan (`docs/plans/extensibility.md`) touched an image. Images: DT2 1.17, DN2 1.12, Syntakt 1.42. Static only: cfdb databases, `tools.coldfire.fw`, raw image bytes, the port files and our sources; no emulator or device run. Marks: **[V]** a second agent checked against image bytes, **[D]** read once, **[C]** corrects an earlier claim, **[O]** open. Sources, all under `out/runs/extensibility/`: `facts-readers.md` and `-verify.md`, `facts-readers-2.md` and `-verify.md`, `facts-row-pointers.md`, `st-park-facts.md` and `-verify.md`, `hook-map.md` and `-verify.md`, `size-baseline.md`, `phase-0-1a-gate.md`. Reproduce a ColdFire line with `FW_IMAGE=<dt2-1.17|dn2-1.12|st-1.42> uv run python -m tools.coldfire.fw disasm ADDR`.

Reader set: functions with a data reference into the `cf.param.data.*` or `cf.machine.data.*` ranges, plus the function holding each `cf.param.*` or `cf.machine.*` code anchor (78 on DT2, 81 on DN2, 79 on Syntakt). A "reads" claim names a chain of call edges to a reader. Virtual and function-pointer calls are not edges, so jobs and callbacks were followed from their registration sites.

## 1. Tasks and priorities

- **[V]** A higher priority number is more urgent: `task_create` stores the list pointer at `0x47db3f24 + prio*4`, and the scheduler walks down past empty lists. The UI task is p6 on all three devices (entries DT2 `0x400337ba`, DN2 `0x4002ed34`, Syntakt `0x4000abd6`).
- **[V]** The MIDI input task is p7, above the UI task (entries DT2 `0x4011f08e`, DN2 `0x40120a02`, Syntakt `0x40103e0a`).
- **[V]** BgWorker and the console task are p2 on all three devices. DT2: BgWorker entry `0x400f0df2`, console `0x400caff0`.
- **[V]** The Ob workers (Automation p5, Request p4, Rpc p4) and MidiAsync (p3) exist on all three devices; their priorities, TCBs, wait objects and entries were re-read from the pushes before each `task_create` call. DT2 TCBs: `0x44e4afd4`, `0x44e4af60`, `0x44e4aeec`, MidiAsync `0x44e15c34`.
- **[V]** SampleLoaderBgWorker (p3) exists on DT2 (TCB `0x43176e38`) and DN2 (TCB `0x42c6e224`). Syntakt has no SampleLoader string or function.

## 2. Who reads `param_rows` and `machine_types`

| Context | Priority | Reads rows | Mark |
| --- | --- | --- | --- |
| UI task | 6 | yes (views, setters, accessors) | [V] |
| BgWorker jobs (project load, save, clear, paste; kit and sound load) | 2 | yes, both tables | [V] |
| Console task (`#PLAY_PATTERN` to project load) | 2 | yes; DT2 chain `0x400caff0` to `0x400da368` and to the permit reader | [V] |
| Ob workers, through the callbacks the UI task registers | 5, 4, 4 | yes on all three devices. The worker bodies reach no reader; the plugin handler does (DT2 `0x400d45c4`, 8 readers by call edges; DN2 10; Syntakt 10) and the rpc handler does (DT2 `0x40135012`, 4; Syntakt 3) | [V]; [C] of the first pass, which stopped at the worker body |
| MidiAsync jobs | 3 | yes on all three: DT2 invoker `0x4012381c` reaches the row copy `0x400da368`; DN2 `0x401251c4` reaches `0x400dc154`; Syntakt `0x401081e4` reaches `0x400a65d2` | [V]; [C] of the first pass |
| SampleLoader jobs | 3 | DT2 yes: the ReloadAllSamples job runs the row reader `0x400da03c` in the SampleLoader task. DN2 no: the getter has one caller, an idle test, and no enqueue site. Syntakt: no such worker | [V]; [C] of the first pass |
| MIDI input task | 7 | yes on all three. The control-change handler reaches the parameter row copy and the permit reads (DT2 `0x4011f5c4`, 5 readers; DN2 `0x40120f38`, 6; Syntakt `0x40104258`, 8). The system handler reaches the permit read only | [V]; [C] of the first-pass claim that nothing above the UI task reads `param_rows` |
| Engine p8, intro p7, progress p6, the other p5 tasks, idle | | none found from the entry; their job tables and callbacks were not traced | [O] |

- **[C]** The DN2 rpc handler is `0x401333fa`; `0x401333a0` is its 90-byte getter.
- **[C]** `set_kit` (DT2 `0x40036798`) is a track-mute and active-settings setter. It counts as a reader only through its call to the permit reader.
- **[C]** "The MIDI input task cannot be parked" is better said as "a park check does not hold against it". The task does block on a semaphore, but it is woken by input and preempts the UI-task writer mid-write. Who posts to it (an interrupt or a lower task) is **[O]**.
- **[V]** The MIDI input reads are gated at run time (DT2: a flag at `0x429368f2`, and a project being present). These are reach claims, not "always executes".
- **[O]** Syntakt: a second plugin registration was not looked for. Three MidiAsync invokers reach readers only through a literal hop (DT2 `0x40122c32`, DN2 `0x401245da`, Syntakt `0x40107660`); the verdicts do not need them.

## 3. Interrupt-level readers

- **[V]** The machine permit reader is reached from `vector_191_handler` on all three devices:
  - DT2: `0x4002dd0c` to `0x4002d438` to `0x400da514`;
  - DN2: `0x40025e36` to `0x4002549c` to `0x400dc2fe`;
  - Syntakt: `0x400a38ce` to `0x400a321a` to `0x400a64f2`.
- **[C]** DT2 has a second interrupt-reached reader that the first pass omitted. `0x400da5ba` reads a 16-long table at `0x4020f0e8`, reached through `0x4002d438`. The table starts 2 bytes before the end of the 28-byte permit table (`0x4020f0ce..0x4020f0ea`). It is indexed by permit bit, not machine type, and no port anchor names it. No DN2 or Syntakt equivalent was found.
- **[V]** On DN2 the `mf_frametype` hook site `0x4002757c` (bytes `10 28 0d8c 48 80`) lies inside `vector_191_handler` (`0x40025e36..0x40027bd4`). The pattern occurs once in the DN2 image and not in DT2 or Syntakt. The hook source reads the registry words and the row's `O_OWN` and `O_CLONE` with no mask and no call (`services/machines/dks/src/hooks-dn2.s:233-253`).
- **[V]** No reader of `param_rows` is in the reach of any vector handler on any device. Limits: handlers installed through variables and RAM-stored function pointers are not followed, and the 27 indirect `jsr (An)` calls in DT2's vector 191 handler are not resolved **[O]**.
- **[V]** Vector 191 is at interrupt level 5 on DT2 and DN2 (finding 04; not re-measured here). The Syntakt level was not checked **[O]**.
- **[V]** Syntakt's `0x400a313c` (`track_type_store`) is also reached from the vector 191 handler. It stores the type byte and reads no row.

## 4. What the row pointers point into

All **[D]**: one agent read our sources (`services/machines/src`, `services/fx/src`, `services/rows/src`); no second agent, no image-byte check.

- **[D]** No field of a `machine_types`, `param_rows` or `page_rows` row points into module memory. Every name, short name, title and descriptor string is copied into service buffers at attach (`copy_text`: `services/machines/src/registry.rs:84-95`, `apply.rs:104-105`, `:143-148`). Numeric fields are copied by value; template words are firmware pointers.
- **[D]** Module addresses appear only as click and native-page callbacks stored in the service's own tables (`Slots`, `PageTable`), not in row fields.
- **[D]** Row pointers into service memory exist: machine `d_long`, `d_short`, name and short; names-table long and short; parameter name and short; DN2 page row name and title; the fx parameter and page rows.
- **[D]** A machines service `stop` clears only words 0 and 1 of the machine rows (`services/machines/src/machines.rs:303-310`). A MISSING placeholder row keeps `O_SNAME` and the names-table long and short pointing into the freed `RegState`. Reachable with a plain unload and a held number; reachability on a reload is **[O]**.
- **[D]** DN2 page rows point at `RegState.empty_rep + 12` when free and are not reset at `stop`, so they dangle between stop and the next `start_in`, and for good after a plain machines-service unload. Whether the firmware reads the name of a free page row is **[O]**.
- **[D]** Parameter rows and fx rows do not dangle: they are reset to platform memory at consumer detach, which precedes service stop. The fx page rows themselves are a service static (`services/fx/src/fxpage/table.rs:207`).

## 5. Park facts

- **[V]** DT2 and DN2 port files hold `cf.rtos.value.bgworker.{tcb,cell}` and `console.{tcb,queue}` (DT2 `0x43172de4`, `0x44f37090`, `0x4039be58`, `0x403a0eac`; DN2 `0x42c6a1d0`, `0x44648930`, `0x40386e48`, `0x4038be9c`). `ports/fw/rtos.toml` lists `devices = ["dt2","dn2"]` for the four.
- **[C]** `PARKS_MAX = 4` is at `runtime/core/src/rs/src/package/loader/install.rs:86`. Two entries are used.
- **[V]** Syntakt has no park rows, so `Gate.parks` is `None` and a task-context site answers `E_IMPORT`.
- **[V]** Syntakt BgWorker: TCB `0x43c09758` (literal at `0x400bddc2`), cell `0x444e23dc` (literal at `0x400bde28`). Both existing BgWorker rules match Syntakt uniquely; only `devices` lacks `st`. The waiter word is at object + 0x18, as on DT2.
- **[V]** Syntakt console: creator `0x4008226a` (hash `e2eb112a..`, unique; the DT2 and DN2 hashes differ, so a per-device rule is needed). TCB `0x403cbe48` at +0x2c, queue `0x403d0e9c` at +0xe; waiter at queue + 0xc, `made` at +0x14. Creation is gated on bit 0x20 of `0x4029a778`.
- **[C]** The first pass said the Syntakt console wait object was not located; it is the queue `0x403d0e9c`.
- **[V]** No loader change is needed: `park.rs` reads four names from the port file and a missing name gives `E_IMPORT`.
- **[O]** Whether Syntakt's two task-context hooks (`gain_index` in `FUN_40097b08`, `track_type_store` in `FUN_400a313c`) run in BgWorker or the console task. The console entry reaches `FUN_400a313c` by direct calls through coarse function boundaries (weak evidence); BgWorker reaches neither by direct edges. Needs an emulator or trace check.

## 6. Hook map of machines and fx

- **[V]** Machine entries: DT2 13 (8 hooks, 5 patches) and 2 DSP fills; DN2 16 (12 hooks, 4 patches) and 1 fill. All 36 machine and fx site addresses in the map equal the port files.
- **[C]** Distinct firmware sites: DT2 11; DN2 14, not 13 (three patches share one site on each device).
- **[V]** The list getter (DT2 `0x40052a08`, DN2 `0x4004d8b6`) has exactly 3 callers on each device. Its static vector is private to it (DT2 `0x4099ccd4`, DN2 `0x405cdfb0`), built once from a stock table of 7 longs (DT2) or 5 (DN2), and returned as a fresh copy.
- **[V]** The DT2 helper `FUN_40052b5e` frees the returned copy with operator delete and does not cache it. Operator new is thunk `0x4011e954` on DT2 and `0x401202c8` on DN2 (468 B each).
- **[C]** The DN2 getter has no sort; only DT2 sorts (comparator `FUN_400529a6`, rank hook in `FUN_40052210`).
- **[V]** The list entries (alloc, vector end, buffer end, buffer, copy, and rank on DT2) all steer this one private build.
- **[O]** Not byte-proven: the boot-time constructor call, a failed allocation, and that DT2's helper steps to neighbours by the order and length of the vector.
- **[V]** Seven machine hooks reference only the core/rows registry (`DKRT_MF_TAB`): DT2 `clone.5`, `param_code.args`; DN2 `group`, `type_reader.load`, `owner_type_load`, `frametype`, `param_code.map`. The other 13 hook entries (DT2 6, DN2 7) call service code or, for DT2 `list_rank_insert`, read a service static.
- **[V]** `type_reader` has 41 callers and 9 identity anchors on DN2; `page_desc` has 18 callers on both devices.
- **[D]** The contexts of `group`, `type_reader.load` and `owner_type_load` are `task` only as the safe class; they are not traced to one task.
- **[V]** fx: 9 hooks with the same names on DT2 and DN2, none on Syntakt.
- **[C]** None of the nine fx hooks calls service code. The five page hooks read service statics, and `page_desc` also calls the stock accessor for the send row. The three kit-tail hooks read and write service statics. `sound_load_exit` only increments a counter.
- **[V]** Syntakt: no service hook of machines or fx; the flashed machine hooks are `dispatch`, `gain_index` and `track_type_store`.

## 7. Size baseline and the Phase 1a gate

- **[D]** `patchkit size` runs on main `0fb30114c` for all three devices (set `device`). Stored container headroom against the 2,096,640 B limit: DT2 541,152; DN2 129,600; Syntakt 52,768. This is flash container headroom, not free `cf.expansion` RAM (finding 161).
- **[D]** Phase 1a gate (lane `package-from-need`): unit tests of `dkrt-tables`, `dkrt-test-support`, `dkrt-lifecycle` and the runtime pass; `core/runtime:test-assembly`, lint, layers and `patchkit:objects-check` pass.
- **[D]** Phase 1a objdiff: service objects have identical code. The package object differs in the expected lifecycle functions and renames. The resident object differs in 4 functions by relocated constants only, which is constant-pool reordering.

## 8. What the facts decide

1. Readers cannot be paused before a row write: the p7 MIDI input task, the interrupt readers, the Ob workers and MidiAsync are outside any useful park list (sections 2, 3). The plan pauses no reader.
2. Every write of `machine_types` and `param_rows` must be masked and publish the row last, because p7 and interrupt code can run between any two instructions of the UI task (sections 2, 3).
3. A module's memory may be freed at unload with no wait, because no row field points into it (section 4, **[D]**). The plan enforces this with a pointer-range check in host and debug builds, not with this reading alone.
4. A service stop is the one case where rows point into memory about to be freed; today it leaves dangling pointers (section 4). The table owner rewrites those rows to platform-owned values.
5. The Syntakt park facts are needed only for the installer's task-context hook writes (section 5).
6. One hook on the list getter can replace the list entries: DT2 6 to 1, DN2 5 to 1 (section 6).

## 9. Open

- **[O]** The unparked tasks with an entry-only proof (engine, intro, progress, the other p5 tasks).
- **[O]** Interrupt handlers installed through variables, and the indirect calls of the vector 191 handler.
- **[O]** A row read through a pointer array that no anchor or data reference names would be missed by the reader set.
- **[O]** Sites outside Ghidra functions were not classified (DT2 `0x4005da60`, `0x400183ee`, `0x40104344`; DN2 `0x400dc4e2`, `0x4002db2c`; Syntakt `0x400a6724`, `0x400a6422` and neighbours). The Syntakt pair lies next to the interrupt-reached `0x400a64f2` and must be assumed interrupt-reachable until classified.
- **[O]** Syntakt's vector 191 level; the Syntakt task-hook contexts; the second Syntakt plugin registration; who posts to the MIDI input task.
- **[O]** The gap row of each `machine_types` column against what our release code writes, on all three devices.
