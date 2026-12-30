# 109. DT2 1.17: a module can borrow the stock sample pool

Trigger: the sampler needs PCM backing on DT2. This finding checks whether a module can place its own samples in the stock sample pool. Static results are read once from the DT2 1.17 image. The reset callers in section 2 were checked a second time against the image bytes on 2026-12-23, and the names of the project functions on 2026-12-24. Emulator results are marked separately. Marks: **[V]** verified against image bytes by a second agent, **[D]** measured or read once, **[C]** corrects an earlier claim, **[O]** open.

## 1. Tables and records **[D]**

| Table | Address | Content |
| --- | --- | --- |
| Slot-to-record map | `0x405b5368[slot]` | int32 record index |
| Key | `0x405b1368 + slot*0x10` | 16-byte key per slot |
| Name | `0x405b6368 + slot*0x10` | name per slot |
| Stereo flag | `0x405ba368[slot]` | byte |
| Length, header, name pointer | `0x405ba768`, `0x405bb768`, `0x405bc768` | per slot |

Record vector `0x405a0f64..0x405a0f68`, stride 0x34:

| Offset | Content |
| --- | --- |
| `+0x10` | pool block offset |
| `+0x14` | rounded size |
| `+0x18` | gap before the block |
| `+0x20..0x30` | set of sharing slot ids |
| `+0x30` | count of sharing slots |

DSP slot record: `0x257810 + slot*0x14`, written by `0x1c3fe5`. Word 0 minus 0x40 equals the block offset. PCM byte address is `0x8422b9c8 + offset`.

## 2. Loader, release and reset **[D]**

Loader `0x4015481c(keyptr, slot)`:

- Requires slot <= 0x3ff and `(slot & 0x7f) != 0`.
- Releases the slot's old block first (`0x401548f4`).
- Deduplicates by key: `0x4015b616` is the same-slot check, `0x4015389e` finds a shared record.
- The append fails above `0x19000400` and returns -1 ("SAMPLE POOL FULL"). Success returns 0.

Release `0x401543a2` shifts only the 0x34-byte records and rebuilds the map (`0x4015394a`). PCM never moves. A block's offset is fixed for its life.

Slot ids are bank<<7 | index (8 banks of 127; index 0 means none). Stock uses ids 1..0x3ff (first free search `FUN_40016702`). Preview uses the fixed slot 0x400. No id is reserved for modules.

Persistence: only the stock assign wrapper `0x4004b502` writes the key into the project settings (`settings + 2 + (slot+0x1d)*0x10`). A direct loader call writes RAM tables only.

Reset `0x40154634` clears slots 0..0x3ff. Its only caller is `ProjectSettings::ReloadAllSamples` (`0x4004e8be`) at `0x4004e976` **[V]**. Every caller passes 1 except `0x400a0ad8`, which passes 0 **[V]**. With 0 the function does not reset when it runs on the sample loader thread **[V]**. When another task calls it, the function queues itself with 1, whatever the caller passed **[V]**. The job at `0x400a0abe` that passes 0 is itself a sample loader job, so it does not reset (inferred) **[D]**. The boot, settings-dump and project jobs run only when the project pointer `0x44f370a0` is not null **[V]**. The card repair callers were not checked for this **[O]**.

| Call site | Job function | Path |
| --- | --- | --- |
| `0x400110ca`, `0x4001190a`, `0x40011b40` | — | card repair confirm windows **[D]** |
| `0x40030d04` | `0x40030ce8`, queued in `FUN_400311d0`, job name "Load all samples" (`0x4023aaa6`) | boot load of all samples **[V]** (that it runs at boot is **[D]**) |
| `0x40030fe2` | `0x40030fc6`, queued in the received-SysEx handler `FUN_40031ec2` | settings dump (type 0x54, "Received SETTINGS") received over SysEx; job name "Reload all samples due to settings change" (`0x4023aba0`) **[V]** **[C]** |
| `0x400461a6` | `0x4004618c`, queued by `Project::initializeNewProject` `0x400465e2` | new project; job name "ReloadAllSamples" (`0x4023c04e`) **[V]** |
| `0x400461cc` | `0x400461b2`, queued by `Project::loadProjectFromMemory` `0x40043f74` | project load from memory; job name "ReloadAllSamples" **[V]** |
| `0x400461f2` | `0x400461d8`, queued by `Project::loadProjectFromMmc` `0x40046906` | project load from the card; job name "ReloadAllSamples" **[V]** |
| `0x4004eaf0` | `0x4004eae4`, queued by `0x4004e8be` itself | the function queues itself on the sample loader thread when another task calls it, always with 1; not a new trigger **[V]** (that the test compares the current task is **[D]**) |

**[C]** An earlier version of this finding named `0x40030fe2` "kit or preset received over SysEx". That is not correct. `FUN_40031ec2` (called from `0x4003420c` in `FUN_40033fda`) handles received KIT, PRESET, PATTERN, SEQ and SETTINGS dumps. Only the SETTINGS case queues the reload. A received kit or preset does not clear the pool **[V]**. Which action on the unit sends a settings dump is **[O]**.

The names of the three project functions come from the type name of each job's lambda. The job function and its manager go into the same `std::function`; the manager returns the typeinfo object, which points to the name **[V]**. The names agree with [finding 110](110-project-identity.md) section 1.

| Job function | Manager | Typeinfo | Name string |
| --- | --- | --- | --- |
| `0x4004618c` | `0x400416e6` | `0x401f436c` | `0x401f4145` `Project::initializeNewProject(int)` lambda |
| `0x400461b2` | `0x400417f6` | `0x401f4354` | `0x401f4215` `Project::loadProjectFromMemory(...)` lambda |
| `0x400461d8` | `0x4004189a` | `0x401f4344` | `0x401f42a2` `Project::loadProjectFromMmc(...)` lambda |

So the known events that clear the pool are: boot, a new project, a project load, a received settings dump, and card repair. A reset is not by itself a sign of a project change.

Purge `FUN_40043d9a` loops over slots 1..0x3ff and removes only slots with a project entry.

## 3. Emulator results **[D]**

Tests: `tests/regression/runtime/stock-sampler-lifetime.test.ts` (case `unloadEarlierWhilePlaying`) and `tests/regression/runtime/stock-pool-borrow.test.ts` with the module `tests/fixtures/modules/stock-pool`. Raw values are in `out/runs/stock-pool-borrow/` and `out/runs/stock-sampler-lifetime/`.

- Unloading slot 1 while slot 2 played: slot 2's record index went 4 to 3. `+0x10` stayed 1262592 and `+0x14` stayed 966656. The DSP record and the first 64 PCM bytes were unchanged. The voice kept playing.
- Direct load into slot 0x3ff with a stock slot's key: rc 0. It shares the stock record (sharers 5 to 6), with the same DSP record and PCM.
- File load into slot 0x3fe was queued on SampleLoaderBgWorker (getter `0x4019e65c`, queue `0x400f0c1c`). Offset 295936. The PCM matches the file.
- Slot 0x100 returns -1.
- Project save with our slots loaded: the slot-area sectors did not change. The card overlay is cumulative, so this is weaker than a diff against a separate file. The save UI ran each time.
- Purge leaves our slots loaded. Unexplained: the stock-assigned slots 0x81, 0x90 and 0x101 also survived the purge **[O]**.
- `ReloadAllSamples(..., 1)`: our high slots clear last, about 1.5 s after the call. After the reset the slot map reads 0 (not -1; only release writes -1). Key word 0 is 0xffffffff. The DSP record is `fffffc00 fffffc00 0 0 0`. Detect loss by key word 0 or by the DSP record length, not by the map.
- The emulator is single-threaded. The loader's locking on the real device is **[O]**.

## 4. Conclusion

Borrowing is feasible with these conditions:

- Call the loader directly. Never call the assign wrapper.
- Take slots from 0x3ff down.
- Drain own readers on a slot before reloading it.
- Detect a stock reset and reload.
- Handle -1.
- Run loads on SampleLoaderBgWorker.

Device-specific code lives in an adapter (`core/adapters/sample-pool`) with anchors in `devices/fw`, not in `core/runtime`. Content modules see only the device-neutral API.
