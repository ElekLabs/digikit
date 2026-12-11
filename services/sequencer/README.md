# sequencer service

The trig pipeline of the step sequencer as a service file (`sequencer.dks`): it takes the entry of the voice-track trig builder through the core site relay and skips the trigs of tracks that modules have claimed.
Plan: [sequencer](../../docs/plans/sequencer.md); firmware analysis: [finding 196](../../docs/findings/196-dt2-sequencer-step-path.md).

- Devices: Digitakt II 1.17, Digitone II 1.12 (experimental) and Syntakt 1.42 (experimental). Voice tracks only: 16, 16 and 12 (`[capabilities] tracks`). The Syntakt FX track (index 12) is never skipped.
- Imports for modules: `dk_sequencer_open` gives a module its handle; `dk_sequencer_skip_tracks(handle, mask)` skips exactly the tracks of `mask` (bit `t`: track `t`; 0 skips none), replacing the module's earlier mask.
  A bit at or above the device's track count is refused with `E_RANGE`. The skipped tracks are the union of every module's mask; unloading a module lifts its claim.
- Owners: `Sequencer` (the service; reads the track count from the device profile at start), `SkipClaims` (one mask per module), `Silence` (the combined mask the interrupt reads, one word), `TrigBuild`, `TrigPipeline`, `Verdict`.
- Tests: `cargo test -p dkrt-svc-sequencer` and `cargo test --manifest-path services/sequencer/dks/Cargo.toml` (units over a fake core); device tests in `tests/device/`.
