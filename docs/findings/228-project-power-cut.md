# A power cut between the hook and the end of the work leaves the project service's card out of step

Found by the step 1 tests of PR 3g (`services/project/tests/service/repeat.rs`, [project structure](../design/project-structure.md) section 5). Host tests over fakes only; no device run, no emulator. No fix is proposed here.

**Marks.** What the service does is **[V]** (replayed locally on 2026-12-21 in a scratch test that is not committed; the fixtures are the cases of `repeat.rs`). What the firmware stamps is from [finding 110](110-project-identity.md) and stays **[D]** or **[O]** as marked there.

## The common cause **[V]**

A stock project action reaches the service in two parts. The five hooks (`dks/src/hooks.s`) only record the action into `HookRecord`, a static in RAM. The work on the card (listing, archive, copy, write) runs in later UI passes, one task per pass. If the power goes between the hook and the end of the work, the record is gone and nothing on the card says what was meant to happen.

A start after the cut looks only at the current slot. The firmware's slot byte binds the current project at a live start, and the stock setter does the same at a boot. It scans that one slot (`ScanFor::Load`). It never looks at a slot that is not current, and it never looks for work that a hook had asked for.

So the fault is always the same: the work that a clear, rename, paste or save-as began is neither finished nor rolled back, and the next start reads the slot as if nothing had been asked.

## How the cuts were made

`power_cut` in `repeat.rs`: the hook is fired in a rig (`act`), the service runs `k - 1` passes and then one more pass `k` (each pass runs one task; the I/O task runs the job it posted), then the service, its job cell and the hooks' record are dropped, the card (files and the firmware's slot records) is kept, a new service starts as at the boot, the setter is called with the case's current slot, and it settles. "Cut after pass k" below means that. The card before the cut is the files the fixture builds with `put_file`; the firmware's record is `rec`.

The state after the run that was not cut is the reference.

### (a) Clear of the current project **[V]**, firmware side **[D]**

Fixture `clear of the current project`: slot 9 holds `projects/010-DOOMED.dkp` (name DOOMED, stamp 0x77, counter 2, `k="v"`) and is current. The firmware's record of slot 9 is `NEW PROJECT`, stamp 0x77 (a clear writes the name and keeps the stamp, finding 110 section 5). Hook: `hook_clear(9)`.

- Not cut: `projects/archive/DOOMED-00000077.dkp`; slot 9 is bound empty; status 0.
- Cut after pass 1, 2 or 3 (before the archive task writes): the card still holds `010-DOOMED.dkp`. After the restart the setter loads slot 9: the file's stamp equals the record's, so it is the slot's file. It is renamed (`projects/010-NEW PROJECT.dkp`, counter 3) and its data `k="v"` is bound to the cleared project. The file is not archived and the cleared slot has the old project's data.
- A cut after the archive write (pass 4) leaves the same card as the run that was not cut.

**Other slots of a multi-slot clear.** Fixture `clear of three other slots`: slots 3, 40 and 90 hold `004-P.dkp`, `041-P.dkp`, `091-P.dkp` (stamps 0x67, 0x8c, 0xbe, `k="v"`); the firmware's records are `NEW PROJECT` with the same stamps; none is current. Hook: `hook_clear` of the three.

- Not cut: the three files are in `projects/archive/`.
- Cut after pass 1, 2 or 3: all three files stay in `projects/`. After the restart nobody looks at them: slot -1, status 0.
- Cut after pass 4 to 8: slot 3's file is archived and 40 and 90 stay. Pass 9 to 13: 3 and 40 are archived and 90 stays. From pass 14 the card is as in the run that was not cut. In each case the slots left are not looked at after the restart.
- The next time the user makes one of those slots current, the load finds a file with the slot's stamp and binds its data to the cleared project, as in (a).

### (b) Rename with a new stamp **[V]**, firmware side **[D]**

Fixture `rename with a new stamp`: slot 1 holds `002-A.dkp` (name A, stamp 0x9, counter 4, `k="v"`) and is current. The menu rename gives the current project a new stamp (finding 110 section 4, emulator, DN2 1.12): the record is now `B`, stamp 77 (0x4d). Hook: `hook_save(1)`.

- Not cut: `002-B.dkp` (stamp 0x4d, counter 5, `k="v"`); `002-A.dkp` is gone, not archived; status 1.
- Cut after pass 1, 2 or 3: only `002-A.dkp` is on the card. After the restart the load of slot 1 reads A, whose stamp (0x9) is not the record's (0x4d): the log says "stamp mismatch, ignored", status 8, no data. The project's data stays in A and is not loaded.
- Cut after pass 4 (B written, A not yet removed): both files are on the card. After the restart the load picks B (the stamp matches), status 1, data kept. A stays in `projects/` until a later save of slot 1, and that save ARCHIVES it (its stamp 0x9 differs from the record's 0x4d, so it is a stale file of another project, not a superseded copy of this one); it does not remove it. Only the save in which the digikit write itself replaces A (same stamp, new name) removes it.

**[D]** (read once in the code, DT2 1.17; not run): a stock clear keeps the old stamp and sets the name NEW PROJECT (`0x4004234e`; **[C]** the finished clear leaves the blank project's stamp, see the limits); a stock rename does not touch the stamp (`0x400a1246`, `0x40042140`). The new stamp comes from a load from the card (`0x40041c96`, called from `0x40046906`) and reaches the slot with the next save. This contradicts finding 110 section 4, which says the menu rename gives a new stamp; it is marked [C] there, and an emulator run has to confirm which holds. Case (b) assumes the finding 110 reading until then.

### (c) Paste **[V]**, firmware side **[D]**

Fixture `paste over a slot with an older file`: slot 2 holds `003-SONG.dkp` (stamp 0x42, counter 6, `k="data"`); slot 50 holds `051-OLDER.dkp` (stamp 0x99, counter 1, `k="stale"`). The paste copies the source's record, name and stamp, to slot 50: the record is `SONG`, stamp 0x42 (finding 110 section 5). No slot is current. Hook: `hook_paste(50)`.

- Not cut: `051-SONG.dkp` (a copy of slot 2's file, counter 1, `k="data"`) and `projects/archive/OLDER-00000099.dkp`.
- Cut after pass 1, 2 or 3: `051-OLDER.dkp` is still the only file of slot 50. Its stamp (0x99) is not the record's (0x42). When slot 50 is made current, the load says "stamp mismatch, ignored": the pasted project has no data.
- Cut after pass 4 (the old file archived, the copy not written): slot 50 has no file. The pasted project has no data. The old file is in the archive.

### (d) Save-as into a reused slot **[V]**

Fixture `save-as into a reused slot`: slot 20 holds `021-OLD ONE.dkp` (stamp 0xaa, counter 3, `k="old"`) from a project that was deleted or cleared. The user works on slot 7 (`k="mine"`, unsaved) and saves as a new project into slot 20: the firmware lists `FRESH`, stamp 0xbb. Hooks: the setter with 20 and the save of 20.

- Not cut: `021-FRESH.dkp` (stamp 0xbb, counter 1, `k="mine"`) and `archive/OLD ONE-000000aa.dkp`; status 1.
- Cut after pass 1, 2 or 3: only `021-OLD ONE.dkp`. After the restart slot 20 is current and the load says "stamp mismatch, ignored": status 8, no data. The edited image of the project (`k="mine"`) was in RAM only and is gone. Nothing was written for slot 20; the old file stays in `projects/`.
- Cut after pass 4 (the old file archived, the new one not written): slot 20 has no file, status 0, and the edits are gone.

The loss of the unsaved edits is what a power cut does to RAM; the faults are the files left in `projects/` that no later start looks at, and the missing data after (b), (c) and (d).

### (e) Paste twice onto one slot archives an identical copy **[V]**

No cut. Same fixture as (c). After the first paste the card holds `003-SONG.dkp`, `051-SONG.dkp` and `archive/OLDER-00000099.dkp`. A second `hook_paste(50)` archives the usable file of the slot (`051-SONG.dkp`, the first paste's copy) as `archive/SONG-00000042.dkp` (stamp 0x42, counter 1, `k="data"`, the same content as `051-SONG.dkp`), and then copies the source again. The same work run twice does not end with the same files: the archive gains a copy of the destination's own earlier copy. `the_same_work_twice_leaves_the_same_files_and_state` skips the paste case for this reason.

## What depends on the firmware **[O]**

- **[C] (measured on the emulator, both devices, 2026-12-21, finding 229):** a clear does not keep the stamp. The slot gets the name NEW PROJECT and the stamp of the blank project. So (a) and the multi-slot clear end as (b), unless the project already had that stamp. This is common: the first project saved after a start has it, on the emulator at least. A rename keeps the stamp, as read below.
- (a) rests on a clear keeping the stamp. Finding 110 reads this on DT2 1.17 (`0x4004234e` leaves +0x18, the save stamp, unchanged) **[D]**; the DN2 record reset is not traced **[O]**. If a device gives a cleared slot a new stamp, (a) and the multi-slot clear end as (b): "stamp mismatch, ignored", with no data bound to the cleared project, and the old file stays in `projects/` without a reader.
- (b) rests on the rename of the current project giving a new stamp **[D]** (emulator, DN2 1.12). A `+Drive` rename and the rename of a project that is not current are not checked **[O]**; the static read says a non-current rename keeps its stamp.
- (c) rests on the paste copying the source's stamp **[D]**.
- (d) rests on a project that is saved into a slot getting a stamp that differs from the old file's. How the firmware builds a stamp is not read (`0x40041c96` is not the stamp builder, finding 110) **[O]**.
- That a power cut can come between a hook and the end of the work is **[V]** in the service (one task per pass, tens of milliseconds for a listing and up to the 30 s of a busy store); how often the card is full of such files on a real device is not measured.

## Open

No fix is proposed. The tests keep what they record: whole files and no lost project data after a cut at any step; the clear, paste, save-as and new-stamp rename are not asserted to end as the run that was not cut (`converges: false`).

## Update: the save order and the copy under the live stamp (2026-12-24)

The save no longer waits for the firmware's list: it writes after the stock save exit, from the live mirror's record, and a load copies the loaded file under the new live stamp (README of the service, "Save order"). `services/project/tests/service/save_order.rs` runs the states of the design's table (loaded, saved once, saved again, New, save-as, clear, rename, paste) against a cut before, during and after the stock save and our write, a failed save and a reload, and `repeat.rs` has two more cases (a save after a load, a save-as after a load): the files stay whole, and a cut at any step leaves a file that matches the slot's record or the state before. **[V]** over the fake store; the stock side (the record refresh after the exit, the live name at the exit) is **[O]** until a device run.
