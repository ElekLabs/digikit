# What stock paths do to the send amounts of a kit (DT2 1.17, DN2 1.12)

Marks: **[V]** verified here, **[D]** measured or read once, **[O]** open, **[C]** corrects an earlier claim. Nothing here is **[V]**: one run, no second check. Design that uses it: [digikit-project](../design/digikit-project.md) section 9, "Send amounts for each kit". Earlier facts: findings 64, 235, 236.

A send amount is one `u8` (0 to 127) for each track. It is in the RAM of every kit as the high byte of `Sound[i]` of the 16 Sounds (DT2 `i` 69 and 70, DN2 100). The question: what does each stock operation do to these halfwords, and which hook of ours sees it?

## Method **[D]**

Emulator, DSP mode `link`, `dk:dev` with a kept daemon. The card held `core/services/fx`, `core/services/project` and the effect `test/dyn-fx-gain` on the **master** route. So no send cell was used and fx wrote nothing into the halfwords. Markers that differ for each kit and track were written into kits 0 to 3 (and 127), and read before and after each operation. A temporary probe (not committed) counted the hooks `sound_load_exit`, `fxp_load`, `fxp_init` and the `installed` event of the project service, in call order. Kit `k` is at `*(*project_ptr + 0x10) + kit0 + k * stride` (finding 236 section 7).

## Results **[D]**

"Follows" = the destination holds the source's amounts. "Zero" = all amounts of the named tracks are 0. The same on both devices unless a line says so.

| Operation (keys or menu) | Amounts | Hooks of ours |
| --- | --- | --- |
| Pattern copy, paste (FUNC+RECORD, FUNC+STOP) | follow: the whole kit is copied in RAM | none |
| Undo of the paste (FUNC+STOP again) | the destination's own amounts return | none |
| Track preset copy, paste (TRK+RECORD, TRK+STOP) | follow, that track | none |
| Undo of the track paste (TRK+STOP again) | return | none |
| Track preset clear (TRK+PLAY) | zero, that track | **none** |
| Undo of the track clear (TRK+PLAY again) | return | none |
| Sequence clear (FUNC+PLAY); DT2 only: track sequence copy, paste, clear in grid recording | untouched | none |
| SETTINGS > PATTERN > CLEAR > KIT DATA | zero, the kit | `fxp_init` x1 |
| SETTINGS > PATTERN > CLEAR > WHOLE PATTERN | zero, the kit | `fxp_init` x1 |
| SETTINGS > PATTERN > RELOAD FROM PROJ > KIT DATA | zero, the kit; the loader runs **in place** | `sound_load_exit` x16, then `fxp_load` |
| Pattern reload from the temporary save (FUNC+NO) | zero, the kit; in place | `sound_load_exit` x16, then `fxp_load` |
| Track sound reload (TRK + TRIG n + NO) | zero, that track; the loader runs on a **scratch kit** | `sound_load_exit` x16, then `fxp_load` |
| Load Kit from the +Drive | zero, the kit; the loader runs on a **scratch kit** | `sound_load_exit` x16, then `fxp_load` |
| Load preset from the +Drive into a track | zero, that track | `sound_load_exit` x1 |
| Opening the Load Preset list (DT2: preview) | untouched | `sound_load_exit` |
| LOAD PROJECT | zero, all kits (0 to 3 and 127 read) | for each of 129 kits `sound_load_exit` x16 then `fxp_load`; then `sound_load_exit` x128 (sound pool); then `installed` |
| CREATE NEW project | zero, all kits (0 to 3 and 127 read) | `fxp_init` x1, then `installed` |
| Save project, Save Kit, Save preset | untouched in RAM; **no byte in a stock file** | no fx hook; the project service takes the project save |

`installed` comes after all loads of a project.

**Stock files hold no amount.** Each save was made twice into the same slot with other amounts in all of the marked kits, and with one stock halfword (Sound index 30) changed as a control. The card was compared sector by sector. Project save: the slot file and the mirror slot file differ in the 2 control bytes only. Save Kit and Save preset: the file differs in the 2 control bytes only. Other differences were in the digikit store, not in a stock file.

## Corrections **[C]**

- Finding 236 sections 7 and 8 call FUNC+NO the undo of a paste. The screen says `Ptn reloaded from Temp`: it is the pattern reload from the temporary save, and that is why it runs the stock loader. The undo of a paste is the paste key again (`Undo Pattern PASTE`). It copies the kit in RAM and runs no hook, so our halfwords return too.
- FUNC+PLAY on the main screen clears the sequence (`Cleared 1 sequence!`), not the pattern.
- Finding 236 section 7 (G2) says that the initialiser runs for every kit at CREATE NEW. The `fxp_init` hook ran once with an array, and every kit read held zero amounts.

## A new project against a power-on **[D]**

Counters of fx read when the project service reports `installed`, on both devices, with the same kind of temporary probe. `NINIT` counts `fxp_init`, `NLOAD` counts `fxp_load`. The values are the change since the last `installed`.

| Case | `NINIT` | `NLOAD` |
| --- | --- | --- |
| Restart that boots a saved project (no send entry) | 0 | 0 |
| CREATE NEW, also after a clear kit, a save-as and a clear of the slot in the same session | moved (a clear kit since the last `installed` adds to it) | 0 |
| MANAGE PROJECTS > CLEAR of the current slot | moved by 1 (more after a clear kit) | 0 |
| A clear kit, then a save or a save-as | no `installed` | |

- The restart is the runtime's `dkrt_restart` with `DKRT_SAVE_MODE` 3 (the arena goes into the boot record), the emulator's soft reset and a cold boot. It is not a hardware power cut. The project came back: a stock halfword written before the save of the record was there, and the slot was the same. The stock decode runs before the services attach (finding 235), so no hook sees it.
- CLEAR of the current slot writes "NEW PROJECT" into the slot. The kits in RAM did not change: the marked amounts stayed.

## The caller of the kit loader **[D]**

A temporary probe copied the stack at `fxp_load`. The return address of the kit loader is 52 bytes above the stack pointer at the hook, for both operations on both devices. Both run the loader on a scratch kit.

| Operation | DT2 1.17 | DN2 1.12 |
| --- | --- | --- |
| Track sound reload | `0x400485c4` (in `0x400484dc`) | `0x400447a8` (in `0x400446c2`) |
| Load Kit from the +Drive | `0x401331e0` (in `MmcFs::vfunc_28`) | `0x401315c6` (in `MmcFs::vfunc_28`) |

On DN2 the loader also ran between a Save Kit and the Load Kit list; the next section names the step.

## The Load Kit list reads kit files **[D] [C]**

DN2 1.12 and DT2 1.17, DSP mode `link`, two kit files saved, then the Load Kit list opened, scrolled and left, and a kit loaded. PC probes on `MmcFs::vfunc_28` and the kit loader, with the return address of each call; the live kit's amounts of tracks 1 to 3 and the assignment hook's count (`NFILE`, a counter the hook had then) read after each step.

| Step | DN2: reads (caller of `vfunc_28`), amounts, count | DT2: reads, amounts, count |
| --- | --- | --- |
| marked, first Save Kit | 0; marks; 0 | 0; marks; 0 |
| second Save Kit (a file is in the list) | 6 (`0x400f80be`); **0**; 6 | 0; marks; 0 |
| list open | 2 (`0x400f80be`); **0**; 8 | 0; marks; 0 |
| scroll down, up | 6, 4; **0**; 18 | 0; marks; 0 |
| left without loading | 0; **0**; 18 | 0; marks; 0 |
| load a kit | 1 (`0x40089d1a`); 0; 25 | 1 (`0x4008fd98`); 0; 1 |

A pattern reload from the temporary save (FUNC+NO), on both devices: no `vfunc_28`, no assignment, the count stays, `fxp_load` moves by 1 and the kit gets the amounts of the part (none saved here: 0).

So on DN2 the return address of the loader inside `vfunc_28` is no sign of a load: `vfunc_28` is slot 4 of `KitLibrary`, which the list (`FUN_400f8082`, the kit's name), rename, tags and SysEx also call. Opening the list reset the live kit's amounts to the device amount with nothing loaded. DT2 shows names without reading the files.

**The assignment.** `FUN_40031cd6` on DN2 and `FUN_40036bfc` on DT2, `f(KitActive, kit)`, copy the whole kit object over the live kit. Static callers, four on each device: the two Kit Load jobs with one kit (DN2 `0x40089bd6`, `0x400846f2`), the job that copies it to all patterns (`0x4008474c`, the assignment for the active one, a plain copy for the others) and the SysEx kit load (`0x400d72c0`, which reads the file with `vfunc_28` first). The job that copies it to all patterns is KIT MANAGER, LOAD TO EMPTY ("LOAD TO ALL EMPTY PATTERNS?"; DN2 `0x4008474c`, DT2 `0x4008e9ea`): for each of the 128 patterns that is empty, it assigns the kit for the current pattern and copies the kit object (DN2 `0x5d71` bytes, DT2 `0x5574`) into each other one (`jsr` at DN2 `0x4008482e`, DT2 `0x4008eb3a`, the kit number in D2). **[D]** Run on the emulator on DN2 1.12 and DT2 1.17 (`track-send-kit.device.test.ts`, "a kit loaded to all empty patterns"): the copy hook marks kit `D2`, and the kit of pattern A02 gets the start amount. LOAD KIT TO PATTERN asks only to confirm (DN2 1.12, screen), and loads into the current pattern. The fx hook is right after its copy (DN2 `0x40031d1a`, DT2 `0x40036c40`; see below). A kit reload runs the loader in place and does not reach it.

**The destination. [C] [D]** (read from the image bytes, DT2 1.17, DN2 1.12 and DN2 1.11). An earlier reading took `0(SP)` at the copied-path exit (`lea (0x10,SP),SP`) for the destination. It is not: it is the object that `KitActive` vfunc `0x34` returned last, read after the copy, so a pattern change from another task during the copy would name another kit. The copy's own argument slot is popped by `lea (0x20,SP),SP` and overwritten by the later calls; no register keeps it, and `4(SP)` at the exit is `KitActive`. The destination is still `0(SP)` when the copy returns, at DT2 `0x40036c40`, DN2 `0x40031d1a`: `movea.l (A2),A0; clr.l -(SP); move.l A2,-(SP)` (6 bytes, `20 52 42 a7 2f 0a`, the same on the three images). The copy is the plain memory copy (DT2 `0x40136388`, DN2 1.12 `0x40134770`, DN2 1.11 `0x40134490`), which reads its argument slots and writes none. The function has one entry; the early return (`beq.w` when `KitActive` has no kit) branches past the site, and no branch targets it. The fx hook is there: every path that copied passes it once. It no longer is at the exit. A pattern change in the middle of the copy was not produced or tested.

**Confirmed on the emulator. [D]** DN2 1.12 and DT2 1.17, DSP mode `link`, PC probes in `fxp_assign` (after its `bsr` to the mark) and on the path of `fxp_load` for an array that is not a project kit, reading the two kit sets (temporary, not committed).

- A Load Kit with pattern A01 live marked bit 0, and one with A02 live marked bit 1 and no other; `0(SP)` was the live kit object both times (measured with the hook at the exit; the hook at the copy is covered by `track-send-kit.device.test.ts`).
- The loader runs of those loads took the path for an array that is not a project kit (a scratch kit) and set no bit in either set.
- With the Load Kit list open, scrolled down and up, and left, `fxp_assign` did not run and both sets stayed empty. On DN2 the list read kit files with the loader on the scratch kit; DT2 ran no loader.

## A project load against the fx pass **[D] [C]**

DT2 1.17, DSP mode `link`, the flow of `project-values.device.test.ts` (LOAD PROJECT), with a temporary probe (not committed) in the project pass of fx. It recorded, for each pass that had something: the kit bits that the pass took, the events of the project service, `NINIT` and `NLOAD`.

- The loads of one project run over many UI passes: the passes took 9, 10, 10, 10, 10, 10, 10, 9, 10, 10, 5, 5, 10, 10 and 1 kit bits (129 in all).
- `installed` came in the pass after the last of these. **No kit bit waited at `installed`.**

So the start value rule of [digikit-project](../design/digikit-project.md) section 9 ("the loader ran on kits of this project: their bits still wait") does not hold for LOAD PROJECT. At the passes before `installed` the part in the image is not yet the part of the loaded project. With the rule as written, a Clear kit and then a load of another project moves `NINIT` and leaves no bit, so fx would write nothing and the loaded project would keep amounts from the project before it. The design now keeps what stock did last (loaded or built) instead. The pass order was not recorded on DN2; its outcome was (`services/fx/tests/send/send-amounts-project.device.test.ts`, emulator, DN2 1.12: a clear kit and then a LOAD PROJECT gives the loaded project's amounts).

After a confirmed CLEAR the screen is the main screen, and SETTINGS opens the CLEAR menu again (DT2 1.17 screen shots).

## Not measured **[O]**

- An undo of SETTINGS > PATTERN > CLEAR: none was found (the same menu command clears again).
- A command that copies one kit onto another without its pattern: none was found. The kit manager works on +Drive files.
- Import from another project, SysEx receive, a hardware power cut.
