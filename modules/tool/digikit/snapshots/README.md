# digikit/snapshots

Keep and recall chosen knobs of a project. A project has 16 snapshots. The module runs on the Digitakt II, the Digitone II and the Syntakt. It is a run-time module (`.dkm`); it needs `core/ui` and the services `device-knobs`, `project` and `shortcuts`. Save the project once before you use it.

## On the device

DIGIKIT > Snapshots opens the page of the 16.

| Keys | Function |
| --- | --- |
| TRIG 1 to 16, UP, DOWN | put the cursor on a snapshot (on the page) |
| YES | open the snapshot at the cursor; on an empty one, start EDIT (on the page) |
| RIGHT | the menu: EDIT, SET A, SET B, MORPH, COPY, PASTE, CLEAR (on the page) |
| any knob | move between A (left) and B (on the page of MORPH) |
| YES, NO | put MORPH off; go back (on the page of MORPH) |
| FUNC + REC, FUNC + STOP, FUNC + PLAY | COPY, PASTE, CLEAR (on the page) |
| EDIT | turn knobs, then YES: the changed knobs are kept and go back; NO: cancel |
| YES + TRIG 1 to 16 | set snapshot 1 to 16; the same again puts it off (on each screen and over the page of the firmware) |
| UP, DOWN, FUNC + UP, FUNC + DOWN | move in the knobs of an opened snapshot |
| LEFT | show the knobs of one track (in an opened snapshot) |
| RIGHT, then REMOVE | take the knob out of the snapshot (in an opened snapshot) |

On the screens of the module, FUNC + REC, STOP and PLAY never reach the firmware. YES in a menu acts at its release. Each pattern keeps its own way back. REMOVE, PASTE and CLEAR of a snapshot that is on first give the user's own values back. What COPY keeps is gone when the
module is unloaded. Not built yet: effect knobs.

When you load, paste or clear a sound on a track, or load another kit, that track leaves the snapshot or MORPH that is on. The new sound plays as it was made, and off
does not change it. The next snapshot applies to it.

MORPH moves the knobs from snapshot A to snapshot B. A knob that you turn stays yours until you put MORPH off. A control change moves MORPH: LEARN ACTION of MIDI MAPPINGS offers it.

The design, its rules and the cases that are not covered: [docs/design/snapshots.md](../../../../docs/design/snapshots.md). Tests: `tests/logic.hostc.test.ts` (the pure parts, and the model test over all sequences of two operations, the named ones that once found a fault and 6,000 random ones, and a second time with small setting parts: a new find
is added to `found_once` in `tests/model/model.c`), `tests/model-*.integration.test.ts` (all sequences of three, a file for each start: `pnpm nx:pilot run digikit/snapshots:test-host-integration`), the stories `sdk/stories/scenarios/snapshots.c` and `tests/snapshots.device.test.ts`.
