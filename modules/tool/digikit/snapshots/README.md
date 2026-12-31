# digikit/snapshots

Keep and recall chosen knobs of a project. A project has 16 snapshots. The module runs on the Digitakt II, the Digitone II and the Syntakt. It is a run-time module (`.dkm`); it needs `core/ui` and the services `device-knobs`, `project` and `shortcuts`. Save the project once before you use it.

## On the device

DIGIKIT > Snapshots opens the page of the 16.

| Keys | Function |
| --- | --- |
| TRIG 1 to 16, UP, DOWN | put the cursor on a snapshot (on the page) |
| YES | set the snapshot at the cursor; the same again puts it off (on the page) |
| RIGHT, then EDIT | turn knobs, then YES: the changed knobs are kept and go back; NO: cancel |
| YES + TRIG 1 to 16 | the same over the page of the firmware |

Each pattern keeps its own way back. Not built yet: an opened snapshot, REMOVE, COPY, PASTE, CLEAR, MORPH and effect knobs.

The design, its rules and the cases that are not covered: [docs/design/snapshots.md](../../../../docs/design/snapshots.md). Tests: `tests/logic.hostc.test.ts` (the pure parts and the model test), the stories `sdk/stories/scenarios/snapshots.c` and `tests/snapshots.device.test.ts`.
