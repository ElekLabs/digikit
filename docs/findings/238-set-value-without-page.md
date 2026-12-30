# 238: Can a service set a parameter's value through the stock setter with no page open? (DT2 1.17, DN2 1.12, Syntakt 1.42)

Marks: **[V]** verified here (a second agent checked it against image bytes), **[D]** measured or read once, **[O]** open. Nothing here is [V] yet. Probe 3 of [the extensible architecture plan](../plans/extensible-architecture.md) (sections 4.4 and 4.8). Companion of [200](200-module-parameter-modulation.md) (the setter without its p-lock step is the subject of that finding's lock section).

Question: can the system package (or a service) set one parameter's value on one track through the firmware's own setter, with no `ParameterPageView` open and no click flow, so that `get` and `set` of the parameter store can serve MIDI, snapshots, the sample picker and the workbench?

## 1. Result **[D]**

Yes, on all three devices. The setter takes no page; only the object it is given comes from one today, and that object can be had from the Project alone. The setter limits the value to the row's range on all three. It writes the live value only, with a trig held or not. **[C]** Not during live recording: with the flags `(1, 1, 1)` it also records a step lock (section 7.1). Two things the call does not do, and the caller must: refuse while a mode key is held, and redraw an open page.

## 2. What was run

A throw-away raw module (`test/setval-probe`, not committed) with three SysEx commands: call a ColdFire function from the MIDI task (handler), or queue the call for the UI task (`tick`, the UI pass), and read the result. A device test drove it with the addresses of the port files: DT2 and DN2 (shot's SMP on track 1, and one stock row), Syntakt (stock TUNE on track 1 and shot's SMP on track 3, the digital tracks only; nothing on tracks 9 to 12 or the FX track). The DSP mode was `link`. Cases per device are in section 4.

## 3. How the object comes without a page **[D]**

The stock page gets the parameter object from its vtable slot 49 (offset 0xc4): a thunk that adds `view+0x68` (the Project) and jumps to a function of `(Project, code, track)`: DT2 thunk 0x400695fa to 0x40045582, DN2 0x40063ef6 to 0x40041a40, Syntakt 0x40037d70 to 0x4001c422. `view+0x68` is the Project (the same pointer as `cf.project.fn.singleton`). The function picks the Sound, Fx, Trig or Midi parameter set by the row's owner class (`FUN_400da2fa` and `FUN_400da2c6` read word 0 of the row) and indexes by track; it reads nothing from the page.

So `object = getter(project(), code, track)`, then the stock setter `cf.param.fn.set_value(object, code, raw, track, 1, 1, 1)`. The getter has no `cf.param.fn.*` port entry yet (section 6).

What the setter does (DT2 0x4003b570, DN2 0x40037326, Syntakt 0x40012b6e; the same shape) **[D]**: it reads the row range (`FUN_400da368`, DT2) and clamps `raw` to `[min, max]`; asks vtable slot 9 (0x24) whether the value is acceptable; calls vtable 0x7c (Syntakt 0x78), `SoundParameterSet::vfunc_31` 0x4003be06 on DT2, which writes the halfword `sound + 0x14 + 2 * mirror index` of the object's Sound (`param_1[4]`), and, when the notify flag is set, calls `FUN_40042af0(Project, track, code, value)` (the project change mark); then posts the observer event, or, with the redraw flag clear, calls `FUN_4002d7a4`. **[C]** section 7: the flag called "notify" here is live recording, which does write a step lock; only with that flag 0 does the call never lock.

## 4. Results **[D]** (measured once each)

Values in raw units (unit * 256). `LEV` is the stock row 0xd1 (DT2: LEV; on DN2 code 0xd1 has mirror index 59 and range 0 to 0x7ffe, so it is a stock row but not LEV; the probe names it by code). `SMP` is shot's row.

| Case | DT2 1.17 | DN2 1.12 | Syntakt 1.42 |
| --- | --- | --- | --- |
| (a) page closed (SETTINGS on top), same track, UI task | set, live word and object value agree | same | no page was open; set, word and object value agree |
| (b) another track than the page's, UI task | the other track set, the page's track unchanged; the two objects differ | same (object value) | same: track 2 set, track 1 unchanged |
| (c) TRIG 1 held (`key_down` returned 1) | value written, no refusal by the setter; no p-lock call on the path (section 3); the lane map was not read | same | value written (clamped); `key_down` returned 0 for the id the test used, so the key was not proven held **[O]** |
| (d) sequencer running (PLAY) | value written, no exception | same | value written (clamped), no exception |
| (e) limit: huge and negative raw | stock LEV clamps to 0 .. 0x7f00; SMP clamps to shot's 0 .. 0xf00 (the module's own range, 16 slots) | stock row 0 .. 0x7ffe; SMP 0 .. 0xf00 | stock TUNE clamps to the row's 0x2800 .. 0x5800 (set 0x300 gives 0x2800); SMP 0 .. 0xf00 |
| (f) survives kit save and reload | not run **[O]** | not run | not run |
| (g) open page redraws | no: the frame hash was unchanged after the set (page stable beforehand) and changed only on the next key **[D]** | same | not run |
| (h) task | MIDI task and UI task both work | same | same |

(h) in detail: the MIDI command handler ran on a task stack at 0x44e14eac (DT2), the UI tick on 0x4098efa8, so they are different tasks. Both calls returned and no CPU exception was recorded afterwards. Which task is safe is not the same as which task is right: the setter posts an observer event and, with the redraw flag, touches the page's observers, which draw in the UI task. Nothing was run to find a race; the plan should call from the UI task (a `tick`) **[O]** for the race.

## 5. What the design of `list`, `get` and `set` can rely on

- `get` and `set` need no page and no click flow: `object = getter(project, code, track)`, then the stock reader (vtable 0x28 of the object) and the stock setter. Both work from the UI task and from the MIDI task.
- The setter limits to the row's range on every device, the Syntakt included, so MIDI and snapshot code needs no clamp of its own and cannot write out of range. A module row is limited to what the module declared (shot SMP 0 to 15).
- **[C]** With its fifth argument 0 (section 7) it is not a p-lock and not a knob turn: it needs no held-key logic from the firmware, and writes the base value. A caller that must not write while a mode key is held (the sample picker) checks `key_down` itself, as `services/machines` does today (`HeldKeys`); the setter does not refuse.
- A held trig does not change the setter's behaviour (it still writes the base value); so a snapshot recall during a held trig is a base write, as asked.
- The open page does not redraw by itself, so a `set` from MIDI or the workbench shows on the page only at its next paint. A caller that wants it live asks for a redraw.
- Track index is 0 based, 0 to 15 on DT2 and DN2. The Syntakt analog rule of plan section 4.8: the clamp is the stock one on the digital tracks 1 to 8, and the Syntakt function body is the same as DT2's (same hash of the first bytes, `cf.param.fn.set_value` in `ports/fw/param.toml`), but the analog tracks were not run and the Syntakt match stays `mark = "O"` for them **[O]**.

## 6. Not run, failed, open **[O]**

- (f) kit save and reload: run later for DT2 as a project save and load (section 7.2). At the time of this probe: not run. Static: the kit saver writes the Sound array (finding 200 storage), which is the word the setter writes, and the notify flag marks the project changed.
- The DSP frame word: not read (DSP mode `link`; the SHARC voice frame holds the value only at a trig, finding 64).
- A p-lock check by reading the lane map: not done; the p-lock setter is not on the call path.
- Syntakt (c): the key id the helper gives (`session.key('TRIG 1')`) is not the firmware's key index there (finding 153), so `key_down` returned 0; (g) not run. Syntakt track 2 by object value: the two objects differ and track 1 stays.
- Whether calling the setter from the UI tick races with the page paint: not measured.
- Shot's picker with a held key: the refusal is the machines service's (`HeldKeys` before `fw.store`); the setter itself writes with a mode key held. The existing device tests (`shot-picker.device.test.ts`, DT2; `syntakt/smp-click.device.test.ts`) prove the flow with its page under the list; with no page the same call works (section 4), so moving `get` and `set` to the Project-based object removes the page from the path and keeps the refusal where it is.
- The getter has no port anchor. The plan's step 4 of PR 3e needs `cf.param.fn.object_of` (hash rules for the three addresses above) in `ports/fw/param.toml`.

### 6.1 Save and load by name on DN2 1.12 **[D]**

Run once (debug run, not committed; `test/param-user`, `test/sine`, DSP mode `link`): a value set with `dk_param_set` was saved with the project (`PROJECT_SAVED`, slot 0, result 0), another value was turned in, and after a load of the project the sound held the set value (0x2000) again.

This needs the `project` service to be up, which a service is only when a loaded module needs it: here `test/project-user` was on the card too. The first tries loaded no such module, so the service was not up and no event came, though the card's selection named it.

Without the service the stock save and load are fine too **[D]**: one debug run (not committed; no module that needs `project` on the card) set the value by name, used Save Project As, turned in another value, loaded slot 001 and answered "any changes will be lost", and the sound held the set value (0x2000) again.

**[C]** An earlier run without the service left the later value (0x3000). The fault was the test helper: `loadProject` used `dirty` only with `events`, so the firmware's question was never answered and nothing was loaded.

## 7. Saving, effect knobs and the object function (second probe)

Questions: the three of `docs/design/parameter-access.md`, "To check before step 1". Method as in section 2: a throw-away raw module (`test/zz-setval`, not committed) that calls any function from the UI task, and a device test (not committed). Emulator run on **DT2 1.17 only**, DSP mode `link`, `test/sine` (machine knob, code 0x113), `test/dyn-fx-gain` (effect knob, code 0x133) and the stock code 0xd1. **DN2 1.12 and Syntakt 1.42 were not run [O]** (the emulator time limit was reached on a loaded host); what is said of them below is static.

### 7.1 The three flags of `set_value` **[C]**

The arguments after the track are not what the port signature names them:

| Argument | Port name | What it does | Evidence |
| --- | --- | --- | --- |
| fifth | `notify` | Live recording: records the value as a step lock. It calls DT2 0x40042af0, DN2 0x4003f1ae, Syntakt 0x40019150, which returns at once unless live recording is on (transport playing and a byte of UIStates, finding 147). It is **not** the project change mark. | DT2 **[D]** run, DN2 and Syntakt **[D]** static |
| sixth | `record` | Sends the value out over MIDI: vtable 0x64 (`ParameterSet::vfunc_25`) builds `0xB0` messages (DT2 0x40121c2c, 0x40121c74) when the output setting asks for it. | **[D]** static; no MIDI was captured **[O]** |
| seventh | `redraw` | 1: posts the change event of the object's array (vtable 0x10). 0: calls DT2 0x4002d7a4, DN2 0x4002585a, Syntakt 0x400a30ca instead. | **[D]** static; only 1 was run |

In live recording on DT2, with the fifth argument 1, the lock write path (0x40054ad4) ran for the machine knob, the stock knob and the effect knob; with 0 it did not run for any of them (instruction coverage) **[D]**. The lock lane itself was not read **[O]**.

So a write that must be the base value only (rule 1 of the design) passes `(0, 0, 1)`, or `(0, 1, 1)` to send MIDI too. `services/machines` passes `(1, 1, 1)`, as the stock sample list does, so a sample pick during live recording makes a lock **[D]** static.

### 7.2 Machine and stock knobs: saved and marked (DT2) **[D]**

- With flags `(0, 0, 1)` and the SRC page not opened by the call, the machine knob, the stock knob and the effect knob were set, the project saved (FUNC + SETTINGS), all three changed, and the open project loaded again from the card: all three came back (raw 0x700, 0x3300, 0x2468), and the machine's word in the sound object with them.
- The set alone marks the project as changed: after a set of the machine knob, loading another project asked "save before loading?"; with no set it did not. The same after a set of the effect knob. The stock knob was not checked alone **[O]** (it goes through the same setter and object class as the machine knob).
- Save Kit and Load Kit (the kit library) were not run **[O]**.

### 7.3 Effect knobs (DT2 run; DN2 static)

- The parameter row of an effect knob copies the owner of a stock delay, reverb or chorus row, so `object_of` gives the kit's `FxParameterSet`, and `set_value` writes `array[mirror index]`, the array that `services/fx` polls. DT2: the value was there, and the effect's DSP row word changed, so fx forwarded it **[D]**.
- **The stock page makes the same call.** A turn on the effect's page ran `set_value` (DT2 0x4003b570) and `FxParameterSet::vfunc_31` (0x4003c110), not the relative `vfunc_13` **[D]**.
- The array bound in `vfunc_31` is index < 0x47 on DT2 (0x4003c110) and < 0x65 on DN2 (0x40037d86), so all effect indices pass **[D]** static.
- **Pass track 16** (the FX track) for an effect knob. The write does not depend on the track, but the live recording call of `vfunc_31` is made only for track 16, on both devices **[D]** static.
- Kept across save and load: see 7.2; the values go into the `.dkp` part of fx (finding 236).

### 7.4 The object function

`object_of(project, code, track)` is DT2 0x40045582, DN2 0x40041a40, Syntakt 0x4001c422: on each image the view's vtable slot 49 is a thunk (DT2 0x400695fa, DN2 0x40063ef6, Syntakt 0x40037d70) that replaces the first argument by `view+0x68` and jumps there **[D]** static, a second read is still needed for [V]. The DT2 function was called in the run. A track above 16 (Syntakt: 13) is replaced by another value (0x4004abb8 of the project, Syntakt 0x4001ff74). Port entry: `cf.param.fn.object_of` in `ports/fw/param.toml` (no user yet; `port_resolve` finds it on all four images).

On Syntakt only digital tracks 1 to 8 may be given to it or to the setter (plan section 4.8); nothing enforces that in the firmware function.

### 7.5 Open **[O]**

- DN2 1.12 and Syntakt 1.42: no run of 7.1 to 7.3 (and no project save and load there).
- Syntakt: the stock TUNE code depends on the machine of the track; the row is the one with the machine's type, mirror index 0x12 and range 0x2800 to 0x5800 (read from the image).
- MIDI output, the lock lane, Save Kit and Load Kit, and the redraw of an open effect page.
