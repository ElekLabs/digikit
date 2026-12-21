# 229: project slot records and the save stamp, for the start check (DT2 1.17, DN2 1.12)

Marks: **[V]** verified here, **[D]** measured or read once, **[O]** open, **[C]** corrects an earlier claim. Task: sections 4 and 5 of
[the start check design](../design/project-start-check.md). **Status: the static part is read (section 1 to 3). The emulator runs of section 4 were
not made: no device-run slot came within the 60 minutes the brief allows (the heavy-run queue held 11 sessions; after 55 minutes one was still ahead, and the build and the emulator slot were still to come).** Every row of the tables in section 4 is
**[O]** until the commands there are run. Nothing below was measured on the emulator or on hardware.

## 1. Where the stamp is made **[D]** (static, both devices)

| Item | DT2 1.17 | DN2 1.12 |
| --- | --- | --- |
| Generator step (`state = state * 0x41c64e6d + 0x3039`, returns bits 16..30) | `0x401524a0` | `0x40150950` |
| Generator state, a 32-bit word (read and written only by the step) | `0x4099d688` | `0x405ce95c` |
| Stamp builder `(step << 16) \| step` | `0x401524ce` | `0x4015097e` |
| Callers of the builder | 4 (below) | 4 (the same) |
| Live-stamp writer `ProjectDataChangeInfo` (also called by the stock code a "change notification"): `*(live+8) = builder()`, then notifies with 0x80 | `0x40041c96` | `0x4003e38c` |
| Callers of that writer | `0x40041cfa` (called from `Brain`, `0x400312a0`), `loadProjectFromMemory` `0x40043f74`, `initializeNewProject` `0x400465e2`, `loadProjectFromMmc` `0x40046906` | the same four functions |

- **[C] Finding 110 section 4** says `0x40041c96` / `0x4003e38c` "is not the stamp builder". It is the one function that gives the live project a new
  stamp: it calls the builder and stores the result at `*(Project+0x10) + 8`. The other three callers of the builder (DT2 `0x401186fa`, `0x4011876c`,
  `0x4011885c`) do not store into the project; they are random-number uses (the first `0x4011xxxx` group is next to the name-entry code, likely the random name of
  the SETTINGS key in the name editor, **[O]**).
- So a new live stamp is made by: a new project, a load from the card, a load from memory, and `Brain`'s call (`0x40041cfa`, which first calls `0x40041c66`
  and calls the writer only when that returns 0; what it tests is **[O]**, it is the candidate for "an edit makes a new stamp").
- The rename callback (`0x400a1246` / `0x4009b3bc`) calls the name writer `0x40042140` and not the stamp writer. Finding 110 measured a new live stamp after a rename of the
  current project on DN2; the static path does not show it, so it comes through the notification it posts to the `Brain` path **[O]**.
- Clear (`0x4004234e`) writes "NEW PROJECT" to record+8, 5 to record+4 and the magic `0xbeefbace` to record+0; it does not touch record+0x18 (the stamp), and
  does not call a stamp function **[D]**. The listing record keeps the old stamp unless the listing refresh copies another one from the card header after the
  clear (the card write follows the reset in the job).
- Delete (`0x400f4d58`) clears the record's valid byte and erases the card slot (`0x401305ca`) **[D]**.

## 2. The generator has no seed **[D]** (static)

- The state is read and written only by the step (xref on both devices: one read, one write, both in the step). Nothing seeds it from time, the card, the
  panel or the project. Its start value is the value the image or BSS clearing gives it. It lies 0x100 bytes after the persisted settings record at `0x4099d588`
  (DT2), which is a hint that it is a plain BSS word, not part of any record that is read back **[O]**: whether the boot clears it was not read.
- The step has 20 callers on DT2 and 17 on DN2 (`ParameterSet::vfunc_7`, `ClickMenuView`, the intro task and others). So the value at the moment a project is
  made depends on how many draws came before. At every boot the intro task `0x400d1a12` draws 1 to 4 times, the count decided by the draws themselves
  (deterministic from the start value). Every later draw is a UI action (a random parameter, a random name, a menu view): the stamp of the first new project is the same in two boots only if no draw happened in between except the
  intro's, which is true on the emulator when nothing is pressed and untrue on a device whose user turns a knob or presses a key before the first save.
- The stamp is `(r1 << 16) | r2` with two 15-bit draws: 30 bits, and consecutive stamps are one LCG step apart, so two projects made in the same session never
  repeat, while two sessions that make a project at the same draw count repeat exactly **[D]**.
- What could make the emulator more repeatable than a unit: no key press and no knob touch between boot and the first save, a fixed timing of the boot (the intro
  task reads no clock, so its draw count does not depend on time), zeroed RAM when the boot does not clear BSS (hardware RAM is not defined at power-up if it does
  not), and a boot restored from a snapshot, which makes the state at the ready point the same by construction. A fair test of repeatability on the emulator therefore
  uses a cold boot without a snapshot (`dsp: 'cold'`) and presses something between the boots; a snapshot restore proves nothing about hardware.

## 3. The listing record **[V]** (finding 110 section 5), what the clear and the paste leave

A cleared slot has record byte 0 nonzero, byte 1 equal to 0 (the in-memory magic) or 1 (a header read from the card), the u32 at +4 equal to 5, the name
"NEW PROJECT" and the stamp it had before the clear (statically **[D]**; the values on the emulator are **[O]**, section 4). A project the user names "NEW PROJECT"
differs only in +4 (the record format word) if the word is 5 only after a reset; whether a header read back from the card gives the same word is **[O]**. Until
section 4 is run, the answer to "can a cleared slot be told from a project named NEW PROJECT" is: not by name, and not by stamp unless the clear changes it; the
word at +4 and byte 1 are the candidates **[O]**.

## 4. What was not run, with the exact commands

A scratch device test of the stock flows is kept at `out/scratch/slot-records.device.test.ts` (not committed; it needs `digikit/debug` only). It writes one line per step
into `$SLOTS_LOG`: current slot byte, live stamp and name, generator state, records of slots 0..6 and 0x80 (byte 0, byte 1, +4, name, stamp), and the card headers
after the writes. The facts it reads are those of `packages/workbench-core/src/data/device-facts/project-flow.toml` (`mmcfs_pointer`, `slot_table`) and
`ports/fw/project.toml` (`cf.project.value.project_ptr`, live stamp at `*(*(project_ptr + 0x10) + 8)`).

```text
# build what the half needs (cached tasks), once per device
node tools/nx/nx.mjs run core/services/project-tests:test-device--project--dn2 --command=true
node tools/nx/nx.mjs run core/services/project-tests:test-device--project--dt2 --command=true
# copy the scratch file to services/project/tests/zz-slot-records.device.test.ts, then, per device
DIGI_DEVICE=dn2 DIGI_PATCHKIT_LIVE=1 DIGI_EMU_DSP=zero SLOTS_LOG=out/scratch/dn2.log \
  DIGI_DECLARED_ARTIFACTS=pack:debug,port,port-test,wasm DIGI_DECLARED_PATCH_SETS='*' DIGI_RECORD_PATCH_SETS=emulator \
  node tools/devtools/emu-slot.mjs -- pnpm --filter @digi/regression test:runtime ../../services/project/tests/zz-slot-records.device.test.ts
# generator after two boots: the same with SLOTS_MODE=boot
```

| Question | Result per device | Mark |
| --- | --- | --- |
| 1 Clear one and several: stamp in the list, on the card, after a restart | not run | [O] |
| 2 Rename non-current and current, load, save: where the stamp changes | not run (statically: only the load writes a live stamp; the save copies it into the header) | [O] |
| 3 Fields of a cleared, a never used, a deleted slot and a project named NEW PROJECT | not run | [O] |
| 4 Paste: name and stamp of the destination | not run (statically: a copy of the whole record, both are the source's) | [O] |
| 5 Generator value after a cold boot, two boots, stamp of the first new project | not run | [O] |
| 6 Listing complete when the first UI pass of our services runs | not run | [O] |

## 5. What only hardware can show **[O]**

The power-up contents of the generator word if the boot does not clear BSS; the draws a user makes before the first save; whether the card's header
write in a clear job is cut by a power loss between the reset and the card write (the emulator never loses power in the middle of a job).
