# @digi/target

The layer between a test (or the workbench) and one connected target, the emulator or a device. Plan: `docs/plans/target-layer.md`.
Phase 2 holds `Input`; `Target`, `Capabilities` and `Capture` follow.

## MIDI

A target's MIDI is not here: it is `DkSession.sendMidi` (the transport of each target implements `DkTransport.sendMidi`), and the workbench's
owner of when it may be sent is `packages/workbench-core/src/transfer/target-midi.ts`, beside the app's target, jobs and connection.

## Input

`Input` is the key path of one target: `button(key, down)`, `tap(key, holdMs)` (press, wait on the clock, release; the release is also sent when the press or the wait fails),
`turn(encoder, detents)`. `button` and `turn` take an optional `{ signal, ms }`, `tap` applies it to the press; the remote path forwards them to the request, the panel path ignores them.

| Backend | Constructor | Works on |
| --- | --- | --- |
| panel | `Input.panel(port, clock, keys, { instrPerMs })`: the daemon's virtual panel; `tap` schedules the release in the daemon and waits until emulated time passed `release_at` | the emulator |
| remote | `Input.remote(session, clock, keys)`: digikit/remote (`remoteKey`, `remoteTurnOnce`) | the emulator and a device |

`keys` is the device's key table (`button(key)`, `encoder(key)`), injected so this package holds no device data; test code builds it with `deviceKeys(device)` of `@digi/test-support`,
which also re-exports `Input`. `port` and `session` are the structural slices `PanelPort` and `RemotePort` (a daemon client, a `DkSession`).

A test gets one from the rig (`runtime.ui` is built on the panel) or builds it with the constructors. Scheduled encoder bursts (`scheduledTurns`, `turnTo`) stay emulator-only in `test-support`.
Not yet switched (phase 2b): `Session.press` callers and the audition code (`project-panel.ts`, `capture.ts`, `effect-target-test.ts`).
