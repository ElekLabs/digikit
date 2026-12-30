# Module fx values kept outside the stock files: what the firmware does to the kit's effect array (DT2 1.17, DN2 1.12, static)

Marks: **[V]** verified here, **[D]** measured or read once, **[O]** open, **[C]** corrects an earlier claim. Nothing here is **[V]**: no second check yet. Sections 1 to 6 are read from the images
(`fw.py`, the saver and loader tables read from the image bytes); section 7 is one emulator run (checks G1, G2 and G5), section 8 a second one (write watch, card trace) on the undo of a paste. Design that rests on it: [digikit-project](../design/digikit-project.md) section 9. Earlier facts: findings 61, 64, 65, 110, 200, 230, 235.

Question: if the fx service keeps all its data in the project's `.dkp` (no digikit bytes in kit or project files, not even spare ones), does stock code ever write our halfwords of the RAM
fx arrays to a file, and which stock paths rebuild a kit after our install?

## 1. Does stock serialise our halfwords? **[D]**

- **One saver.** The Fx array saver (DT2 `0x400daf98`, DN2 `0x400dcf34`) has one caller, the kit saver (DT2 `0x400dbdca`, DN2 `0x400ddfa8`). The kit saver has 8 callers on each device: the project container (DT2 `0x400df66c`, the
  one `0x40030c9c` autosave and boot snapshot and the project save use), the pattern's kit container (`0x400437a2`), the kit container (`0x400e2e9a`, `0x400e2faa`), Save Kit through `MmcFs::vfunc_29`
  (`0x4013321e`), and the callers `0x400354f8`, `0x40035770`. So project save, the temporary (mirror slot `0x80`) save, Save Kit, pattern-kit export and the SysEx kit container all pass the one table.
  "No other caller" rests on the caller list; a loop over the kit object that copies the array without the saver would not show there **[O]**.
- **Saver tables** (read from the image): the Fx saver reads array indices 0 to 69 (70 `u32` positions, `0x40213880` on DT2, `0x401fd160` on DN2; the two tables have the same contents) and writes each to record
  halfword `4 + 2 * position`. Indices 0 to 24 all have position 0, written in table order, so **position 0 holds Fx[24]** and the stock loader puts it back into Fx[0]. Indices 25 to 69 map to positions 1 to 44 (one
  permutation). The spare bytes `+0x60 .. +0x98` are never written (the saver clears 4 bytes at `+0x9c`, copies the tail `u32` at array `+0x8e` (DT2) / `+0xca` (DN2) to `+0x98`).
- **Leak (the quirk).** DT2: our values sit at Fx[1..24] (`value_indices`); the saver sends **Fx[24], the 24th value (row 3's MIX), to record `+4`** where stock reads it back into Fx[0] and nothing uses it. Fx[1..23] are overwritten
  by later table entries and never reach the file. Fix: take index 70 (DT2 array has 71 halfwords; the saver stops at 69; the loader never writes it; the init zeroes it; today it is our mark) for the value that sits
  at 24 and leave Fx[24] to stock: `value_indices` = 1 to 23 and 70. The mark goes (section 4). DN2: `value_indices` are 70 to 93 and the mark is 100: **no leak** (the saver stops at 69).
- **Loader** (DT2 `0x400daf54`, DN2 `0x400dcef0`): writes Fx[0] and Fx[25..69] only (46 table entries) and the tail `u32`. It never writes our indices (DT2 1 to 24 and 70, DN2 70 to 100): that is why finding 235 saw our values survive a stock load.
- **Spare halfwords when nothing writes them [D].** The saver never writes `+0x60..+0x98`, so a record holds what its buffer held. A card save serialises into one of two cached slot images that are reused without clearing
  (finding 230 section 3); Save Kit and the kit containers use a scratch buffer (`FUN_4012f23a`, `thunk_FUN_4011e954(0x5800)`) that is filled by the sector read or is stale. So the spare bytes carry the last occupant's bytes: old digikit
  values from an older build travel on (no reader, never cleared by us), and none of our new values can arrive there, because nothing writes them any more.
- **Project and kit files stay readable by stock** because no digikit byte is in them. Nothing leaves RAM except through the saver table above.

## 2. The 128 kits in RAM **[D]**

- DT2: kit `k` is at `project + 0xedc61c + k * 0x5574` (project from `cf.project.fn.singleton`, `0xedc61c` and `0x5574` immediates of the kit reload `0x40044536`); 129 kits (`ArrayValueWithMirror<kit_t, kitStorage_v4_t, 129>`, finding 235: kit 128 is the scratch kit). The Fx array
  is at kit `+0x4534` (`[fx] array_off`), 71 halfwords, tail `u32` at `+0x8e`.
- DN2: the reload `0x400446c2` uses stride `0x5d71` (**odd**: the kit objects are not aligned, the Fx array of an odd kit is at an odd address; write it a byte at a time as the sends do) and an offset `0xef3750`.
  **[C]** (section 7) That offset is kit 0 plus `0x34`, the start of the 16 Sound objects, not kit 0: kit 0 is `data + 0xef371c`.
- No port anchor holds the kit base or the stride today: the install needs `cf.project.value.kit0_off` and `cf.project.value.kit_stride` (`cf_literal` in `0x40044536` / `0x400446c2`), or the same facts in `devices/*.toml [fx]` next to `array_off`.
- Safe to write our halfwords into all kits **[D]**: nothing reads DT2 1..23 and 70 or DN2 70..100 (the DSP gets 25..69, finding 61; the saver table above), and the loader never writes them. The mirror of
  `ArrayValueWithMirror` (the stock keeps a copy of each kit to see changes; finding 61 line 41: the live array equals the SRAM mirror index by index): section 7 measured that a write that bypasses it is not reverted, does
  not reach the autosave arena and is not restored by an undo (undo writes the stock values back and leaves our halfwords).

## 3. Paths that rebuild a kit **[D] static, none run**

Init (`FUN_400e5698`, our `init_exit` hook stays) zeroes the array and writes the 71 defaults. The loader leaves our halfwords alone. So a path that **initialises first** gives defaults (our hook), a path that **loads in place** keeps
what the object held. Stock callers of the loader (DT2): `0x400dfacc` (project decode, 129 kits), `0x40044612` (reload one kit from the mirror area, in place, `0x40044536`), `0x400485be` (`0x400484dc`, into a local kit),
`0x40048978` (`0x400488c8`, into a fresh kit made by `0x401a8882`), `0x400dfde6` (`0x400dfdaa`: a container with magic `0xbeefbace`, called from `0x4012236e` and `MmcFs::vfunc_28`), `0x400e1570` (`0x400e1528`: a pattern-kit container).
Callers of the initialiser (`0x400e5700`): new project (`0x400e6052`, kit 0 only), clear-init (`0x4008d5c6`), Load Kit's fresh kit (`KitLibrary::vfunc_7`), the kit copy (`KitCopy` ctor), `0x40122ff6`, `0x4003548a`, project decode.

Result per path is in the design section 9 table. Which of these the user reaches by which menu is **[O]** and needs the emulator.

## 4. Consequences

- The mark (`0x46a7` at DT2 Fx[70], DN2 Fx[100]) is no longer needed: install writes all kits, the init hook writes defaults, nothing reads the mark. DT2 gives index 70 to the value that was at 24.
- No power-cut atomicity between the stock file and the `.dkp`: the `.dkp` holds the project's stamp (section 4 of the project design), so an old `.dkp` against a newer stock file is ignored whole (stamp mismatch rule).

## 5. Machine words and p-locks **[D]**

Module machine knobs take Sound-array mirror indices 25 to 34 on DT2 (DN2: 40 saved slots) and are stock fields: the Sound saver `FUN_400db930` (table `0x40213640`) writes 77 `s16` at kit record `+0x1c`, raw, no range
check; p-locks are stock lanes in the pattern record (80 lanes by index, at most `0x46` DT2 / `0x64` DN2; finding 200). We add no bytes there. The send amounts are the one exception: they live at Sound indices that stock does not save
(finding 64) and are kept in the settings today, so they are not in any stock file either.

## 6. Autosave and power-off **[D] static (second round)**

- `Project::updateMirror` (`0x400435a0`, `Project` vtable slot 17, no direct caller) posts a BgWorker job (`FUN_40041b1c`, name string `Project::updateMirror`) with the container and a parts mask from the `ProjectDataChangeInfo`; the job calls `0x400df66c` over the changed parts into the arena container `0x4099d698`. Callers of `0x400df66c`: `0x40030c9c` (job "Write project MRAM", posted by the Brain constructor only when a new project was made at boot), `0x40041b1c` (the mirror update), `0x40043a30` (slot saves, including slot `0x80`) and the boot decode `0x400c0d90`. The kit saver therefore runs on every kit-data change, which is how today's `fx_array.save` hook keeps module values with stock edits.
- The arena (`[0x4099d588, 0x41776c9c)`) reaches the card only through the power-fail writer `0x400efe74` (boot record `0x40000` / `0x48000`); the boot decodes it (`0x400c0d90` -> `0x400e1140`). The mirror slot `0x80` file (sector `0x50000`) is written at boot and at project reload (finding 40 section 2), not per edit. So stock keeps unsaved edits; rate and duration of the job **[O]** (check G4).
- Both devices: the arena job and decode are the same shape on DN2 (`0x4002c694`, finding 40) **[O]** not read here.
- Save timing for the power-cut window: the stock save serialises 129 kits (`0x400df66c`) into a cached slot image and then writes the card; the service's hook runs after it returns (design section 9, B). Duration of the card write **[O]**.
- Reload kit loads from the mirror area (`0xae0200 + kit * 0x5800`, `0x40044536`; sole caller `0x400482f4`), in place; the loader writes only Fx[0] and 25..69.
- Kit copy is a `memcpy` of the whole kit (finding 121 section 5), so row values follow copies.


**[C]** (finding 244) The FUNC+NO of sections 7 and 8 is not the undo of a paste. It is the pattern reload from the temporary save. The undo of a paste is the paste key again; it copies the kit in RAM.

## 7. Emulator run: G1 (kit mirror, copy, undo), G2 (New project), G5 (stamps) **[D]**

One run on each device, DT2 1.17 and DN2 1.12, DSP mode `link`, image `digikit/debug` only (stock plus runtime core: **no fx service, so no kit hook is active**; the init, load and save hooks of services/fx
do not interfere, and the install, the init hook and the slot setter hook cannot be seen either). Driven from the panel with the helpers of `tests/regression/runtime` (a scratch test, not committed). Both devices gave the same
results unless a line says so. A write is `mem.cf.write` of 2 bytes, so an odd DN2 address is no problem.

**Base and stride [D].** `data = *(*project_ptr + 0x10)` (`Value<project_t>::vfunc_10` `0x401a61ea` returns `*(this + 0x10)`; DT2 `project_ptr` `0x44f370a0`, `data` `0x41776c9c`; DN2 `0x446488d0`, `0x41219970`).
- DT2: kit `k` is `data + 0xedc61c + k * 0x5574`; kit 0 `0x426532b8` equals the value of the live kit pointer `0x80004704` exactly. Array at `+0x4534`.
- DN2: kit `k` is `data + 0xef371c + k * 0x5d71`; kit 0 `0x4210d08c` equals the live kit pointer `0x800052a0`. **[C]** The immediate `0xef3750` of the reload `0x400446c2` is kit 0 + `0x34`
  (the Sound array, `[fx] sound_off`), not kit 0; with it the array is read 0x34 bytes off. Array at `+0x48e4`.
- Stride: the kits of both devices hold the same default array before a poke (kit 0, 1, 127 and 128). A better proof is the paste below: stock wrote its copy into the array of kit 1, at `kit0 + stride`, on both devices
  (odd stride included).

**Pokes.** Per kit `k` the index `j` of our indices got `0x8000 + 128 k + j` (DT2 Fx 1 to 23 and 70, DN2 70 to 93, 24 of them for all 128 kits), and the tail `u32` of the array (DT2 `+0x8e`, DN2 `+0xca`, a stock field) got
`0xc0de0000 + k` as the positive control. All 3072 halfwords and 128 controls read back at once.
- **Nothing reverts them**: after 3 s of emulated time, after pattern 2 and back to pattern 1 (`PTN` + `TRIG 2`, `TRIG 1`) all 3072 halfwords and all 128 controls are still there, in all 128 kits; no fault
  (`expectNoFault`), the stock indices of all 129 kits unchanged.
- **The pokes do not mark a kit as changed [D]**: the autosave arena (`0x4099d698` DT2, `0x405ce96c` DN2, read whole, 14.5 and 12.9 MB, after the first project save) holds the control value for only **1 of 128** kits
  (the one that stock itself edited by the paste below), and none of our halfwords. Stock serialises only changed parts into the arena, so it did not see the 127 poked kits. What the UI shows as "changed" is not read.
- **The project save does not write them [D]**: after SAVE of slot 0 and after SAVE AS slot 1 the 16 MB slot file (card sectors `0x58000 + slot * 0x8000`) holds **127 of the 128 control values** (the missing one is
  kit 1, whose tail the undo reset, below) and **0 of our 4-byte pairs** (the two halfwords of each pair of neighbouring indices, for every kit: 22 pairs per kit on DT2, 23 on DN2). The positive control passes, so the search
  would have found them. Both devices.

**Copy, paste, clear, undo (pattern level, panel) [D].** Pattern 1 copied (`FUNC` + `RECORD`), pattern 2 chosen, pasted (`FUNC` + `STOP`):
- **Paste**: kit 1 (the kit of pattern 2) became a whole copy of kit 0: its 24 halfwords are now kit 0's values (`0x8001 ..` on DT2, `0x8046 ..` on DN2) and its control is `0xc0de0000`. The source kit 0 is unchanged. So
  the destination holds the source's values and its own are gone.
- **Undo** (`FUNC` + `NO`, the second of two tries; `FUNC` + `YES` right after changed nothing, so redo is not measured): stock indices of kit 1 changed back and its tail became `0xffff`, but **our 24 halfwords of
  kit 1 stayed the copy's (kit 0's)**: they did not return to kit 1's own poked values. **[C]** This section first read it as "a write of stock fields from stock's copy, not a copy of the whole kit object"; section 8
  traces it: undo runs the stock Fx loader in place on a record that stock reads from the card.
- **Clear** (`FUNC` + `PLAY` on pattern 2): no kit changed (a pattern clear does not touch the kit). A kit clear (init, `0x4008d5c6`) and a copy through the kit menu were **not measured** (no route driven in two tries).

**Project save and loads [D].** After the saves above the RAM values are still there (3048 of 3072 halfwords: the 24 of kit 1 are the copy's). After a New project and after LOAD of slot 1, **0 of 3072** poked values: all 128
kits hold what the stock initialiser gives (DT2: `0x7000, 0x100, 0x4000` at Fx 1 to 3 and `0` at 70; DN2: `0` at 70 to 93), and after the load the control tail is back from the file for 127 kits (the loader writes the
tail; our halfwords are not in the file).

### G2: New project **[D]**

After the pokes, SETTINGS > PROJECT > LOAD PROJECT > CREATE NEW (the last row): kits 0, 1, 64 and 127 (and all other kits, 128 of 128) hold the initialiser's defaults (above), the control tail `0xffff`. **[C]** The initialiser ran
for every kit, not for kit 0 only (section 3 read "kit 0 only" from the caller list). The current slot byte is `-1`, the live stamp is a new one (`0x421f3ead` on both devices) and the firmware's record of slot `0x80` took
it at once. **Order of the stock initialiser, the setter hook and the install: not measured**: this image has no hook and no install to observe; the values prove only that the stock initialiser (or the decode that follows)
runs before any later write, which an install placed after the New would then overwrite; whether the service's slot-setter hook comes before or after the stock initialiser needs the project service loaded and a write watch.

### G5: the live stamp against the stamp a save gives **[D]**

Static: the container writer `0x400df66c` (DT2) copies `*(project_data + 8)` to the container header `+0x18` at its start, when the parts mask has bit 7 (`0xffffffff` has it); the live stamp is `*(data + 8)`. Measured, slot
records at `MmcFs + 0x10 + slot * 0x1c`, stamp `+0x18` (the live stamp read just before the save flow starts, the record before and after, and the card header after):

| Case | live before | record before | record after | live after |
| --- | --- | --- | --- | --- |
| first save of a started project, slot 0 | `56650daa` | slot 0 empty (0) | `56650daa` | `56650daa` |
| second save, same slot, no edit | `56650daa` | `56650daa` | `56650daa` | `56650daa` |
| edit (a trig), save | `56650daa` | `56650daa` | `56650daa` | `56650daa` |
| save as slot 1 (slot byte 1) | `56650daa` | slot 1 empty | `56650daa` | `56650daa` |
| New project | `56650daa` | | slot `0x80`: `421f3ead` | `421f3ead` |
| New, first save as slot 2 | `421f3ead` | slot 2 empty | `421f3ead` | `421f3ead` |
| load slot 1 (card header `56650daa`) | `56650daa` | | slot `0x80`: `4d1d2f5a` | `4d1d2f5a`, slot 1 still `56650daa` |
| save of the loaded project, slot 1 | `4d1d2f5a` | `56650daa` | `4d1d2f5a` | `4d1d2f5a` |

- **G5 holds on both devices**: in every case the live stamp before the save equals the stamp the slot gets, and the card header equals it too. The live stamp changes **only at New and at a load** (a new value each time, and
  the record of slot `0x80` takes it at the same time); a repeated save, an edit and a save-as do not change it. (The live stamp is the generator's: `0x56650daa` is the blank project's, finding 229.)
- **Two slots hold the same stamp**: save-as keeps the stamp, so slot 0 and slot 1 both read `56650daa`. The stamp alone does not name a project; the slot number is part of the identity.
- **Earliest point for the service** (read, not run): the stamp is known at any time (at New and at a load it changes, the service sees it in a tick). The **slot** is known at the entry of the stock save `0x40043a30` (DT2) /
  `0x40040190` (DN2; its second argument), for a save into the bound slot also earlier. The stock save runs on the main loop and takes about 3.2 s of emulated time without a heartbeat (the helper `withSaveStall`
  measured it), so a UI pass of the service cannot run between the entry and the exit **[O]** (**[C]** finding 168: 13 to 15 passes were counted between them): only work done in the hook itself, or on a thread the save does not block, can write a file before the stock write. A
  tick can write ahead only when the destination slot is already known at that tick (a loaded project's own slot).
- The keys of the panel used: copy `FUNC` + `RECORD`, paste `FUNC` + `STOP`, clear `FUNC` + `PLAY`, undo `FUNC` + `NO` (finding 110 section 5 names `0x40043b28` and `0x40043b78` as the wrappers that call `0x40043a30`).

### Not measured

The kit clear and a kit copy through the kit menu, redo, a restart or power-on with the pokes (the pokes are not in the save, so a restart brings the init defaults: static), the order of init, setter hook and install
(no hook in this image), the write rate of the autosave job (G4), the first-boot order (G3). The timeout of two runs under heavy host load is not a result: both device runs finished.

## 8. Undo of a paste and Reload kit: the stock loader in place, from the temporary slot file **[D]**

One run on each device (DT2 1.17, DN2 1.12, DSP mode `link`, `digikit/debug` image, no fx service). Kits 0 and 1 got our words and the tail poke as in section 7; kit 1 also got a stock knob (Fx[26]) of `0x1357`, a value that
stock did not see. Pattern 1 copied, pattern 2 pasted, `FUNC` + `NO`. Instruments: the write watch on the Fx array of kit 1 (it reports the PC of each store), the read watch (DT2 only) and the card trace (`DIGI_CARD_TRACE`,
one event per card command with its sector and size). The two watches replace the rig's own watch environment (`env` of the rig options); the rig's end checks then fail, the log is what counts.

- **Paste is a `memcpy` of the whole kit.** The only writer of kit 1's array at the paste is the copy routine (DT2 `0x401363a4`, in `FUN_40136388`; DN2 `0x4013478c`): 37 stores of 4 bytes (DT2) in one burst, our words and the tail included.
  Nothing else wrote the array: stock did not run the saver or the loader on kit 1 at the paste.
- **Undo is the stock Fx loader, in place.** The only writer at the undo is the loader (DT2 `0x400daf7c`, 46 stores of 2 bytes and one of 4 for the tail at `0x400daf86`; DN2 `0x400dcf18`, `0x400dcf22`): it writes
  Fx[0], Fx[25..69] and the tail, exactly the set of section 1, and never our indices (that is why they keep the pasted values). **The record it reads is not made at the paste**: the stock knob `0x1357` and the poked tail
  were not restored (`0x2000` and `0xffff` came back), so the record predates the pokes.
- **The record comes from the card.** DT2: a read of 22528 bytes (`0x5800`, one kit record) at sector 349997 before the loader ran, and nothing else; 349997 = `0x50000` (the mirror slot `0x80` file, finding 40) + `(0xae0200 + 1 * 0x5800) >> 9`,
  the address formula of the Reload kit routine `0x40044536`. DN2: reads of 65536 and 23552 bytes (pattern data) at sectors 327855 and 327983, then 10752 bytes (one DN2 kit record) at sector 349974, then the loader. No card
  write (CMD25) between the paste and the undo. The DT2 read watch finds the loader's source at `0x40994e70..0x40994f08`, inside the scratch container `0x409908e4` that `0x40044536` fills (`FUN_4012f23a`) and hands to the kit
  loader `FUN_400db898`. So **the undo of a pattern paste reloads the pattern and the kit from the temporary slot file**, the path of Reload pattern and Reload kit. The call chain from the key to `0x40044536` is not traced **[O]**
  (the container, the sector formula and the loader match; the callers of `0x400db898` are listed in section 3).
- **What that file holds.** Stock writes it at boot, at a project load and at New (section 6) and the trace shows no write at the paste: the undo returns the kit's stock fields to **the state of the last such save**, not to the state
  before the paste. The DT2 card trace of a whole run (boot, pattern changes, copy, paste, undo; 2918 card events) holds **one** write (CMD25, at boot) and none at the paste, at the pattern changes or before the undo, so
  stock does not write the record at the paste or just before it. The undo therefore returns the kit's stock fields to the state of that file; a stock edit made since is lost by the undo **[O]**: the conclusion rests on the trace and the
  poked `0x1357` (the live state before the paste is not what comes back), not on a real edit. Four tries to land a panel edit (track select, FLTR or FX page, ENC A, then wait) changed no byte of kit 1 and wrote nothing into
  its array (write watch); why is not known. Reload kit through its menu was not driven.
- **Not measured:** the kit clear with its undo and redo, Reload kit through its menu (the same routine by the static match above), a real knob edit before the paste.
- **Consequences.** Today's `fx_array.load` hook sits in the loader (`fxp_load`), so it runs at the undo and at Reload kit, with A0 = the record and A1 = the array: it can tell the kit (from A1, the kit base and the stride) and
  does not need the record. The spare halfwords of that record hold what the saver wrote when the file was written, and the new design writes none: they are not a source.
