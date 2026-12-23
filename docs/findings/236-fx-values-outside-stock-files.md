# Module fx values kept outside the stock files: what the firmware does to the kit's effect array (DT2 1.17, DN2 1.12, static)

Marks: **[V]** verified here, **[D]** measured or read once, **[O]** open, **[C]** corrects an earlier claim. Nothing here is **[V]**: no second check yet, and no emulator run. Everything is read from the images
(`fw.py`, the saver and loader tables read from the image bytes). Design that rests on it: [digikit-project](../design/digikit-project.md) section 9. Earlier facts: findings 61, 64, 65, 110, 200, 230, 235.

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
- DN2: the reload `0x400446c2` uses stride `0x5d71` (**odd**: the kit objects are not aligned, the Fx array of an odd kit is at an odd address; write it a byte at a time as the sends do) and an offset `0xef3750` that is
  probably kit 0 **[O]** (the immediates are read, the base is not checked against the live kit).
- No port anchor holds the kit base or the stride today: the install needs `cf.project.value.kit0_off` and `cf.project.value.kit_stride` (`cf_literal` in `0x40044536` / `0x400446c2`), or the same facts in `devices/*.toml [fx]` next to `array_off`.
- Safe to write our halfwords into all kits **[D]**: nothing reads DT2 1..23 and 70 or DN2 70..100 (the DSP gets 25..69, finding 61; the saver table above), and the loader never writes them. **[O]**: the mirror of
  `ArrayValueWithMirror` (the stock keeps a copy of each kit to see changes; finding 61 line 41: the live array equals the SRAM mirror index by index). A write that bypasses it may make the kit look unchanged (good) or may be
  compared and reverted by an undo path: not read. One emulator check before the install is built.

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

