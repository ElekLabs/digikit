# The signal "this track's sound was replaced as a whole" (DT2 1.17, DN2 1.12, ST 1.42)

Marks: **[V]** verified here, **[D]** measured or read once, **[O]** open, **[C]** corrects an earlier claim. Nothing here is **[V]**: one run,
no second check. Asked for by the snapshots module: it writes a knob back while the knob still holds what it wrote, so another sound with the
same value looks like its own ([snapshots design](../design/snapshots.md), rule A).

## Method **[D]**

Emulator, DSP mode `link`, one kept `dk:dev` daemon per device (`emulator` patch set), driven by panel keys, `midi.in` and the ColdFire PC
probe (`pc.probe.set`). Probed: `Sound::notify` (vtable slot 4 of `Sound`: DT2 `0x401aac38`, DN2 `0x4019a3f8`, ST `0x401793ea`; the object is
at `4(SP)`, the info at `8(SP)`, the caller at `0(SP)`), the `KitActive` notify (`Value<kit_t>` slot 4: DT2 `0x401a1ad8`, DN2 `0x401912ec`, ST
`0x40171eda`), the machine and filter setters, and on DT2 and DN2 the loader exits of [finding 244](244-send-amounts-stock-paths.md). The
Sound of track `t` is at `KitActive + 0x6c + t * 0x3c0` on all three (ST: 12 Sounds, DT2 and DN2: 16). The record of the Sound (`*(sound+0x10)`)
was read before the action, at the hit and after it. On the Syntakt only tracks 1 and 2 were written.

## What calls `Sound::notify` **[D]**

"NULL n (X)" is n calls with info = NULL from caller X. "info" is a call with a non-NULL info. "none" is no call. "Kit" is the `KitActive`
notify (NULL unless said). The same on the three devices unless a line says so.

| Action | `Sound::notify` | Kit notify |
| --- | --- | --- |
| a. Load a preset or sound from the browser (also "load to track" in the manager) | info 1, then NULL 1 (`KitActive::vfunc_30`); ST: NULL 1 only | none |
| a. Open the list; preview (FUNC+YES) and leave | none | none |
| b. Paste a track sound (TRK+STOP), and redo | NULL 1 (paste) | none |
| b. Undo of the paste or of the clear | NULL 1 (undo) | none |
| b. Clear (TRK+PLAY), and redo | info 1 (name), then NULL 1 (clear) | none |
| c. Machine by hand | DT2 NULL 8, DN2 NULL 31 (setter 1, the rest the parameter reset); ST NULL 1 (setter) | ST only: 2, with info |
| c. Filter type by hand (DT2, DN2; ST not run) | NULL 1 (filter setter) | none |
| d. Save the sound to the library under a new name | info 2 (name) | none |
| e. Change pattern (PTN+TRIG) | NULL 7 for every Sound (DT2, DN2 112; ST 84) | 1 or 2 |
| e. Load a project | NULL 7 for every Sound, in the card task | DT2, DN2 261; ST 130 |
| e. Kit load from the library (DT2, DN2) | **none** | 1 |
| e. Reload kit from project (DT2, DN2) | **none** | 1 |
| e. Temporary reload (FUNC+NO after FUNC+YES) | **none** | 1 |
| e. Track sound reload (TRK+TRIG+NO) | **none** | 1 |
| e. Clear kit data (DT2, DN2) | **none** | 2 |
| e. Save kit (DT2, DN2) | none | **1** |
| f. Program change over MIDI (pattern change) | as "change pattern" | 1 |
| f. Sound received over SysEx | NULL 1, on a Sound outside the live kit (the pool) | none |
| h. Knob by MIDI CC | info 1 (`SoundParameterSet::vfunc_15`) | none |
| h. Page defaults (page+PLAY), randomize (page+YES) (DT2) | info, one for each knob | none |
| h. One knob on the panel (DT2, one stepped value) | info 1 | none |
| i. Play 8 trigs for 8 s, one with a p-lock | **none: 0 calls a second** | 0 |

- **Timing.** At the NULL call of a load, paste, clear and undo the new record can be read. At a pattern change the Sound already points at the
  new kit's record. The calls of the parameter reset see a half-written record.
- **Task.** Panel and MIDI actions run in the main task. The project load runs in the card task, so a hook runs there too.
- The reloads and kit operations in bold do not call `Sound::notify`.
- Page reload (page+NO, DT2) shows the same as a track reload: the loader on 16 Sounds and one kit notify.
- **[C]** The static reading had the machine and filter setters as the only other NULL senders. The machine setter also runs a parameter reset
  that sends NULL once for each reset knob (DT2 return address `0x40050c3a`, DN2 `0x4004c3b8`), and a kit switch sends NULL from two more
  places (the re-point of the Sound and its nested values).

## The rule **[D]**

"Info is NULL and the caller is not a setter" is **not enough**: it counts the parameter reset of a machine change, and every pattern change,
where no sound was replaced. A list of the callers that do replace a sound needs no guess, and an unknown sender is not counted:

> A track's sound was replaced as a whole when `Sound::notify` runs on a Sound of the live kit with info = NULL and its caller is the
> **library load**, **paste**, **clear** or **undo**.

The return address at the call:

| Caller | DT2 1.17 | DN2 1.12 | ST 1.42 |
| --- | --- | --- | --- |
| library load (`KitActive::vfunc_30`) | `0x40036bd6` | `0x40031cb2` | `0x4000ecba` |
| paste and redo of paste | `0x400521c0` | `0x4004d866` | `0x4002592a` |
| clear and redo of clear | `0x40052042` | `0x4004d6e8` | `0x40025b48` |
| undo | `0x40051f1c` | `0x4004d0f0` | `0x40025a50` |

The rule holds on all three devices for every action above that calls `Sound::notify`. The same four routines can be hooked directly, without
a test of the return address.

What it misses (a whole sound is replaced and `Sound::notify` does not run): kit load from the library, reload of the kit from the project,
temporary reload, **track sound reload**, clear of the kit data. The kit notify cannot stand for them, because Save Kit sends it too. Each
needs its own site: the kit assignment is `cf.page.site.kit_assign.copied` (finding 244); the reload and clear routines have no anchor yet
(track reload: DT2 `FUN_400484dc`, DN2 `FUN_400446c2`). A kit switch (pattern change, program change, project load) is not a replacement for a
reader that keeps its state for each kit.

## Other services

- `services/fx` needs another fact: "the loader zeroed the send words". Paste, undo and clear carry the words with the Sound and run no loader,
  and a loader run on a scratch kit zeroes no live Sound. It cannot take this signal instead of its hooks.
- A search of `services/machines` and `services/lfo` found no detection of a replaced sound.

## Owner (proposal)

One reader exists today: the sound mark of `services/device-knobs` (`dk_device_knobs_sound_mark`, which the snapshots module reads). That
service can take the hooks and add a count for each kit and track to the mark. Nothing else calls it, so no service needs another. If a second
service needs the fact, move the hooks to the runtime core (L2) with one SDK call, never from one service to another.

## Not measured **[O]**

- A trig with a sound lock: the lock could not be set from the panel (the pool list opens, its cursor does not move).
- A kit received over SysEx: sent with "send SysEx", then fed back on the main screen; nothing ran. So the service does not notice such a kit.
- Filter type by hand on the Syntakt; kit library operations on the Syntakt.
- A panel turn of a continuous knob: on DN2 and ST no value moved in this session (cause not known); MIDI CC is the measured knob path there.
- A hand edit of a velocity or mod amount: its nested value notifies the Sound through the same caller as a kit switch. The list above does not
  count it, whatever its info is.

## The sites that device-knobs hooks **[D]**

The service does not watch `Sound::notify` or return addresses. It hooks the routines themselves (`ports/fw/project.toml`, `cf.project.site.*`), and marks the tracks
of each kit. Addresses are the sites.

| Write | Routine (DT2, DN2, ST) | Site: DT2, DN2, ST |
| --- | --- | --- |
| Library load of a sound | `KitActive::vfunc_30` | `0x40036bd0`, `0x40031cac`, `0x4000ecb4` |
| Paste of a sound | `FUN_40052122`, `FUN_4004d7c8`, ST copy | `0x400521ba`, `0x4004d860`, `0x40025924` |
| Clear of a sound | `SoundCopy` | `0x4005203c`, `0x4004d6e2`, `0x40025b42` |
| Undo of paste or clear of a sound | `FUN_40051e42`, `FUN_4004d016`, `FUN_40025976` | `0x40051f16`, `0x4004d0ea`, `0x40025a4a` |
| Kit assigned to the live kit | `FUN_40036bfc`, `FUN_40031cd6` | `0x40036c38`, `0x40031d12`, none |
| Kit copied to an empty pattern | `FUN_4008e9ea`, `FUN_4008474c` | `0x4008eb36`, `0x4008482a`, none |
| Kit cleared | `FUN_400379dc`, `FUN_40032b38`, `FUN_4000f1a6` | `0x40037a0c`, `0x40032b68`, `0x4000f1be` |
| Pattern pasted (its kit) | `FUN_4004a572`, `FUN_400466ee`, `FUN_4001fa0e` | `0x4004a700`, `0x4004687c`, `0x4001fb9c` |
| Undo of a pattern paste or clear | `FUN_400442f0`, `FUN_40040702`, `FUN_4001ad70` | `0x400443cc`, `0x400407de`, `0x4001ae4c` |

- The Syntakt has no kit library: its strings and classes name no Load Kit and no `KitLibrary`.
- Kit load and kit reload are two routines. Load assigns a kit object (`FUN_40036bfc`); reload decodes the saved kit over the kit (DT2 `0x40044536`, DN2
  `0x40040948`, ST `0x4001b070`). The track sound reload is DT2 `0x400484dc`, DN2 `0x400446c2`, ST `0x4001e412`. No reload is hooked.
- The undo of a cleared sequence also writes the kit back (the same undo routine), so that hook compares the two kits sound by sound and marks only the tracks
  whose sound record differs. A knob turned after the clear ends what can be undone: the same keys then clear again and the knob keeps its value (DT2, emulator). The records of a kit's sounds lie one after the other; their size is the distance from the record of track 1 to that of track 2.
- The kit load hooks are for DT2 and DN2 alone, and required there: a port that lacks their sites is refused when the service is packed.
- A change of pattern re-points the sounds to another kit record and runs none of these routines.
- The record of the live kit's value object (`*(KitActive + 0x10)`) does not change with the pattern, so it cannot name the kit. A kit write names its kit by
  where its first sound lies in the project's data: the record plus `[sound_knobs] sounds_off` (`0x34` on DT2 and DN2, `0x2a` on ST).
- Measured on the emulator with the hooks (`sound-replacements.device.test.ts`, DT2, DN2 and ST): each write above marks its tracks; a knob, a
  saved sound or kit, a chosen machine or filter type, a temporary and a track reload, a pattern change, a cleared sequence with its undo and a reload of the
  service do not. Not measured: kit load to an empty pattern, SysEx kit load, a kit or pattern clear.

## Which project the marks belong to **[D]**

A project load puts other kits at the same places, so the marks need a fact that changes with it: the **live stamp**, `*(data + 8)` with `data = *(Project + 0x10)`
([finding 229](229-project-slot-records.md), [236](236-fx-values-outside-stock-files.md) section 7: a load and a New give a new stamp; a save, a save-as and an edit keep
it). The port value `cf.project.value.live_stamp_off` reads the offset from the stamp writer (DT2 `0x40041c96`, DN2 `0x4003e38c`, ST `0x400183d6`: one hash,
displacement 8). Marks of another stamp are none; a hook needs no second site, and nothing has to clear the marks.

## One taker

A reader takes the marks away (`dk_device_knobs_replaced_take`), so only one module can: `snapshots`. A second one would take them from the first without a notice,
and the service cannot know its caller (an export gets no module). At the second real use, give each mark a stamp of one running count of the service and let each
reader keep the stamp that it saw last (with the live stamp, so another project starts again).

