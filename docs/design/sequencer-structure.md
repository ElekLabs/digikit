# The `sequencer` service by concept (plan step 3h, first half)

Status: agreed with Em, 2026-12-24; **built**, all four steps of section 5. Section 1 describes the service before (main after #1220). The build differs from the first design in three ways, each written below: the file's `TrigState` is reached through `TrigStateHome` (section 2), the trig look is a constant per device in the service file (section 2), and the integration test runs the DT2 build only (section 4). Rules: [architecture rules](architecture-rules.md), [service standard](service-standard.md), [firmware wiring](firmware-wiring.md). `samples` gets its own design.

## 1. Before

The service is in good shape: one noun per file, seams over the firmware, 162 tests, small device facets. What is left:

- **State lives in four global tables** (`DKRT_SEQ_SILENCE`, `_OWNERS`, `_MASKS`, `_CLOCK`), written through public functions that take no object. They cannot be plain fields of the owner, because the trig interrupt and the pass clock read them while the owner is not entered. But nothing shows who may write them, and tests share them behind a lock (`TURN`).
- **`Sequencer` does two jobs:** skipping whole tracks, and shaping the trigs of an owned track.
- 28 modules lie flat in `src/`. One import loop: `step_masks` and `mask_bits`.
- `Repeat` and `Create` are empty stages with no user.
- A missing pass counter would read as pass 0. All three devices have the counter, so this does not happen today.
- The hook list is written twice (`module.toml` and `lib.rs`). `builder.rs` holds the exports, `passes.rs` two things.
- It still uses the old contract tests.

## 2. After

```text
services/sequencer/src/
  sequencer.rs       the owner: checks the caller and the track, then asks a part
  trig_state.rs      TrigState: the state the interrupt shares with the tasks, in one object
  skipping/          skip_claims, silence
  shaping/           track_owners, step_masks, step_mask, pass_clock, pass_number, shape_log, claim_conflict
  trig/              one trig in the interrupt: trig_build, trig_pipeline, verdict
  leds/              led_write, trig_led, trig_look
  pattern/           the firmware's pattern: fields, record, trigs, step_set, step_flags, trig_edit, track_length, playhead
  firmware/          the seams: pass_counters, current_steps, transport, view_page
services/sequencer/dks/src/
  exports.rs  hooks.rs  gen_hooks.rs  firmware/  device_profile.rs
```

| Owner | Owns | Verbs |
| --- | --- | --- |
| `TrackSkips` | who wants which tracks silent, and the combined mask the interrupt reads | open, skip, release |
| `TrackShaping` | who owns a track, its step masks, its pass callback | claim, mask, release, on_pass, poll |
| `TrigPipeline` | nothing; the order of the stages | run |
| `Sequencer` | the two above | the verbs of the exports |

**`TrigState` is the one real change.** The four tables become plain values with methods, in one object, each still behind its own short masked section:

```rust
/// What the trig interrupt shares with the tasks. One instance in the service file; a test makes its own.
pub struct TrigState {
    silence: Silence,        // each a Shared of a plain table, private to its type
    owners: TrackOwners,
    masks: StepMasks,
    clock: PassClock,
}

/// Where the file's one TrigState is: `start_in`, `detach` and `pre_tick` take no argument, so a type gives it.
pub trait TrigStateHome {
    fn trig_state() -> &'static TrigState;
}

impl TrigPipeline {
    pub fn run<C: CoreApi>(core: &C, state: &TrigState, trig: &TrigBuild) -> Verdict { .. }
}
```

The service file holds the one instance (`dks/src/trig_state.rs`) and the owner and the two hooks get it by reference. The owner keeps no reference in its own memory: it asks `TrigStateHome`, as the pass clock does from `pre_tick`. The writing verbs of each table are visible in its owner's folder only, so only `TrackSkips` and `TrackShaping` can write; the interrupt's `admits` also puts a waiting mask in force. A test has its own instance, so the shared lock goes and tests run side by side. Nothing outside the service reads the old names (checked in tests and tools).

The masked sections stay as short as today: one table each, never two nested.

**Smaller changes**

- `mask_bits` becomes `StepMask`, a type with `plays(step)`; the loop is gone.
- `Repeat`, `Create` and `Change` go; the pipeline has the two stages that exist. A new stage is added when it has a user.
- The pass counter and the transport test become required names. A port without one fails the build (3d PR B), so the "read 0 when absent" path is deleted.
- `Taken` becomes `ClaimConflict`.
- `TracksFacet` goes: it only returns the track count, which is a fact of `DeviceProfile`. The trig look is two numbers per device with one reader, so it is a constant per device in the service file (`TRIG_LOOK`, `dks/src/device_profile.rs`), not a device fact: `plain` is what the stock step loop writes (finding 205), `rested` is our choice. No facet is left; a device without the constant does not compile.

## 3. Not in this step

- **Limits in the ledger** (3c): the 8 pass callbacks. It changes what a refused module is told, so it comes with the other limits.
- New features (ratchets, generators), and any change of what a module calls. The 13 exports keep names, arguments and answers.

## 4. Tests

- **Unit:** each part on its own object: skips, claims, masks and passes from plain values. The 162 tests are kept, moved to the part they test, without the lock.
- **Contract:** the standard service suite; run for the three devices.
- **Integration:** one case (`tests/trig_path.rs`): a relay frame goes in, the answer to skip or play comes out, through the hook and the state of the service file. It is the file built for the host with the default feature (DT2), not the packed object. The DN2 and Syntakt builds are not run on the host: the repo runs a service file's own crate with its default features only, so only the device tests cover their hooks.
- **Device:** the five existing files stay as they are for this PR. A file is deleted later only when a lower test runs the real code on both sides.

## 5. One PR

| Step | Content | Proof |
| --- | --- | --- |
| 1 | Hook list generated; file moves into folders | same bytes; moved-lines check |
| 2 | `StepMask`, empty stages gone, names | host tests |
| 3 | `TrigState`, `TrackSkips`, `TrackShaping` | host tests; instruction count of the hook before and after |
| 4 | Standard suite and the integration test | tests only |

One device run at the end: the five sequencer tests on the devices they name, listed with minutes before it starts.

**Size:** no more memory; the four tables only move. The code should not grow by more than 200 bytes per device; the PR reports it.

**Risk:** the hook runs in the sequencer's interrupt. The steps of one trig are counted before and after in the emulator; if they rise by more than 5%, step 3 is changed before it ships.
