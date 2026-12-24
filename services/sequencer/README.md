# sequencer service

The trig pipeline of the step sequencer as a service file (`sequencer.dks`), for Digitakt II 1.17, Digitone II 1.12 (experimental) and Syntakt 1.42 (experimental).
Plans: [sequencer](../../docs/plans/sequencer.md), [trig shaping](../../docs/plans/sequencer-change.md); structure: [design](../../docs/design/sequencer-structure.md); firmware analysis: [finding 196](../../docs/findings/196-dt2-sequencer-step-path.md).

## Owns

Which module skips which tracks, which module owns which track for trig shaping, the step masks of those tracks and their pass callbacks. `Sequencer` checks the caller and the track; `TrackSkips` and `TrackShaping` are the only writers of `TrigState`, the one object the trig interrupt and the pass clock read without entering the owner. It never changes the pattern except through `dk_sequencer_edit_trigs` and `dk_sequencer_freeze_rests`.

## Offers

The contract of each call, with its errors and costs, is its `doc` in [`sequencer.toml`](../../sdk/decl/imports/sequencer.toml).

- `dk_sequencer_open`, then `dk_sequencer_skip_tracks`: skip whole tracks. The skipped tracks are the union of every module's mask.
- Trig shaping: `dk_sequencer_shape_claim`, `_track_owner`, `_on_pass`, `_shape_mask`, `_shape_release`. A trig on a rested step is dropped. In grid recording the trig key of a rested step gets its own LED value ([finding 205](../../docs/findings/205-trig-leds-and-trig-writes.md)).
- Reading the pattern: `dk_sequencer_track_length`, `_page`, `_position` ([finding 212](../../docs/findings/212-pattern-page.md)) and `_trigs`.
- Trig edit: `dk_sequencer_edit_trigs` and `_freeze_rests` ([finding 213](../../docs/findings/213-euclid-freeze-and-trig-setters.md)).

Unloading a module lifts its claim, releases its tracks and removes its callback.

## Limits

Voice tracks only: 16 (DT2, DN2) and 12 (Syntakt), from `[capabilities] tracks`; the Syntakt FX track is never skipped or shaped. One owner per track. 8 modules can hold a pass callback. A step mask is 128 steps.

## Firmware

Two relay sites (`ports/fw/sequencer.toml`): the call of the audio-track trig builder in the step interrupt, and the trig-key LED write of the grid's step loop (UI task). Neither is optional. It reads the pass counter, current step, transport state, view page and live pattern, and edits trigs through the firmware's per-step setters; `dks/module.toml` lists each port value.

## Needs

No other service. The core's site relay and UI tick, and a port that has every value of `dks/module.toml`. A device needs a profile and a `TRIG_LOOK` (`dks/src/device_profile.rs`), or it does not build.

## Tests

`cargo test -p dkrt-svc-sequencer` (units over a fake core, the shared suite, the hooks of the file on the host) and `cargo test --manifest-path services/sequencer/dks/Cargo.toml` (the file's units); device tests in `tests/device/`.
