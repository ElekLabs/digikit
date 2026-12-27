# Can a run-time machine type reach a Syntakt analog track by loading

Marks: **[V]** verified against image bytes by a second agent, **[D]** measured or read once, **[O]** open, **[C]** corrects an earlier claim. Image: Syntakt OS 1.42 (st-1.42), emulator only, DSP mode `link` (no peer program runs, so nothing about sound). Branch `lane/machine-tracks` at `44f99cdc78`. Tracks are numbered 1 to 12; 9 to 12 are analog. The machine is SHOT, run-time type 64.

## Answer

- **[D]** By a project load, yes: type 64 reaches the type byte of an analog track's sound object (+0xa2). It does not reach the engine's type array (0x80002f50 + track).
- **[D]** With that type on track 9, nothing of ours wrote to the track in the steps below. All changes came from stock code.
- **[C]** The rule agreed since is that no machine type of ours is ever on tracks 9 to 12. A load and a paste can each bring one there, and both are now checked: see "Every way a sound reaches an analog track". The earlier line here (no block at loading is needed) is superseded.

## The kit load guard

**[C]** A check at loading is in place (`cf.machine.hook.kit_sound`, core/rows, `mf_kit_sound`), so the "Project load" rows below describe the image before it: with a load, tracks 9 to 12 now get their stock sound where the file has a type of 64 or more.

- **[D]** `FUN_400a76a8` (the kit loader, called only by `FUN_400a78a0`) loads the 12 track sounds with `FUN_400a6ff6` in a loop (0x400a772a to 0x400a7750; D2 = track 0 to 11, D3 = sound). Of the four calls of `FUN_400a6ff6` this is the only one for track sounds: the others fill the sound pool (`FUN_400a7328`, the project load `FUN_400ae070`) and read one sound file (`FUN_400af66a`).
- **[D]** When the loader answers 0, the loop calls `FUN_400b3db2(sound, track)`: `FUN_400b3cb0` with the track's default type (`FUN_400a6522`, table 0x4022cb78). It writes that one sound only (name, type, every parameter word, the LFO and the sound settings), not the kit and not the engine.
- **[D]** The hook runs the stock call and answers 0 for a sound with a type of 64 or more on a track that can hold no machine of ours (`MACHINE_TRACKS` of the device file: 8). 36 bytes of code and a 6-byte jump at the site.
- **[D]** The default types of the tracks 9 to 12 (words 8 to 11 of the table, read from the image) are 8, 15, 20 and 30: the factory project's track 9 holds another one (20), so the track takes its default, not what it held before.
- **[D]** Device test on the emulator (`modules/machine/digikit/shot/tests/syntakt/kit-load.device.test.ts`): a saved project with SHOT (64) on track 9 loads with type 8 and, on every parameter word, the values INIT TRACK SOUND gives; tracks 1 and 8 keep SHOT and their values; the next save writes no run-time type on tracks 9 to 12 in any stored kit.

## Every way a sound reaches an analog track

Static reading of the image (Ghidra dumps of st-1.42: every `memcpy` of 0x123 bytes, `FUN_4011613c`, and every one of 0x1618, a kit), unless a row says measured. "Permit" is `FUN_400a64f2(type, class of the track)`, which refuses a run-time type on tracks 9 to 12. The paste onto a MIDI track was run on the emulator: without the two hooks track 9 had type 64 after the paste, with them it had its default type (`paste.device.test.ts`).

| Path | Function | Permit or patched loader | Type of 64 or more on tracks 9 to 12 |
| --- | --- | --- | --- |
| Sound paste onto a synth or analog track | `FUN_4002572e` | permit; refused: type and machine words kept | no, **[D]** measured above |
| Sound paste onto a MIDI track | `FUN_400459fe`, copy at 0x40045b30 | none | was yes; checked by `cf.machine.hook.paste_sound`, **[D]** emulator |
| Undo of a MIDI preset paste | `FUN_400455ba`, copy at 0x40045670: puts back the whole sound that `FUN_40045866` kept, with no check that it is the same track | none | was yes; checked by `cf.machine.hook.paste_sound_undo`; **[O]** not reached on the panel |
| Undo of a sound paste or clear on a synth or analog track, sound load from the library | `FUN_40025976` | permit | no, **[D]** |
| Clear sound (keys, remote command 0x42/4, `FUN_40064424`) | `FUN_40025a7e` | writes the default sound of the type that track already has | no, **[D]** |
| MIDI preset paste, and the undo of a sound paste on a MIDI track | `FUN_40045866`, `FUN_40045510` | type set to 35 (MIDI); copies the 0x94 byte preset, no sound | no, **[D]** |
| Machine page paste | `FUN_4001ca90` | the setter `FUN_40025594`, permit | no, **[D]** |
| Sound browser, pool or +Drive sound to a track (keys, remote command 0x43) | `KitActive` vfunc 5 and 30, `FUN_4000ebe0` | permit | no, **[D]** |
| Sound lock | `FUN_4008b8fa` | permit; nothing stored | no, **[D]** |
| Kit load: project load, kit reload and track reload from the temporary save, +Drive kit load, SysEx receive of a kit or of a pattern with its kit | `FUN_400a78a0` to `FUN_400a76a8` (callers 0x400ae1e2, `FUN_4001b070`, `FUN_4001e412`, `FUN_4001e798`, `FUN_400aee6a`, `FUN_400af12e`) | patched loader (`cf.machine.hook.kit_sound`) | no, **[D]** project load measured |
| SysEx receive of a sound | `FUN_40106fba` to `FUN_400af66a` | writes a pool slot, never a track | no, **[D]**; pool to track is the permit row above |
| Pattern copy, paste and undo; pattern change with its kit | `FUN_4001e2a8`, `FUN_4001fa0e`, `FUN_4001ad70` | whole kits, track n to track n | no: it keeps what the source kit holds, and no kit in RAM holds one |
| Kit temporary save | `FUN_4001a458` | writes from the kit, not to it | no, **[D]** |
| New project, clear kit | `FUN_400b39f4`, `FUN_400b3384` | stock default sounds | no, **[D]** |
| Machine list closed without a choice (NO) after the active kit changed | `FUN_4000f8d6`, the revert callback `FUN_4002fff8` of `MachineListView` (registered in `FUN_40030f06`, called by `FUN_4002f346` at 0x4002f3ac) | active kit: the setter's permit; another kit: none | no, **[D]** read: the type and the track are the pair the view stored when it opened (+0x1b4, captured track), so it writes back what that track had |

**[D]** The only stores to a type byte (+0xa2 of a sound, or +0xcc of a stored kit) found in the disassembly: the setter `FUN_40025594`, the paste restore at 0x4002588c, the sound loader `FUN_400a6ff6`, the default sound `FUN_400b3cb0` and `FUN_4000f8d6`. The other `memcpy` calls of 0x123 bytes copy out to a buffer or the clipboard, or write the sound pool or a temporary: `KitActive` vfunc 29, `SoundPool` vfunc 19 and 20, `FUN_400b3dea`, `FUN_400c26be`, 0x400c2804, `FUN_400c2978`, `FUN_400c2b5c`, `FUN_40025b8c`, 0x40112d74, `MmcFs` vfunc 12, 0x4003e576, `FUN_40045866`; `FUN_4001e412` stores a sound of a kit that the patched loader read. `FUN_4000ef0c` writes 0x14 bytes of machine parameters, not the type. `FUN_400241c4` points a sound object at other data and copies nothing.

**[O]** Not excluded: an inline loop or a copy with a computed size, a store to the type byte through an indexed or computed address, and an indirect call that Ghidra does not list.

The two checks and the kit loader's use one test (`mf_barred` in `runtime/platform/rows/src/cf/st/hooks.s`): a barred sound is not copied, and the track takes the firmware's default sound (`FUN_400b3db2`). Nothing of ours writes to the sound. Cost: two hook sites of 6 bytes.

## Two places hold a type

The sound object holds the type byte at +0xa2; the pages, the knobs and MIDI read it. The engine has its own array at 0x80002f50. `mf_track_type_store` (finding 177) guards the array only.

## Routes

| Route | Type 64 in the sound | Type 64 in the array | Source |
| --- | --- | --- | --- |
| Project load (`FUN_400a6ff6`, patched to keep types below 72, no track check) | **[C]** no: the kit loader is hooked (`cf.machine.hook.kit_sound`); before the hook it was yes | no | **[D]** measured |
| Sound paste (`FUN_4002572e`) | no, the track keeps its type | no | **[D]** measured and read |
| Sound load from the library (`FUN_40025976`) | no, nothing is copied when the permit fails | no | **[D]** read only |
| Sound lock (`FUN_4008b8fa`) | not stored; the lock is ignored when the permit fails | no | **[D]** read only |
| Machine list, SETUP | no, the permit refuses | no | **[D]** read (`FUN_40025594`), finding 177 |

`FUN_400a321a` (sound to engine) asks the permit `FUN_400a64f2(type, class of the track)` before it copies.

### Project load

Type 64 was written into track 9's sound in RAM (it stands in for an edited project file), the project was saved through the panel, another project was loaded (track 9 reads 20), and the saved one was loaded again: track 9 reads 64, the array still reads 20.

### Sound paste

The sound of track 3 (SHOT) was copied (TRK + REC) and pasted (TRK + STOP). On track 9 the rest of the sound changed (name, filter, amp, LFO), the type byte stayed (64 there from the load above, restored by stock code at 0x4002588c) and the machine parameters (+0x36 to +0x49) stayed. **[O]** The same paste onto digital track 1 also kept that track's type (0) and machine parameters, so this run has no case where a paste carried type 64. Why the permit refuses there is not known.

## State after the load

- **[D]** The array keeps the previous type (20), and the track's sound pointer (0x800030c0 + 4 * 8) is cleared and stays 0. From the code of `FUN_400a321a`, the engine frame (0x800021cc + 8 * 0x8e) is not reloaded from the sound. The two projects of the run held the same sound on track 9, so the measured diff cannot show this.
- **[D]** The machine list of track 9 is the stock analog list. Both SYN pages are empty (no knobs): `TrackMachine::Barred`.
- **[D]** The filter, amp and LFO pages work as on any track: a turn writes the sound and the frame, at the same offsets as on a stock analog track.

## What was compared

Recorded for tracks 9 to 12: the sound object, the array bytes, the engine frames, the 0x7c-byte blocks at 0x80002904 + n * 0x7c, and the sound pointers. Steps on track 9 with type 64, and on track 10 with its stock type as the control: open and cancel the machine list; SYN page 1 and 2, FLTR, AMP, LFO; each knob turned, then turned with the track's trig key held.

- **[D]** Track 9, changed bytes of the sound object: none on the SYN pages; +0x4a to +0x5a on FLTR; +0x64 to +0x75 on AMP; +0x16 to +0x25 on LFO; the frame at the same offsets less 0x14. Track 10 changes these too, and +0x38 to +0x44 on the SYN pages.
- **[D]** Write watch over the areas above (second run, 4676 stores, 61 PCs): 60 PCs are in the stock image. The one outside it (0x478c2efe) is in the runtime and wrote only array bytes of tracks 9 to 12 with stock types (20 and 32): the store of `mf_track_type_store`, which it lets through for a stock type.
- **[D]** Held trig: outside grid recording the turns changed the sound object itself, so this step did not test parameter locks.

## Control of the check

**[D]** Scratch build with `machine_tracks::holds` answering true (not committed), type 64 poked into track 9: the SYN pages show SHOT's two pages, and the turns write the machine parameters (+0x38 to +0x40 of the sound and the matching frame bytes). So the comparison above does see a write of ours.

## Not covered

- **[O]** Multi-track edit: no key gesture reaches it (finding 220), and setting the selection mask (Project + 0x15e2) in RAM did not make a turn on track 3 write track 1 either, so the control failed.
- **[O]** Sound load from the library on a device or emulator; sound locks; parameter locks in grid recording and pattern storage; MIDI control; LFO modulation of a parameter; kit reload; what the analog voice plays; hardware.

## Method

One scratch Vitest file on the second-page rig of `modules/machine/digikit/shot/tests/syntakt/`, run with Vitest directly (an unregistered device test file breaks the Nx graph, so it is removed before a build). Not committed; copies and outputs are in the lane's `out/analog-check/`.
