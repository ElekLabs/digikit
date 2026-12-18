# Ledger: waits of the device tests

Audit of [event-driven-device-test-audit](../event-driven-device-test-audit.md), 2026-12-16, on `origin/main` (host only, no device runs). Rule: a wait ends on a firmware event or an authoritative readback of the exact state, never on a settle, a proxy or a duration ([testing](../../TESTING.md) "Rules for tests and the gate").

## How the rows were made

A static scan of the call sites in `*.device.test.ts`, `tests/regression/runtime/**` and `packages/test-support/src/**` (tests of the host layer in `tests/regression/host/` are out of scope). A call is a `pollEmulated`, `expectPollEmulated`, `pollUntil`, an `until:` of `rt.ui`, a `ui.wait`, `waitClock`, `waitFrames`, a `ui.settle`, `stableFrameHash`, a wall timer or a wall-clock loop. The class comes from the form of the call and its predicate; the shared helpers were read by hand, the test rows were classified by pattern and are a proposal that the fix batch confirms row by row. Guards that only bound a hang (a `setTimeout` that rejects) are not waits and are left out. The wall clock of `dk-session/waits.ts` serves hardware and is not a test wait. `Devices` is the set the file runs on: `dt2,dn2` unless the path says `syntakt`. A row in `ui-demo/ui.device.test.ts` is owned by the lane tap-drop.

Classes: **EVENT** ends on a firmware event for the exact state (keep). **READBACK** ends on a readback of the exact condition (keep; an event where one exists). **SETTLE** waits for a stop of change, a first non-empty read, or two reads that agree (change). **PROXY** waits on a weaker sign than the state it needs: inputs drained (delivery, the same as `INPUT_TAKEN`), any change of the view stack, a stack depth (change). **DURATION** is a fixed emulated time that is not the workload (change). **WALL** is wall-clock time (change). **WORKLOAD** is a fixed time that is the workload (keep).

## Summary

The DURATION and WALL rows are already counted by `node tools/nx/fixed-waits.mjs` (322 fixed settles against `tools/nx/fixed-waits.baseline.json`); it only ratchets their number per file. The new ast-grep rules `tools/lint/rules/device-wait-ends-on-state.yml` add the SETTLE and PROXY patterns that are visible in the syntax (the `stableFrameHash`, `settledFrame` and `settleHang` calls, and `until: { drained: true }`). Poll predicates that compare a read with an earlier read or test a stack depth (the rest of SETTLE and the depth rows of PROXY) are not visible in the syntax without false positives and are fixed from this ledger.

| Class | Count | Verdict |
| --- | ---: | --- |
| EVENT | 35 | keep |
| READBACK | 192 | keep (event where one exists) |
| SETTLE | 34 | change |
| PROXY | 176 | change |
| DURATION | 319 | change |
| WALL | 4 | change |
| WORKLOAD | 8 | keep |
| **Total** | 768 | 533 to change |

### Shared helpers (one fix covers many tests)

| Helper | Class | Uses | Replacement |
| --- | --- | ---: | --- |
| `until: { drained: true }` (rig/ui.ts) | PROXY | 148 | make the result mandatory: `rt.ui` takes `view` (VIEW_CHANGED, class) or `event`/`state`; keep `drained` only as the delivery step inside them |
| `viewChange()` / `view: 'changed'` (panel-waits.ts) | PROXY | 19 | a view predicate on the identity of the top view (view observer `VIEW_CHANGED` where digikit/debug is loaded) |
| `ui.wait({ ms, why: SETTLE })`, `REDRAW` (panel-waits.ts) | DURATION | 207 | the event or readback of what the firmware does; a new event where none exists (per row) |
| `stableFrameHash` (panel-waits.ts) | SETTLE | 16 | wait on VIEW_CHANGED / a readback, then read the frame once; the shot step of `dev/steps.ts` the same |
| `waitPagePopupClosed` (panel-waits.ts) | DURATION | 2 | needs a new event: title-bar page popup closed (it is not a view of the stack) |
| `settledFrame` (dev/steps.ts) | SETTLE | 1 | the key script waits on the same events as tests; a frame after VIEW_CHANGED |
| `settleHang` (debug-kit.ts) | SETTLE | 1 | needs a new event: the hang is reached (a log kind of the guard) |

(Uses count the rows below that call the helper.)

## Batch 1: the shared helpers (waits-b1)

Status of the "Shared helpers" rows. Rows below keep the line numbers of the audit; a converted row is in the list here, not renumbered.

| Helper | Status |
| --- | --- |
| `until: { drained: true }` | `rt.ui` takes `{ view: NAME }` (the top view of the stack is that class, and not the one that was on top before the input; `[ui.views]` of the device files), `{ stack: fn }`, `{ event }` and `{ state }`. Converted in the helper modules: `project-menus.ts` (cursor moves, the item lists, the save and load keys end on the project event), `flows/menu.ts` (cursor moves, ABOUT), `fx-routing-ui.ts` (cursor and choice popup), `machine-list.ts` (cursor press), `sound-init.ts` (cursor moves). Left: `panel-keys.ts` (page keys), `sequencer-song.ts`, `machine-list.ts` (track select and page keys), `sound-init.ts` (track select), `panel-waits.ts` `pickSine`: no state row of the page or the selected track is known. The key's `drained` is no wait of any converted flow. |
| `viewChange()` / `view: 'changed'` | Removed. Named views in `project-menus.ts`; `topChanged` and `stackChanged` (the top view or the stack changed) where the device file names no class yet: `flows/menu.ts` (the test loads no debug module), `relay-chain`, `track-send-kit`, `project-roundtrip`, `shot-picker` (their batches). |
| `ui.wait({ ms, why: SETTLE \| REDRAW })` | `project-menus.ts` 22 to 15 fixed waits (the cursor, the item lists and the save and load keys; the command panel of MANAGE PROJECTS, the dialogs after a rename, paste and clear, and the saves without the project service stay). |
| `stableFrameHash` | `sound-init.ts` (2) and the ui-demo flips converted (a named wait, then the frame once, or a frame that differs from the old view's). The function stays for the 14 test callers of the later batches. |
| `settledFrame` | Removed: a `shot` step of `dk:dev --keys` takes the frame as it is; the script ends the wait before it with `wait:EVENT`. |
| `waitPagePopupClosed`, `settleHang` | Out of scope: need a new event. |

## Batch 2: the tests with flaky history (waits-b2)

Rows keep the line numbers of the audit. Converted rows are listed here; the rest stay as classified.

| File | Status |
| --- | --- |
| `runtime/core/tests/diag/fault-trace.device.test.ts` | Converted: rows 86 (`events.until('FX_DISABLED')`) and 161 (`events.until('MACHINE_CHANGE')`, from boot). Left: rows 156 to 160, the keys of the voice-hang flow. The chooser SRC with FUNC opens is MachineSelectionView, class `0x401f71fc` on DT2 and `0x401dfde8` on DN2 (measured from the stack after FUNC + SRC; the old `machine_list` values were MachineListView, another view; `{ view: 'machine_list' }` now ends on it in the fault-trace test). It has no Menu: in a zero-DSP probe its cursor was the high byte of the word at view + `0x1a4` (0, 1, 2, 3, 2, 1, 2 over DOWN DOWN DOWN UP UP DOWN) and the first YES set the high byte of view + `0x19c` to 2 while the second YES closed it. In the fault-trace session (DSP link, dyn-dsp-hang installed) DOWN left that byte at 0 for 5 s, so the offsets are not the cursor there: unresolved, needs a dump of the view object in that session. The file stays in the delivery-proxy list. Kept: the two WORKLOAD durations and the READBACKs of the safe boot. |
| `runtime/core/tests/relay/relay-chain.device.test.ts` | Converted: rows 27 to 47 (named views `settings`, `project_menu`, `project_list`, `moveCursor` to the rows, `closeToMain`) and each RIGHT or LEFT of the focus ends on the `MOD_LOG` row the site logs for the key. The file leaves the delivery-proxy list. Left: rows 77 and 79, the frame that must differ after RIGHT (no state of the command panel's focus is known; needs an event) keeps `stableFrameHash` and stays in the settle list. |
| `tests/regression/runtime/runtime-menu.ts` row 157 | WORKLOAD, keep: `ringWatch.none` asserts the absence of an event over a window; the window is the assertion. |
| `tests/regression/runtime/panel-waits.ts` `pickSine` and `runtime/core/tests/diag/fault-trace.device.test.ts` rows 156 to 160 | Converted (33 callers): SRC with FUNC ends on `{ view: 'machine_list' }`; each UP and DOWN on the cursor row of MachineSelectionView (the longword at view + `cursor_off`, `[ui.machine_chooser]` of the DT2 and DN2 device files, read from a dump of the view object after DOWN, UP and YES; the DN2 list skips a row, so a press ends on a row beyond the old one, not on old + 1); the first YES on the confirm word (`confirm_off`, nonzero after YES on a changed row) or the list closed, the second YES on the list leaving the stack. The earlier probe read one byte at +0x1a4 and saw no move; the cursor is the whole longword. The fault-trace test uses `pickSine(runtime, 7, 12)`; the file leaves the delivery-proxy list. |
| `services/lfo/tests/shapes/lfo-rig.ts` `SAMPLING` | WORKLOAD, open: the sampling gap is the time base of the phase-free fit (`lfo-fit.ts`, thresholds measured at 12 ms spacing over about 1.2 s). A wait on a tick or a phase advance changes the span and the fit, so a redesign (phase read with each sample, the fit against the phase) is a decision for Em, not a wait fix. The wall cost under load (83 reads, 900 s limit) is the open symptom. The LFO shape tests' other rows (redraw, page popup) need new events. |

## Batch 3 and 4 (waits-b34)

Rows keep the audit's line numbers; converted rows are listed here, the rest stay as classified.

| File | Status |
| --- | --- |
| `services/machines/tests/roundtrip/project-roundtrip.device.test.ts` | Converted: the save and the load (rows 118 to 128) run the shared project flows (`savePanelProject`, `loadPanelProject`: named views, the dialog chosen from `current_slot_byte`). Left: the panel script of `buildProject` (`drained` keys of the track, page and knob steps: no state of the selected track or the page is known). |
| `services/fx/tests/send/track-send-kit.device.test.ts` | Converted: the project save (rows 120 to 123). Left: the kit menu keys (no view class of the kit menu is known) and the NEW rows. |
| `modules/tool/digikit/track-manager/tests/track-manager.device.test.ts` | Converted: SETTINGS (`{ view: 'settings' }`), the cursor to the module row (`moveCursor`), and the YES keys that open the manager and the naming screen and save the name (`ringWatch().tap`: the key ends on VIEW_OPENED, TEXT_INPUT_OPENED, TEXT_INPUT_DONE). Left: TRIG 10 and UP (the module screen's selected track and the edited character are no readable state). |
| `services/shortcuts/tests/device/shortcuts.device.test.ts` | Open, kept as on main: DN2 project_menu is on top before it accepts NO (a conversion that ended the YES on the project_menu view change timed out on the next NO on DN2 only); find its readiness state (the menu's cursor or list-built word via menu-cursor.ts, or a VIEW_CHANGED-then-state trace). |
| `modules/tool/digikit/mantra/tests/key-capture/key-capture.device.test.ts` | Converted: the TRK hold and release, PAGE and NO end on the view stack they open or close. Left: PLAY (asserts that nothing happens). |
| `services/lfo/tests/shapes/lfo-rig.ts` `SAMPLING` | `sample` reads inside the emulator (`mem.cf.sample`, one reply) with the 12 ms emulated spacing the fit is calibrated on; the other rows (`phaseMoves`, `TRIGGER`, `SMOOTH`) stay. |

Left in batches 3 and 4 and why:

- Setup by UI (plan change: set state directly, drive the UI only where it is the subject): `setTrackMachine` replaces `pickSine` in fault-trace and debug-dsp-stats (debug module present). voice-path stays the chooser's per-device test. The other callers (reload, reload-fx, upload-faults, loaded-fx-chain, the fx send and pages tests, kit-persistence, signed-knob, note-capture, sequencer-song `programTrack`, panel-project, equiv, project-menus `sweepMachineList`, machine-own-page, machine-rows-and-source-page, project-roundtrip) run on a paused card rig without the debug module, or are chooser subjects: they need a fixture project with the track set, a mechanism that does not exist yet (open design question).

- Keys with no readable state: the selected track (TRIG n with TRK), the page of the main screen, the kit menu cursor, the module screen's track and character, the transport (PLAY and STOP: `ports/fw/sequencer.toml` has no playing flag; `playBars` is the exact wait after PLAY). A selected-track fact would end the TRIG n rows of about ten files; the stock path is `view_track(settings + 8)` through a vtable slot (finding 119), which needs a new anchor and event.
- NEW rows (about 230): wait for the typed log events ([typed-log-events](../typed-log-events.md)).
- Batch 4 beyond the files above: not started.
- Not device-proven: the heavy slots were held by other sessions for the whole window; the proof is the `test:fresh` over the changed targets (key-capture, track-manager, shortcuts, machines-roundtrip, fx-send route-kit, lfo-shape-output and lfo-shape-project; dn2 and dt2).

`ringWatch().tap` (runtime-menu.ts) is the helper for a key whose result is an event of the runtime's small ring (a runtime without the debug module).

## Files by number of waits to change

| File | Change | Keep | Helper |
| --- | ---: | ---: | --- |
| tests/regression/runtime/project-menus.ts | 38 | 5 | yes |
| services/fx/tests/send/track-send-kit.device.test.ts | 26 | 0 |  |
| runtime/platform/usb-bulk/tests/usb-bulk.device.test.ts | 22 | 0 |  |
| runtime/core/tests/reload/reload-fx.device.test.ts | 19 | 2 |  |
| services/machines/tests/roundtrip/project-roundtrip.device.test.ts | 18 | 1 |  |
| modules/machine/digikit/shot/tests/shot-picker.device.test.ts | 17 | 1 |  |
| services/fx/tests/pages/kit-persistence.device.test.ts | 16 | 0 |  |
| runtime/core/tests/diag/debug-guard.device.test.ts | 12 | 0 |  |
| runtime/core/tests/relay/relay-chain.device.test.ts | 12 | 1 |  |
| tests/regression/runtime/panel-waits.ts | 11 | 0 | yes |
| tests/regression/runtime/stock-sampler-lifetime.test.ts | 11 | 6 |  |
| services/machines/tests/rows/machine-rows-and-source-page.device.test.ts | 10 | 2 |  |
| tests/regression/runtime/fx-routing-ui.ts | 10 | 3 | yes |
| runtime/platform/ui/tests/ui-demo/ui.device.test.ts | 9 | 7 |  |
| tests/regression/runtime/fx-kit-ui.ts | 9 | 0 | yes |
| tests/regression/runtime/fx-pages-ui.ts | 9 | 0 | yes |
| tests/regression/runtime/fx-track-ui.ts | 9 | 0 | yes |
| modules/machine/digikit/shot/tests/shot-pool-planes.device.test.ts | 8 | 1 |  |
| modules/tool/digikit/track-manager/tests/track-manager.device.test.ts | 8 | 5 |  |
| services/fx/tests/send/track-send-pcm.device.test.ts | 8 | 0 |  |
| services/shortcuts/tests/device/shortcuts.device.test.ts | 8 | 5 |  |
| tests/regression/runtime/panel-project.ts | 8 | 0 | yes |
| packages/test-support/src/dev/steps.ts | 7 | 0 | yes |
| runtime/platform/plusdrive-write/tests/plusdrive-write-cuts.device.test.ts | 7 | 0 |  |
| modules/machine/digikit/shot/tests/shot-stereo-audio.device.test.ts | 6 | 0 |  |
| modules/machine/digikit/shot/tests/shot-user-samples.device.test.ts | 6 | 2 |  |
| modules/machine/digikit/shot/tests/syntakt/peer-store-sample.device.test.ts | 6 | 4 |  |
| modules/tool/digikit/mantra/tests/key-capture/key-capture.device.test.ts | 6 | 1 |  |
| runtime/core/tests/reload/reload.device.test.ts | 6 | 5 |  |
| runtime/platform/plusdrive-write/tests/plusdrive-write-files.device.test.ts | 6 | 0 |  |
| services/machines/tests/device/glyph-set.device.test.ts | 6 | 1 |  |
| services/machines/tests/rows/machine-own-page.device.test.ts | 6 | 5 |  |
| tests/regression/runtime/flows/menu.ts | 6 | 1 | yes |
| tests/regression/runtime/flows/panel-keys.ts | 6 | 0 | yes |
| modules/tool/digikit/debug/tests/debug-module.device.test.ts | 5 | 5 |  |
| modules/tool/digikit/track-solo/tests/track-solo.device.test.ts | 5 | 0 |  |
| runtime/core/tests/diag/fault-trace.device.test.ts | 5 | 10 |  |
| runtime/core/tests/settings/settings.device.test.ts | 5 | 0 |  |
| runtime/platform/ui/tests/ui-views/ui-views.device.test.ts | 5 | 7 |  |
| services/fx/tests/send/track-send-knobs.device.test.ts | 5 | 2 |  |
| services/machines/tests/voice/voice-path.device.test.ts | 5 | 3 |  |
| tests/regression/runtime/machine-list.ts | 5 | 1 | yes |
| tests/regression/runtime/sequencer-song.ts | 5 | 1 | yes |
| modules/tool/digikit/mantra/tests/rested-steps-silent.device.test.ts | 4 | 1 |  |
| runtime/core/tests/settings/settings-api.device.test.ts | 4 | 0 |  |
| runtime/platform/plusdrive-write/tests/plusdrive-write-hash.device.test.ts | 4 | 0 |  |
| services/fx/tests/pages/signed-knob.device.test.ts | 4 | 1 |  |
| services/sequencer/tests/device/sequencer-audio.device.test.ts | 4 | 0 |  |
| services/sequencer/tests/device/sequencer-length.device.test.ts | 4 | 1 |  |
| services/sequencer/tests/device/sequencer.device.test.ts | 4 | 0 |  |
| tests/regression/runtime/sound-init.ts | 4 | 1 | yes |
| tests/regression/runtime/stock-pool-borrow.test.ts | 4 | 2 |  |
| modules/machine/digikit/shot/tests/shot-dsp-link.device.test.ts | 3 | 0 |  |
| modules/tool/digikit/debug/tests/parameter-observer.device.test.ts | 3 | 2 |  |
| modules/tool/digikit/usb-fast/tests/usb-fast-mode.device.test.ts | 3 | 0 |  |
| runtime/core/tests/services/providers.device.test.ts | 3 | 0 |  |
| runtime/platform/plusdrive-write/tests/plusdrive-write-levers.device.test.ts | 3 | 0 |  |
| runtime/platform/usb-bulk-audio/tests/usb-bulk-audio.device.test.ts | 3 | 0 |  |
| services/fx/tests/send/second-send-effect.device.test.ts | 3 | 0 |  |
| services/lfo/tests/shapes/lfo-shape-project.device.test.ts | 3 | 0 |  |
| services/machines/tests/native-page/native-page.device.test.ts | 3 | 0 |  |
| tests/regression/runtime/card-rig.ts | 3 | 3 | yes |
| modules/machine/digikit/shot/tests/shot-supersede.device.test.ts | 2 | 1 |  |
| modules/machine/digikit/shot/tests/smp-turn.device.test.ts | 2 | 8 |  |
| modules/machine/digikit/shot/tests/syntakt/smp-click.device.test.ts | 2 | 2 |  |
| modules/tool/digikit/remote/tests/remote-input.device.test.ts | 2 | 0 |  |
| runtime/apps/digikit-menu/tests/zero/menu.device.test.ts | 2 | 1 |  |
| runtime/core/tests/file-write/file-write.device.test.ts | 2 | 0 |  |
| runtime/core/tests/reload/reload-menus.device.test.ts | 2 | 3 |  |
| runtime/core/tests/storage/card-guard.device.test.ts | 2 | 0 |  |
| runtime/platform/sdhc-large/tests/sdhc-large.device.test.ts | 2 | 0 |  |
| services/fx/tests/routes/route-persistence.device.test.ts | 2 | 0 |  |
| services/lfo/tests/shapes/lfo-shape-output.device.test.ts | 2 | 2 |  |
| services/machines/tests/device/glyph-peer.device.test.ts | 2 | 1 |  |
| services/machines/tests/ext-facts/site-task-context.device.test.ts | 2 | 1 |  |
| tests/regression/runtime/debug-kit.ts | 2 | 0 | yes |
| modules/machine/digikit/shot/tests/shot-pool-unload.device.test.ts | 1 | 0 |  |
| modules/machine/digikit/shot/tests/syntakt/peer-load-rate.device.test.ts | 1 | 1 |  |
| modules/machine/digikit/shot/tests/syntakt/smp-turn.device.test.ts | 1 | 8 |  |
| modules/tool/digikit/usb-fast/tests/usb-fast.device.test.ts | 1 | 0 |  |
| packages/emulator/tests/checkpoint-resume/checkpoint-resume.device.test.ts | 1 | 3 | yes |
| packages/test-support/src/scheduled-turns.ts | 1 | 0 | yes |
| runtime/apps/digikit-menu/tests/apply-live.device.test.ts | 1 | 8 |  |
| runtime/core/tests/boot/safe-mode-key.device.test.ts | 1 | 1 |  |
| runtime/core/tests/boot/safe-mode.device.test.ts | 1 | 3 |  |
| runtime/core/tests/ext-facts/reader-grace.device.test.ts | 1 | 2 |  |
| runtime/core/tests/storage/card-images.device.test.ts | 1 | 0 |  |
| runtime/core/tests/transfer/upload-faults.device.test.ts | 1 | 0 |  |
| runtime/core/tests/transfer/upload.device.test.ts | 1 | 0 |  |
| tests/regression/runtime/file-catalog.test.ts | 1 | 2 |  |
| tests/regression/runtime/files-api.test.ts | 1 | 11 |  |
| tests/regression/runtime/glyph-screen.ts | 1 | 0 | yes |
| tests/regression/runtime/guest-mailbox.ts | 1 | 1 | yes |
| tests/regression/runtime/memaudit-kit.ts | 1 | 0 | yes |
| tests/regression/runtime/memaudit-suite.ts | 1 | 0 | yes |
| tests/regression/runtime/note-capture.ts | 1 | 0 | yes |
| tests/regression/runtime/panel-ops.ts | 1 | 0 | yes |
| tests/regression/runtime/runtime-menu.ts | 1 | 3 | yes |

## Rows

Columns: line, what the call waits for, class, the replacement signal, devices.

### modules/machine/digikit/shot/tests/shot-dsp-link.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 42 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 54 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 55 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### modules/machine/digikit/shot/tests/shot-picker.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 36 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 78 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 90 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 92 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 96 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 115 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 120 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 130 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 135 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 144 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 153 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 160 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 181 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 187 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 190 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 215 | a predicate on the view stack (identity) | READBACK | keep; VIEW_CHANGED where the observer is loaded | dt2,dn2 |
| 221 | any change of the view stack (not the identity of the view) | PROXY | VIEW_CHANGED with the mapped class (view observer), or a view predicate on the identity | dt2,dn2 |
| 225 | any change of the view stack (not the identity of the view) | PROXY | VIEW_CHANGED with the mapped class (view observer), or a view predicate on the identity | dt2,dn2 |

### modules/machine/digikit/shot/tests/shot-pool-planes.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 97 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 111 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 123 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 157 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 162 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 183 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 223 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 248 | the load did not start | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 281 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### modules/machine/digikit/shot/tests/shot-pool-unload.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 52 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### modules/machine/digikit/shot/tests/shot-stereo-audio.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 37 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 69 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 127 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 146 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 168 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 173 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### modules/machine/digikit/shot/tests/shot-supersede.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 17 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 32 | L did not start | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 40 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### modules/machine/digikit/shot/tests/shot-user-samples.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 134 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 139 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 183 | a read that agrees with the previous reads | SETTLE | the exact event or value | dt2,dn2 |
| 220 | a read that agrees with the previous reads | SETTLE | the exact event or value | dt2,dn2 |
| 242 | expect(value).toBeGreaterThanOrEqual(frames) | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 390 | a read that agrees with the previous reads | SETTLE | the exact event or value | dt2,dn2 |
| 456 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 501 | expect(value).toBe(0x4000) | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### modules/machine/digikit/shot/tests/smp-turn.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 31 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 98 | a runtime event: .until( 'MACHINE_TYPE_ASSIGNED' | EVENT | keep | dt2,dn2 |
| 132 | a state readback | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 139 | a state readback | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 141 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 150 | a turn of +1 on SMP moves it to slot 1 | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 153 | a turn of -1 on SMP moves it back to slot 0 | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 156 | slot 1 again | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 164 | the base slot stays 1 after a turn under a step key | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 175 | a turn of the stock TUNE knob moves its word by one semitone | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### modules/machine/digikit/shot/tests/syntakt/peer-load-rate.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 21 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | st |
| 78 | a runtime event: .until('POOL_LOAD' | EVENT | keep | st |

### modules/machine/digikit/shot/tests/syntakt/peer-store-sample.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 38 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | st |
| 100 | the tail of an earlier note ends | DURATION | needs the event of what the firmware does (name per row at fix time) | st |
| 108 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | st |
| 110 | a fixed emulated time: await waitClock(emulatorClock(session), noteMs - 120); | WORKLOAD | keep (the duration is the workload) | st |
| 161 | a runtime event: .until( 'MACHINE_TYPE_ASSIGNED' | EVENT | keep | st |
| 178 | a runtime event: .until('POOL_LOAD' | EVENT | keep | st |
| 219 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | st |
| 228 | the stored TUNE word of track 3 follows ENC A | READBACK | keep; an event where one exists for the value | st |
| 279 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | st |
| 293 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | st |

### modules/machine/digikit/shot/tests/syntakt/smp-click.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 25 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | st |
| 57 | a runtime event: .until( 'MACHINE_TYPE_ASSIGNED' | EVENT | keep | st |
| 79 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | st |
| 120 | SMP follows the picked slot (finding 178: dk_param_set on st) | READBACK | keep; an event where one exists for the value | st |

### modules/machine/digikit/shot/tests/syntakt/smp-turn.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 24 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | st |
| 59 | a runtime event: .until( 'MACHINE_TYPE_ASSIGNED' | EVENT | keep | st |
| 84 | a turn of +1 on SMP moves it to slot 1 | READBACK | keep; an event where one exists for the value | st |
| 86 | a state readback | READBACK | keep; an event where one exists for the value | st |
| 92 | a turn of -1 on SMP moves it back to slot 0 | READBACK | keep; an event where one exists for the value | st |
| 94 | slot 1 again | READBACK | keep; an event where one exists for the value | st |
| 101 | the base slot stays 1 after a turn under a step key | READBACK | keep; an event where one exists for the value | st |
| 113 | a turn of the stock TUNE knob moves its word, which the peer folds into SHOT\ | READBACK | keep; an event where one exists for the value | st |
| 114 | a state readback | READBACK | keep; an event where one exists for the value | st |

### modules/tool/digikit/debug/tests/debug-dsp-stats.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 66 | a runtime event: .until('DSP_SWEEP' | EVENT | keep | dt2,dn2 |

### modules/tool/digikit/debug/tests/debug-heap.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 30 | a runtime event: .until(...args | EVENT | keep | dt2,dn2 |

### modules/tool/digikit/debug/tests/debug-module.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 59 | a log read (a log kind is present) | READBACK | an event wait: rt.listen().until(kind) | dt2,dn2 |
| 197 | a log read (a log kind is present) | READBACK | an event wait: rt.listen().until(kind) | dt2,dn2 |
| 214 | a runtime event: .until('PARAM_CHANGE' | EVENT | keep | dt2,dn2 |
| 216 | a runtime event: .until('PARAM_CHANGE' | EVENT | keep | dt2,dn2 |
| 241 | a fixed emulated time: await waitFrames(runtime, 3000); | WORKLOAD | keep (the duration is the workload) | dt2,dn2 |
| 273 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 275 | the popup closes; no state row | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 277 | the SETTINGS page has no state row | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 280 | the DIGIKIT page has no state row | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 283 | a state read that is non-empty or has changed | SETTLE | the exact value or an event | dt2,dn2 |

### modules/tool/digikit/debug/tests/debug-observers.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 80 | a fixed emulated time: await waitFrames(rt, 600); | WORKLOAD | keep (the duration is the workload) | dt2,dn2 |
| 99 | a fixed emulated time: await waitFrames(rt, 600); | WORKLOAD | keep (the duration is the workload) | dt2,dn2 |

### modules/tool/digikit/debug/tests/debug-periodic.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 16 | a fixed emulated time: await waitFrames(runtime, 48_000); | WORKLOAD | keep (the duration is the workload) | dt2,dn2 |

### modules/tool/digikit/debug/tests/parameter-observer.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 58 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 82 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 84 | a runtime event: event: 'VIEW_CHANGED' | EVENT | keep | dt2,dn2 |
| 92 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 124 | a runtime event: .until(feedback | EVENT | keep | dt2,dn2 |

### modules/tool/digikit/debug/tests/setup.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 41 | a runtime event: .until('MACHINE_CHANGE' | EVENT | keep | dt2,dn2 |
| 73 | a runtime event: .until('PARAM_CHANGE' | EVENT | keep | dt2,dn2 |

### modules/tool/digikit/mantra/tests/key-capture/key-capture.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 29 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 40 | a state readback | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 49 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 51 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 54 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 59 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 61 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |

### modules/tool/digikit/mantra/tests/rested-steps-silent.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 45 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 133 | emulated time did not pass for the silent capture | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 139 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 145 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 146 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |

### modules/tool/digikit/probe/tests/sharc-probe.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 17 | ${FRAMES} frames | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 56 | beacon words | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### modules/tool/digikit/remote/tests/remote-input.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 32 | remote keys do not pass the input queue | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 76 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### modules/tool/digikit/track-manager/tests/track-manager.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 21 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 61 | a state readback | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 82 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 83 | SETTINGS did not open | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 85 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 86 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 92 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 93 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 97 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 98 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 100 | the manager screen is not the top view again | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 121 | TRK did not push the track selection | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 129 | the overlay stayed | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### modules/tool/digikit/track-solo/tests/track-solo.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 31 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 47 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 52 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 53 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 58 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |

### modules/tool/digikit/usb-fast/tests/usb-fast-mode.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 11 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 13 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 20 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### modules/tool/digikit/usb-fast/tests/usb-fast.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 373 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### modules/tool/tools/bootscreen/tests/bootscreen.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 26 | expect(value).toBe(1) | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 36 | expect(value).toBe(1) | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 68 | expect(value).toBe(1) | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### packages/emulator/tests/checkpoint-resume/checkpoint-resume.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 62 | the boot ends its stable period | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 106 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 178 | the boot ends its stable period | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 228 | the boot ends its stable period | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### packages/emulator/tests/daemon/card-mirror.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 34 | mirror: ${mirrored} | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### packages/emulator/tests/sharc-semantics/sharc-semantics.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 74 | a full ring (one run and a margin) | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 83 | expect(value).toBe(true) | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 140 | three runs of the facts stream | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### packages/test-support/src/dev/emu.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 108 | a runtime event: .until(kind | EVENT | keep | dt2,dn2 |

### packages/test-support/src/dev/steps.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 85 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 95 | frame settles | SETTLE | the exact event or value | dt2,dn2 |
| 136 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 137 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 138 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 140 | key script wait:MS | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 142 | frame holds still (two reads agree) | SETTLE | the event or readback the screen reaches; shots: view observer VIEW_CHANGED then frame once | dt2,dn2 |

### packages/test-support/src/scheduled-turns.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 43 | the stock value settles after the last event (nothing observable) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### runtime/apps/digikit-menu/tests/apply-live.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 65 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 77 | MODULES rows | READBACK | keep; PARAM_CHANGE where the value has an event | dt2,dn2 |
| 82 | the row is checked or unchecked | READBACK | keep; PARAM_CHANGE where the value has an event | dt2,dn2 |
| 85 | APPLY n CHANGE? opened | READBACK | keep; PARAM_CHANGE where the value has an event | dt2,dn2 |
| 92 | b loaded | READBACK | keep; PARAM_CHANGE where the value has an event | dt2,dn2 |
| 98 | MODULES scanned again: a and b checked and loaded | READBACK | keep; PARAM_CHANGE where the value has an event | dt2,dn2 |
| 107 | a unloaded | READBACK | keep; PARAM_CHANGE where the value has an event | dt2,dn2 |
| 117 | the transport plays | READBACK | keep; PARAM_CHANGE where the value has an event | dt2,dn2 |
| 139 | the device restarted | READBACK | keep; PARAM_CHANGE where the value has an event | dt2,dn2 |

### runtime/apps/digikit-menu/tests/zero/menu.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 29 | SETTINGS on the view stack | READBACK | keep; PARAM_CHANGE where the value has an event | dt2,dn2 |
| 31 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 55 | a state read that is non-empty or has changed | SETTLE | the exact value or an event | dt2,dn2 |

### runtime/core/tests/boot/boot-restart.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 59 | the first boot ends its stable period | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 81 | the new boot (record seq ${seq}) ends its stable period | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### runtime/core/tests/boot/core-only.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 138 | the daemon installed the new boot and it reached its main screen | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### runtime/core/tests/boot/module-selection.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 41 | the first boot ends its stable period | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 83 | the first boot ends its stable period | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 113 | the second boot ends its stable period | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 129 | the first boot ends its stable period | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 159 | the first boot ends its stable period | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### runtime/core/tests/boot/safe-mode-key.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 41 | expect(value).toBe(1) | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 59 | 150 frames of the released key reach the firmware | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### runtime/core/tests/boot/safe-mode.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 104 | the stable period of the safe boot ends | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 116 | the stable period ends | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 140 | word at an address stops changing (two reads agree) | SETTLE | needs a new event: the hang is reached (fault/log kind), or a readback of the exact fault word | dt2,dn2 |
| 212 | waitFor | READBACK | keep | dt2,dn2 |

### runtime/core/tests/diag/debug-guard.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 47 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 52 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 55 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 67 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 70 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 78 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 81 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 82 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 84 | a poll of the guard's words is a second apart | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 87 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 106 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 107 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### runtime/core/tests/diag/fault-trace.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 22 | a fixed emulated time: await waitClock(emulatorClock(session), blocks / 1.5); | WORKLOAD | keep (the duration is the workload) | dt2,dn2 |
| 40 | waitFor | READBACK | keep | dt2,dn2 |
| 41 | waitFor | READBACK | keep | dt2,dn2 |
| 86 | the guard switched the row off (a log kind is present) | READBACK | an event wait: rt.listen().until(kind) | dt2,dn2 |
| 107 | a fixed emulated time: await waitFrames(runtime, BLOCKS_PAST_THE_LIMIT); | WORKLOAD | keep (the duration is the workload) | dt2,dn2 |
| 126 | waitFor | READBACK | keep | dt2,dn2 |
| 127 | waitFor | READBACK | keep | dt2,dn2 |
| 156 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 157 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 158 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 159 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 160 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 161 | the run-time machine is on track 1 (a log kind is present) | READBACK | an event wait: rt.listen().until(kind) | dt2,dn2 |
| 172 | waitFor | READBACK | keep | dt2,dn2 |
| 173 | waitFor | READBACK | keep | dt2,dn2 |

### runtime/core/tests/ext-facts/reader-grace.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 102 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 112 | the UI loop and the scheduler switches are not both in the trace | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 115 | retrying read | READBACK | keep | dt2,dn2 |

### runtime/core/tests/file-write/file-write.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 71 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 126 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### runtime/core/tests/live-services/live-service-start.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 49 | the BgWorker waits at its job loop before the load | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### runtime/core/tests/relay/relay-chain.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 27 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 31 | any change of the view stack (not the identity of the view) | PROXY | VIEW_CHANGED with the mapped class (view observer), or a view predicate on the identity | dt2,dn2 |
| 32 | any change of the view stack (not the identity of the view) | PROXY | VIEW_CHANGED with the mapped class (view observer), or a view predicate on the identity | dt2,dn2 |
| 33 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 34 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 35 | any change of the view stack (not the identity of the view) | PROXY | VIEW_CHANGED with the mapped class (view observer), or a view predicate on the identity | dt2,dn2 |
| 40 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 46 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 47 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 54 | the rows of the relay did not run often enough | READBACK | an event wait: rt.listen().until(kind) | dt2,dn2 |
| 77 | frame holds still (two reads agree) | SETTLE | the event or readback the screen reaches; shots: view observer VIEW_CHANGED then frame once | dt2,dn2 |
| 78 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 79 | frame holds still (two reads agree) | SETTLE | the event or readback the screen reaches; shots: view observer VIEW_CHANGED then frame once | dt2,dn2 |

### runtime/core/tests/relay/relay-task.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 26 | the save job did not reach the row | READBACK | an event wait: rt.listen().until(kind) | dt2,dn2 |

### runtime/core/tests/reload/reload-fx.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 87 | a runtime event: .until('MODULE_COMMIT' | EVENT | keep | dt2,dn2 |
| 98 | ${why}: FX_SLOTS and SEND_SLOTS reach ${JSON.stringify(want)} | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 134 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 157 | the UI loop sends the changed knob to the DSP row (no observable state of the transfer) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 174 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 197 | the UI loop sends the knob to the new DSP row (no observable state of the transfer) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 203 | the effect page is drawn (no observable state of the redraw) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 204 | frame holds still (two reads agree) | SETTLE | the event or readback the screen reaches; shots: view observer VIEW_CHANGED then frame once | dt2,dn2 |
| 206 | the view redraws after the unload (no observable state of the redraw) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 207 | frame holds still (two reads agree) | SETTLE | the event or readback the screen reaches; shots: view observer VIEW_CHANGED then frame once | dt2,dn2 |
| 213 | the effect page is drawn (no observable state of the redraw) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 214 | frame holds still (two reads agree) | SETTLE | the event or readback the screen reaches; shots: view observer VIEW_CHANGED then frame once | dt2,dn2 |
| 226 | the UI loop sends the knob to the new DSP row (no observable state of the transfer) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 234 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 236 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 239 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 244 | the kit loader runs and the firmware redraws (the load counter is read after) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 266 | the UI loop reads the amount and hands it to the DSP row (no observable state of the transfer) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 279 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 292 | the amount goes to the new DSP row (no observable state of the transfer) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 296 | the amount goes to the new DSP row (no observable state of the transfer) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### runtime/core/tests/reload/reload-menus.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 40 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 49 | a state readback after the input | READBACK | keep; PARAM_CHANGE where the value has an event | dt2,dn2 |
| 135 | a runtime event: .until(...args | EVENT | keep | dt2,dn2 |
| 142 | a state readback | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 160 | the heap after the warm-up cycle holds still (the warm-up retire is drained) | SETTLE | the exact event or value | dt2,dn2 |

### runtime/core/tests/reload/reload.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 161 | a fixed emulated time: await waitClock(rt.clock, 400); // the note sounds for 400 e | WORKLOAD | keep (the duration is the workload) | dt2,dn2 |
| 203 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 220 | the transport starts | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 224 | the transport stops | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 225 | the second STOP resets the transport | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 277 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 335 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 365 | the reload of the machine finished | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 568 | the absent machine reads MISS after the restart | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 584 | the session is stable (the boot counter is back to 0) before the restart | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 589 | waitFor | READBACK | keep | dt2,dn2 |

### runtime/core/tests/services/providers.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 147 | the hook's log line: no event marks it | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 152 | the SETTINGS rebuild after the tap: no event marks it | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 279 | the hook of the new copy logs a hit after the SETTINGS tap | SETTLE | VIEW_CHANGED with the mapped class of the expected view (view observer), not a depth | dt2,dn2 |

### runtime/core/tests/settings/settings-api.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 70 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 92 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 121 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 153 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### runtime/core/tests/settings/settings.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 65 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 79 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 83 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 99 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 150 | the first settings write reaches the card | SETTLE | the identity of the view (view observer) or the exact value | dt2,dn2 |

### runtime/core/tests/storage/card-guard.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 99 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 119 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### runtime/core/tests/storage/card-images.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 418 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### runtime/core/tests/storage/storage.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 103 | expect(value | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### runtime/core/tests/transfer/upload-faults.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 236 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### runtime/core/tests/transfer/upload.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 668 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |

### runtime/platform/dynfx/tests/loaded-fx-chain.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 145 | waitFor | READBACK | keep | dt2,dn2 |

### runtime/platform/fx/tests/patched-dsp-startup.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 73 | the DSP frame count advances | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### runtime/platform/input/tests/input-adapter.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 72 | waitFor | READBACK | keep | dt2,dn2 |
| 73 | input probe imports core/input | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 85 | panel TURN ${delta} delivered through UART | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### runtime/platform/plusdrive-write/tests/plusdrive-write-cuts.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 27 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 35 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 60 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 66 | the UI pass runs the recovery again | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 81 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 87 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 120 | the runtime's recovery runs: it does not touch the file | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### runtime/platform/plusdrive-write/tests/plusdrive-write-files.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 13 | the boot recovery of the staging folder | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 45 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 90 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 123 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 143 | the recovery | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 154 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### runtime/platform/plusdrive-write/tests/plusdrive-write-hash.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 13 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 34 | the runtime's idle point: the rebuild of the table (and the removal of the staging folder) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 69 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 85 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### runtime/platform/plusdrive-write/tests/plusdrive-write-levers.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 22 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 37 | the batch ends: the table is rebuilt | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 95 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### runtime/platform/sdhc-large/tests/sdhc-large.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 58 | the boot recovery of the staging folder | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 59 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### runtime/platform/ui/tests/settings-page/settings-page.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 87 | the settings record was written to the store | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### runtime/platform/ui/tests/ui-demo/ui.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 45 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 60 | the main screen is not on the view stack | SETTLE | VIEW_CHANGED with the mapped class of the expected view (view observer), not a depth | dt2,dn2 |
| 63 | retrying read | READBACK | keep | dt2,dn2 |
| 65 | SETTINGS on the view stack | READBACK | keep; PARAM_CHANGE where the value has an event | dt2,dn2 |
| 73 | the toggle event | READBACK | keep; PARAM_CHANGE where the value has an event | dt2,dn2 |
| 74 | the toggle did not redraw | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 83 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 85 | the value did not rise | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 86 | the value did not redraw | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 109 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 136 | the message is not on the view stack | PROXY | VIEW_CHANGED with the mapped class of the expected view (view observer), not a depth | dt2,dn2 |
| 142 | the message did not close on NO | PROXY | VIEW_CHANGED with the mapped class of the expected view (view observer), not a depth | dt2,dn2 |
| 148 | ${tag} is not on the view stack | PROXY | VIEW_CHANGED with the mapped class of the expected view (view observer), not a depth | dt2,dn2 |
| 151 | ${tag} did not close on NO | PROXY | VIEW_CHANGED with the mapped class of the expected view (view observer), not a depth | dt2,dn2 |
| 185 | the main screen is not back | PROXY | VIEW_CHANGED with the mapped class of the expected view (view observer), not a depth | dt2,dn2 |
| 187 | the toast is still on the main screen | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### runtime/platform/ui/tests/ui-views/ui-views.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 60 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 87 | a state readback | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 129 | a runtime event: .until('VIEW_OPENED' | EVENT | keep | dt2,dn2 |
| 130 | a runtime event: .until('VIEW_CLOSED' | EVENT | keep | dt2,dn2 |
| 131 | a runtime event: .until('TEXT_INPUT_OPENED' | EVENT | keep | dt2,dn2 |
| 133 | the depth of the view stack | PROXY | VIEW_CHANGED with the mapped class of the expected view (view observer), not a depth | dt2,dn2 |
| 135 | the main screen is not on the view stack | SETTLE | VIEW_CHANGED with the mapped class of the expected view (view observer), not a depth | dt2,dn2 |
| 139 | SETTINGS did not open | PROXY | VIEW_CHANGED with the mapped class of the expected view (view observer), not a depth | dt2,dn2 |
| 172 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 253 | the open SETTINGS list still has the rows of the unloaded module | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 272 | the SETTINGS list of the reloaded module has no rows | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 274 | the SETTINGS list was not built again after the unload | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### runtime/platform/usb-bulk-audio/tests/usb-bulk-audio.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 61 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 83 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 90 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### runtime/platform/usb-bulk/tests/usb-bulk.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 112 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 131 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 144 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 169 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 187 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 194 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 254 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 276 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 293 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 317 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 328 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 331 | the second dTD holds two packets and stays open | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 334 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 340 | the completions of the last pieces | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 344 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 350 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 368 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 406 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 433 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 461 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 501 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 537 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### services/fx/tests/pages/kit-persistence.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 133 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 191 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 192 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 195 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 202 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 203 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 204 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 219 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 247 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 250 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 252 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 253 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 254 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 259 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 260 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 261 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |

### services/fx/tests/pages/signed-knob.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 76 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 77 | NO_PAGE_STATE | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 92 | fast encoder events: the legacy burst spacing | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 94 | the MIX knob is at its end | READBACK | keep; PARAM_CHANGE where the value has an event | dt2,dn2 |
| 144 | NO_PAGE_STATE | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### services/fx/tests/routes/route-persistence.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 73 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 75 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |

### services/fx/tests/send/second-send-effect.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 20 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 21 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 24 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### services/fx/tests/send/track-send-kit.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 29 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 32 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 33 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 35 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 39 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 42 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 48 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 56 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 66 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 67 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 68 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 73 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 74 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 77 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 91 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 98 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 99 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 101 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 107 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 109 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 116 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 117 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 120 | any change of the view stack (not the identity of the view) | PROXY | VIEW_CHANGED with the mapped class (view observer), or a view predicate on the identity | dt2,dn2 |
| 121 | any change of the view stack (not the identity of the view) | PROXY | VIEW_CHANGED with the mapped class (view observer), or a view predicate on the identity | dt2,dn2 |
| 122 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 123 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### services/fx/tests/send/track-send-knobs.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 30 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 32 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 35 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 37 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 48 | the send amount of track 1 reaches the registry row | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 59 | the send amount of track 2 reaches the registry row | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 65 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### services/fx/tests/send/track-send-pcm.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 29 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 31 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 33 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 49 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 77 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 81 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 83 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 85 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |

### services/lfo/tests/shapes/lfo-shape-output.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 66 | CC 106 = 7 stores the stock maximum RAND without a shape | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 115 | CC 106 = 7 stores WAVE 0x0700 with a shape loaded | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 223 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 224 | frame holds still (two reads agree) | SETTLE | the event or readback the screen reaches; shots: view observer VIEW_CHANGED then frame once | dt2,dn2 |

### services/lfo/tests/shapes/lfo-shape-project.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 31 | frame holds still (two reads agree) | SETTLE | the event or readback the screen reaches; shots: view observer VIEW_CHANGED then frame once | dt2,dn2 |
| 117 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 118 | frame holds still (two reads agree) | SETTLE | the event or readback the screen reaches; shots: view observer VIEW_CHANGED then frame once | dt2,dn2 |

### services/machines/tests/device/glyph-peer.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 66 | a runtime event: .until( 'MACHINE_TYPE_ASSIGNED' | EVENT | keep | dt2,dn2 |
| 77 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 79 | frame holds still (two reads agree) | SETTLE | the event or readback the screen reaches; shots: view observer VIEW_CHANGED then frame once | dt2,dn2 |

### services/machines/tests/device/glyph-set.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 86 | a runtime event: .until('MACHINE_TYPE_ASSIGNED' | EVENT | keep | dt2,dn2 |
| 117 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 119 | frame holds still (two reads agree) | SETTLE | the event or readback the screen reaches; shots: view observer VIEW_CHANGED then frame once | dt2,dn2 |
| 140 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 141 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 142 | frame holds still (two reads agree) | SETTLE | the event or readback the screen reaches; shots: view observer VIEW_CHANGED then frame once | dt2,dn2 |
| 145 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |

### services/machines/tests/ext-facts/site-task-context.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 35 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 36 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 42 | a probed site was not hit by the project save and load | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### services/machines/tests/native-page/native-page.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 86 | the panel tick drains its accumulated delta in bounded chunks | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 92 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 119 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### services/machines/tests/roundtrip/project-roundtrip.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 83 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 96 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 101 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 103 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 105 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 106 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 108 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 109 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 110 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 112 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 113 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 117 | any change of the view stack (not the identity of the view) | PROXY | VIEW_CHANGED with the mapped class (view observer), or a view predicate on the identity | dt2,dn2 |
| 118 | any change of the view stack (not the identity of the view) | PROXY | VIEW_CHANGED with the mapped class (view observer), or a view predicate on the identity | dt2,dn2 |
| 120 | the name, save | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 121 | SAVE | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 126 | any change of the view stack (not the identity of the view) | PROXY | VIEW_CHANGED with the mapped class (view observer), or a view predicate on the identity | dt2,dn2 |
| 127 | any change of the view stack (not the identity of the view) | PROXY | VIEW_CHANGED with the mapped class (view observer), or a view predicate on the identity | dt2,dn2 |
| 128 | the load of the project: no event either | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 166 | ${label}: no module is still loading its DSP part | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### services/machines/tests/rows/machine-own-page.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 58 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 60 | title-bar page popup closes (4400 emulated ms from the key) | DURATION | needs a new event: popup closed (not a view of the stack) | dt2,dn2 |
| 62 | frame holds still (two reads agree) | SETTLE | the event or readback the screen reaches; shots: view observer VIEW_CHANGED then frame once | dt2,dn2 |
| 80 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 124 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 125 | the audio mirror holds the committed type | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 132 | the TX frame carries the machine type of track 1 | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 144 | the Sound words hold the defaults of the machine | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 156 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 157 | the SYN key shows the page: the frame is not the one before | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 176 | the held voice engine word equals the Sound word of Dyn Alpha | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### services/machines/tests/rows/machine-rows-and-source-page.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 30 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 32 | title-bar page popup closes (4400 emulated ms from the key) | DURATION | needs a new event: popup closed (not a view of the stack) | dt2,dn2 |
| 34 | frame holds still (two reads agree) | SETTLE | the event or readback the screen reaches; shots: view observer VIEW_CHANGED then frame once | dt2,dn2 |
| 82 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 84 | the DSP type cache of track 1 holds the machine type | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 91 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 129 | a read that agrees with the previous reads | SETTLE | the exact event or value | dt2,dn2 |
| 156 | the SRC page view holds ${pages} page(s) | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 179 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 184 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 200 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 206 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |

### services/machines/tests/voice/voice-path.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 89 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 90 | the tail of an earlier note (the fixture plays 0.67 s) ends | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 100 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 134 | a runtime event: .until('MACHINE_CHANGE' | EVENT | keep | dt2,dn2 |
| 146 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 162 | a runtime event: .until( 'MACHINE_TYPE_ASSIGNED' | EVENT | keep | dt2,dn2 |
| 170 | the peer voice host reports the fixture voice type installed | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 237 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |

### services/project/tests/project-boot.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 67 | a runtime event: .until('STABLE' | EVENT | keep | dt2,dn2 |
| 68 | ${USER} answers its read command | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 101 | the list knows the file of the first slot | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### services/project/tests/project-reload.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 82 | a state readback | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 99 | a runtime event: .until('STABLE' | EVENT | keep | dt2,dn2 |
| 147 | the job ended | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 165 | a runtime event: .until('STABLE' | EVENT | keep | dt2,dn2 |
| 174 | a runtime event: .until('PROJECT_LOADED' | EVENT | keep | dt2,dn2 |

### services/project/tests/project.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 123 | a state readback | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 129 | ${USER} is loaded | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 135 | the put ran | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 143 | ${why}: ${USER} read 0x${value.toString(16)} | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 171 | a runtime event: .until('STABLE' | EVENT | keep | dt2,dn2 |
| 221 | a runtime event: .until('PROJECT_MODULE' | EVENT | keep | dt2,dn2 |
| 222 | a runtime event: .until('PROJECT_MODULE' | EVENT | keep | dt2,dn2 |
| 248 | E: the pasted file of slot 3 appears | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 267 | a state readback | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 285 | G: the list knows the files | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 298 | G: the summary of slot 1 is read | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 313 | G: the settings of the fixture in slot 1 are read | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 328 | G: the file of slot 1 is read | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 363 | H: the summary of slot 1 counts the 12 listed modules | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 375 | H: the modules from ${seenIds.length} are read | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### services/samples/tests/device/samples-store-live.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 117 | waitFor | READBACK | keep | dt2,dn2 |
| 119 | the samples store lists the folder after the restart | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 122 | retrying read | READBACK | keep | dt2,dn2 |

### services/sequencer/tests/device/sequencer-audio.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 35 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 50 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 55 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 56 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |

### services/sequencer/tests/device/sequencer-length.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 24 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 57 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 61 | n >= PASSES | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 73 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 74 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |

### services/sequencer/tests/device/sequencer.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 29 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 49 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 53 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 54 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |

### services/shortcuts/tests/device/shortcuts.device.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 27 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 59 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 60 | SETTINGS did not open | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 67 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 71 | SETTINGS is not the top view again | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 75 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 76 | YES alone did not open the submenu | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 78 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 79 | NO did not close the submenu | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 80 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 81 | NO did not leave SETTINGS | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 84 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 85 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |

### tests/regression/runtime/card-rig.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 219 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 228 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 298 | the UI loop was reached (safe mode: ${safe}) | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 321 | the restarted core-only boot was installed | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 334 | the restarted boot reached its main screen | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 422 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### tests/regression/runtime/debug-kit.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 82 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 95 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### tests/regression/runtime/dsp-cache-registers.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 91 | the DSP frame count advances | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### tests/regression/runtime/dsp-ddr-monitor.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 113 | the DSP frame count advances | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### tests/regression/runtime/file-catalog.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 105 | wall-clock timer | WALL | guard only (hang bound), not a readiness wait: keep | dt2,dn2 |
| 113 | expect(value).toBe(true) | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 155 | expect(value).toBe(2) | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### tests/regression/runtime/files-api.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 147 | wall-clock timer | WALL | guard only (hang bound), not a readiness wait: keep | dt2,dn2 |
| 156 | expect(value).toBe(true) | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 170 | waitFor | READBACK | keep | dt2,dn2 |
| 171 | expect(value).toContain('test/files-proof') | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 220 | expect(value).toBe(2) | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 308 | expect(value).toBe(1) | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 317 | a state readback | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 318 | a state readback | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 322 | a state readback | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 325 | a state readback | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 328 | expect(value).toBe(-1) | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 337 | a state readback | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### tests/regression/runtime/flows/menu.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 24 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 25 | this input path has no drained state | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 31 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 36 | any change of the view stack (not the identity of the view) | PROXY | VIEW_CHANGED with the mapped class (view observer), or a view predicate on the identity | dt2,dn2 |
| 48 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 52 | the cursor redraw before a frame checkpoint | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 69 | ABOUT page is complete | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### tests/regression/runtime/flows/panel-keys.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 9 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 11 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 15 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 16 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 19 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 20 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### tests/regression/runtime/fx-boot-inspection.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 36 | the expected modules and results | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### tests/regression/runtime/fx-evidence.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 53 | the expected modules and results | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 67 | a state readback | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### tests/regression/runtime/fx-kit-ui.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 30 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 53 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 58 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 59 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 63 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 66 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 67 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 69 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 73 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |

### tests/regression/runtime/fx-pages-ui.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 23 | fast encoder events: the legacy burst spacing | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 25 | trailing settle after an encoder burst | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 49 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 60 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 65 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 73 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 78 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 82 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 89 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |

### tests/regression/runtime/fx-routing-ui.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 47 | the choice popup ${what} | READBACK | keep; PARAM_CHANGE where the value has an event | dt2,dn2 |
| 59 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 62 | SETTINGS on the view stack | READBACK | keep; PARAM_CHANGE where the value has an event | dt2,dn2 |
| 70 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 71 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 72 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 77 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 78 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 83 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 84 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 89 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 102 | the DSP rows run on routes ${want} | READBACK | keep; PARAM_CHANGE where the value has an event | dt2,dn2 |
| 113 | a state read that is non-empty or has changed | SETTLE | the exact value or an event | dt2,dn2 |

### tests/regression/runtime/fx-track-ui.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 79 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 86 | spacing of the encoder events | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 88 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 102 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 106 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 107 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 108 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 109 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 113 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |

### tests/regression/runtime/glyph-screen.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 98 | a read compared with a previous read or a non-empty depth | SETTLE | the identity of the view (view observer) or the exact value | dt2,dn2 |

### tests/regression/runtime/guest-mailbox.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 184 | stateName(n)).join(' | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 221 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### tests/regression/runtime/input-drain.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 6 | boot input has finished before pausing | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### tests/regression/runtime/machine-list.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 96 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 104 | the machine list is the top view | READBACK | keep; PARAM_CHANGE where the value has an event | dt2,dn2 |
| 118 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 155 | a state read that is non-empty or has changed | SETTLE | the exact value or an event | dt2,dn2 |
| 191 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 192 | frame holds still (two reads agree) | SETTLE | the event or readback the screen reaches; shots: view observer VIEW_CHANGED then frame once | dt2,dn2 |

### tests/regression/runtime/memaudit-kit.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 211 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### tests/regression/runtime/memaudit-suite.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 303 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### tests/regression/runtime/midi.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 22 | a state readback | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### tests/regression/runtime/module-install.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 101 | waitFor | READBACK | keep | dt2,dn2 |
| 114 | modules ${want.join(' ')} not listed | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 118 | retrying read | READBACK | keep | dt2,dn2 |

### tests/regression/runtime/note-capture.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 56 | the last frames of the note reach the capture | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### tests/regression/runtime/panel-ops.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 8 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### tests/regression/runtime/panel-project.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 47 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 50 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 57 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 59 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 60 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 62 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 66 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 67 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |

### tests/regression/runtime/panel-waits.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 19 | a read that agrees with the previous reads | SETTLE | the exact event or value | dt2,dn2 |
| 52 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 53 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 56 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 57 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 60 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 61 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 63 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 64 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 65 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 66 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |

### tests/regression/runtime/project-log.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 85 | a state readback | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### tests/regression/runtime/project-menus.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 23 | a predicate on the view stack (identity) | READBACK | keep; VIEW_CHANGED where the observer is loaded | dt2,dn2 |
| 35 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 36 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 45 | any change of the view stack (not the identity of the view) | PROXY | VIEW_CHANGED with the mapped class (view observer), or a view predicate on the identity | dt2,dn2 |
| 46 | any change of the view stack (not the identity of the view) | PROXY | VIEW_CHANGED with the mapped class (view observer), or a view predicate on the identity | dt2,dn2 |
| 47 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 48 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 49 | any change of the view stack (not the identity of the view) | PROXY | VIEW_CHANGED with the mapped class (view observer), or a view predicate on the identity | dt2,dn2 |
| 57 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 67 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 68 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 69 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 73 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 104 | any change of the view stack (not the identity of the view) | PROXY | VIEW_CHANGED with the mapped class (view observer), or a view predicate on the identity | dt2,dn2 |
| 105 | any change of the view stack (not the identity of the view) | PROXY | VIEW_CHANGED with the mapped class (view observer), or a view predicate on the identity | dt2,dn2 |
| 106 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 108 | a runtime event: .until('PROJECT_SAVED' | EVENT | keep | dt2,dn2 |
| 113 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 125 | any change of the view stack (not the identity of the view) | PROXY | VIEW_CHANGED with the mapped class (view observer), or a view predicate on the identity | dt2,dn2 |
| 128 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 129 | any change of the view stack (not the identity of the view) | PROXY | VIEW_CHANGED with the mapped class (view observer), or a view predicate on the identity | dt2,dn2 |
| 130 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 134 | a runtime event: .until('PROJECT_LOADED' | EVENT | keep | dt2,dn2 |
| 136 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 157 | the slot: opens the name editor (the tap leaves the view stack unchanged, viewlog) | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 158 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 161 | a runtime event: .until('PROJECT_SAVED' | EVENT | keep | dt2,dn2 |
| 162 | the dialog is closed inside the PROJECT menu: its depth is not shown to differ from the open menu | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 163 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 185 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 188 | a runtime event: .until('PROJECT_LOADED' | EVENT | keep | dt2,dn2 |
| 189 | as in saveProjectAs: no view change shown | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 190 | the firmware acts on its own (nothing observable named) | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 201 | a random name | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 202 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 203 | the rename writes the slot header | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 213 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 215 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |
| 216 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 217 | the paste runs with a progress dialog that takes the keys | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 224 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 225 | the clear writes the card with a progress dialog | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 235 | firmware redraw after a panel input | DURATION | VIEW_CHANGED for the page or a readback of the page state | dt2,dn2 |

### tests/regression/runtime/ready.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 46 | a state readback | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### tests/regression/runtime/remote.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 31 | installed remote module enables its commands | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 75 | remote release timed out | READBACK | keep; an event where one exists for the value | dt2,dn2 |

### tests/regression/runtime/runtime-menu.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 53 | retrying read | READBACK | keep | dt2,dn2 |
| 61 | retrying read | READBACK | keep | dt2,dn2 |
| 139 | the log event ${kind} | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 157 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### tests/regression/runtime/sequencer-song.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 12 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 29 | n >= bars | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 50 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 59 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 60 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 61 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |

### tests/regression/runtime/sound-init.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 24 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 31 | frame holds still (two reads agree) | SETTLE | the event or readback the screen reaches; shots: view observer VIEW_CHANGED then frame once | dt2,dn2 |
| 32 | the input is taken (inputs drained: delivery, not the result) | PROXY | the exact result: view observer VIEW_CHANGED for the view, PARAM_CHANGE or a readback for a value | dt2,dn2 |
| 34 | frame holds still (two reads agree) | SETTLE | the event or readback the screen reaches; shots: view observer VIEW_CHANGED then frame once | dt2,dn2 |
| 36 | the sound of track ${track} holds its default LFO destinations and depths | READBACK | keep; PARAM_CHANGE where the value has an event | dt2,dn2 |

### tests/regression/runtime/stock-pool-borrow.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 114 | expect(value).toBe(2) | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 192 | a state readback | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 217 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 219 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 297 | wall-clock timer | WALL | guard only (hang bound), not a readiness wait: keep | dt2,dn2 |
| 301 | wall-clock timer | WALL | guard only (hang bound), not a readiness wait: keep | dt2,dn2 |

### tests/regression/runtime/stock-sampler-lifetime.test.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 162 | expect(value).toBeGreaterThanOrEqual(96000) | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 199 | the main UI of the stock image | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 234 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 236 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 251 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 300 | expect(value).toBe(expectedA.toString('hex')) | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 317 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 325 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 365 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 369 | expect(value).toBe(expectedB.toString('hex')) | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 395 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 473 | the SAMPLING pages draw slowly | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 509 | expect(value).toBe(expectedA) | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 530 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 540 | expect(value).toBe(slot2Before.ptr) | READBACK | keep; an event where one exists for the value | dt2,dn2 |
| 549 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |
| 560 | a fixed emulated time | DURATION | needs the event of what the firmware does (name per row at fix time) | dt2,dn2 |

### tests/regression/runtime/unload-live.ts

| Line | Waits for | Class | Replacement | Devices |
| ---: | --- | --- | --- | --- |
| 13 | the unload of ${modulePath} finished | READBACK | keep; an event where one exists for the value | dt2,dn2 |
