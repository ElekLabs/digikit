# 235: Can a service set a parameter's value through the stock setter with no page open? (DT2 1.17, DN2 1.12, Syntakt 1.42)

Marks: **[V]** verified here (a second agent checked it against image bytes), **[D]** measured or read once, **[O]** open. Nothing here is [V] yet. Probe 3 of [the extensible architecture plan](../plans/extensible-architecture.md) (sections 4.4 and 4.8). Companion of [200](200-modulation-of-module-parameters.md) (the setter without its p-lock step is the subject of that finding's lock section).

Question: can the system package (or a service) set one parameter's value on one track through the firmware's own setter, with no `ParameterPageView` open and no click flow, so that `get` and `set` of the parameter store can serve MIDI, snapshots, the sample picker and the workbench?

## 1. Result **[D]**

Yes, on all three devices. The setter takes no page; only the object it is given comes from one today, and that object can be had from the Project alone. The setter limits the value to the row's range on all three. It writes the live value only: no p-lock, with a trig held or not. Two things the call does not do, and the caller must: refuse while a mode key is held, and redraw an open page.

## 2. What was run

A throw-away raw module (`test/setval-probe`, not committed) with three SysEx commands: call a ColdFire function from the MIDI task (handler), or queue the call for the UI task (`tick`, the UI pass), and read the result. A device test drove it with the addresses of the port files: DT2 and DN2 (shot's SMP on track 1, and one stock row), Syntakt (stock TUNE on track 1 and shot's SMP on track 3, the digital tracks only; nothing on tracks 9 to 12 or the FX track). The DSP mode was `link`. Cases per device are in section 4.

## 3. How the object comes without a page **[D]**

The stock page gets the parameter object from its vtable slot 49 (offset 0xc4): a thunk that adds `view+0x68` (the Project) and jumps to a function of `(Project, code, track)`: DT2 thunk 0x400695fa to 0x40045582, DN2 0x40063ef6 to 0x40041a40, Syntakt 0x40037d70 to 0x4001c422. `view+0x68` is the Project (the same pointer as `cf.project.fn.singleton`). The function picks the Sound, Fx, Trig or Midi parameter set by the row's owner class (`FUN_400da2fa` and `FUN_400da2c6` read word 0 of the row) and indexes by track; it reads nothing from the page.

So `object = getter(project(), code, track)`, then the stock setter `cf.param.fn.set_value(object, code, raw, track, 1, 1, 1)`. The getter has no `cf.param.fn.*` port entry yet (section 6).

What the setter does (DT2 0x4003b570, DN2 0x40037326, Syntakt 0x40012b6e; the same shape) **[D]**: it reads the row range (`FUN_400da368`, DT2) and clamps `raw` to `[min, max]`; asks vtable slot 9 (0x24) whether the value is acceptable; calls vtable 0x7c (Syntakt 0x78), `SoundParameterSet::vfunc_31` 0x4003be06 on DT2, which writes the halfword `sound + 0x14 + 2 * mirror index` of the object's Sound (`param_1[4]`), and, when the notify flag is set, calls `FUN_40042af0(Project, track, code, value)` (the project change mark); then posts the observer event, or, with the redraw flag clear, calls `FUN_4002d7a4`. It never calls the p-lock setter (0x40040702): the lock is made by the page's own path (`vfunc_17` 0x4003c040, finding 200), which is not in this call.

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
- It is not a p-lock and not a knob turn: it needs no held-key logic from the firmware, and writes the base value. A caller that must not write while a mode key is held (the sample picker) checks `key_down` itself, as `services/machines` does today (`HeldKeys`); the setter does not refuse.
- A held trig does not change the setter's behaviour (it still writes the base value); so a snapshot recall during a held trig is a base write, as asked.
- The open page does not redraw by itself, so a `set` from MIDI or the workbench shows on the page only at its next paint. A caller that wants it live asks for a redraw.
- Track index is 0 based, 0 to 15 on DT2 and DN2. The Syntakt analog rule of plan section 4.8: the clamp is the stock one on the digital tracks 1 to 8, and the Syntakt function body is the same as DT2's (same hash of the first bytes, `cf.param.fn.set_value` in `ports/fw/param.toml`), but the analog tracks were not run and the Syntakt match stays `mark = "O"` for them **[O]**.

## 6. Not run, failed, open **[O]**

- (f) kit save and reload: not run. Static: the kit saver writes the Sound array (finding 200 storage), which is the word the setter writes, and the notify flag marks the project changed.
- The DSP frame word: not read (DSP mode `link`; the SHARC voice frame holds the value only at a trig, finding 64).
- A p-lock check by reading the lane map: not done; the p-lock setter is not on the call path.
- Syntakt (c): the key id the helper gives (`session.key('TRIG 1')`) is not the firmware's key index there (finding 153), so `key_down` returned 0; (g) not run. Syntakt track 2 by object value: the two objects differ and track 1 stays.
- Whether calling the setter from the UI tick races with the page paint: not measured.
- Shot's picker with a held key: the refusal is the machines service's (`HeldKeys` before `fw.store`); the setter itself writes with a mode key held. The existing device tests (`shot-picker.device.test.ts`, DT2; `syntakt/smp-click.device.test.ts`) prove the flow with its page under the list; with no page the same call works (section 4), so moving `get` and `set` to the Project-based object removes the page from the path and keeps the refusal where it is.
- The getter has no port anchor. The plan's step 4 of PR 3e needs `cf.param.fn.object_of` (hash rules for the three addresses above) in `ports/fw/param.toml`.
