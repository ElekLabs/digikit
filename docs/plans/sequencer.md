# Sequencer service: the trig pipeline

Status: agreed with Em on 2026-12-08. First user: the track-solo module. Builds on the site relay ([site-relay](site-relay.md)) and finding 194 (the DT2 sequencer step path).

## 1. Goal

The sequencer service is mechanism; policy lives in modules. Several modules (track solo, mute, step components, generative sequencers) can act on the same playback without competing: each stage of a fixed pipeline has one rule for combining modules, and anything scarce is a declared resource.

## 2. The pipeline

Every sequencer tick, for each audio track (at most 16 builder calls per tick, from the vector 121 interrupt at INTC level 2), the firmware is about to build a trig. The service runs that trig through four stages in a fixed order:

```
pattern trig ─┐
              ├─▶ 1. Silence ─▶ 2. Change ─▶ 3. Repeat ─▶ sound
generator ────┘    (solo, mute)   (step        (ratchets,
     ▲                             components)  scheduling)
 4. Create (generators claim tracks; their trigs enter the same stages)
```

| Stage | What modules do | How several modules combine | Built |
| --- | --- | --- | --- |
| Silence | skip a track's trigs | a track is skipped if any module skips it (union of masks); order does not matter | now |
| Change | edit a trig: note, velocity, length | in callback order (`callback_order`, ties by service name hash); each sees the previous result | empty stage |
| Repeat | ratchets, timing | in callback order | empty stage |
| Create | generate trigs on tracks a module owns | each generator owns its tracks; a second claim of a track is refused | empty stage |

Silence needs no module code in the interrupt: a module sets a mask from task context, the interrupt reads one word. Change, Repeat and Create need module code at the trig (callbacks) and more firmware work: the site relay's current site is the builder *call*, before the event exists, so it can skip a trig but not edit one. Change needs a site at builder exit (finding 194: event+0x26..0x28 for note, velocity, length); Repeat the schedule call (0x400d82fe on DT2); Create a way to emit events (the firmware's own event allocation and schedule, as the DN2 interrupt does before its builder call). A generator may instead run in task context and write steps ahead of the playhead; that choice is made with the Create stage.

## 3. Owners

Service crate `services/sequencer` (`dkrt-svc-sequencer`) and its file `services/sequencer/dks`:

| Owner | What it is | State (private) | Verbs |
| --- | --- | --- | --- |
| `Sequencer` | the service's owner and lifecycle root (task side) | its `SkipClaims` | `start_in`, `stop`, `attach`, `detach`; `open(consumer)`, `skip_tracks(consumer, mask)` (typed; the C calls are glue in `dks/src/builder.rs`); no carry |
| `SkipClaims` | who wants which tracks silent (replaces the prototype's `MuteClaims`) | one 16-bit skip mask per consumer | `set(consumer, mask)`, `release(consumer)`, `combined()` |
| `Silence` | stage 1: the combined mask the interrupt reads, a `Shared` static next to the owner (`DKRT_SEQ_SILENCE`, readable by symbol for device tests) | one word | `publish(core, mask)` (owner only), `admits(core, track)` |
| `TrigBuild` | one trig the firmware is about to build, decoded from the relay frame (exists) | track, pattern, step, ... (read-only) | `from_frame` |
| `TrigPipeline` | runs one trig through the stages in order; an associated function over the statics, because interrupt code may not enter the owner (its busy state is a task rule) | none | `run(core, &TrigBuild) -> Verdict` |
| `Verdict` | the pipeline's answer | `Play` or `Skip` | `action()`: `Continue` or `Consumed(TrigBuild::NO_EVENT)` |
| `Change`, `Repeat`, `Create` | stages 2-4, empty: they pass the trig on | none | none yet |

Files: `sequencer.rs`, `skip_claims.rs`, `silence.rs`, `trig_build.rs`, `trig_pipeline.rs` (the empty stages live in it until they hold code), `verdict.rs`; unit tests beside each on `FakeCore`.

Track-solo module (`modules/tool/<author>/track-solo` or the kind the module skill gives; policy only):

| Owner | State | Verbs |
| --- | --- | --- |
| `Solo` | the soloed tracks | `toggle(track)`, `clear()`, `skip_mask()`: every track but the soloed ones, none when nothing is soloed |

Input: the module depends on the `shortcuts` service, which owns every key binding (the sequencer service itself does not). The module declares one action in its `module.toml`: hold a key, press any of the 16 track keys (a key-group binding, which the shortcuts service gains in this milestone; the callback gets the track key's index). Each toggle calls `dk_sequencer_skip_tracks(seq, solo.skip_mask())`. Declared defaults, user overrides as shortcuts settings, the binding list and clash resolution are the shortcuts plan ([shortcuts](shortcuts.md)).

## 4. Flow

```
TASK (user acts)                                       INTERRUPT (each builder call)
key combo (shortcuts) -> Solo.toggle(3)
dk_sequencer_skip_tracks(seq, mask)
  -> Sequencer.skip_tracks(module, mask)
  -> SkipClaims.set(module, mask)
  -> Silence.publish(SkipClaims.combined())  --word-->  hook isr_build_trig_call
                                                        TrigBuild::from_frame
                                                        TrigPipeline::run: Silence.admits(track)?
                                                          Change / Repeat / Create (empty)
                                                        Verdict -> Action
```

One masked write on the task side, one masked read in the interrupt; no locks, no module code in the interrupt.

## 5. Where it registers in the service contract

Nothing new in the contract; the pipeline uses the slots every service has.

| Contract slot | Where | Use |
| --- | --- | --- |
| `service!(...)` | `dks/src/lib.rs` | owner `Sequencer`, the relay hook, the exports, `parts = []` |
| hook entry (relay row) | `dks/src/hooks.rs` `isr_build_trig_call` | decode, `TrigPipeline::run`, `Verdict::action` |
| `Provider` lifecycle | `src/sequencer.rs` | `start_in`: empty claims, publish 0; `detach(consumer)`: release, publish; `stop`: clear, publish |
| exports (`sdk/sdk.toml`, generated `gen_exports.rs`) | `dks/src/builder.rs` | `dk_sequencer_open(ctx, &seq)` and `dk_sequencer_skip_tracks(seq, mask)` replace `dk_sequencer_track_mute`; the handle is the calling module's row, so a module sets only its own claim |
| `callback_order` | `dks/module.toml` (700) | orders the sequencer's relay row if another service shares the site |
| module side | the solo module's import and its `shortcuts` use | loading makes it a consumer; unloading calls `detach`, which releases its tracks |

Lifecycle: start, nothing silenced; a module sets its mask; a module unloads and its tracks are released (a removed module never leaves tracks silent); a service reload is refused while playing (`E_RELOAD_PLAYING`), and no claim is carried across a reload: the consumers reload with the service (the core takes them down first, so their rows are released) and re-send their masks from `init`. A module that wants its policy state (for example which tracks are soloed) to survive a reload carries it itself.

## 6. Resources: what can conflict and where it is checked

A resource is counted capacity a service declares (`[[service.resource]]`); consumers claim units; the `ResourceLedger` (`dkrt-fit`) checks a plan before anything loads. Packing resources into headers is RC3 work ([runtime contract and lifecycle](runtime-contract-and-lifecycle.md)); until then the owning service enforces its claims.

| Stage | Conflict | Mechanism |
| --- | --- | --- |
| Silence | none: combined by union | no resource; `SkipClaims` is bookkeeping |
| Change | order only | `callback_order` |
| Create | tracks: two generators cannot own the same track | resource `tracks` for the count (ledger, at plan time); which track is the service's check (refuse a second claim), at plan time when the module declares its tracks |
| Change, Repeat, Create (module code in the interrupt) | the tick's time | resource `tick_budget`: each module declares its cost per tick; the planner refuses one that would overrun |
| Create, Repeat | the firmware's event pool | a counted resource, sized once the firmware's pool is known |

## 7. Build order (first milestone)

1. `SkipClaims`, `Silence`, `Verdict`, `TrigPipeline` with empty later stages; `Sequencer` on them; `MuteClaims`, `TrackMute` and `dk_sequencer_track_mute` removed (clean break while there are few modules).
2. Export `dk_sequencer_open` and `dk_sequencer_skip_tracks` in `sdk/sdk.toml`; the fixture `test/sequencer-skip` becomes a skip module over it.
3. Key-group bindings in the `shortcuts` service, and actions declared in `module.toml`.
4. The track-solo module with its key-group action.
5. Proof: unit tests on the owners (union of masks, release on detach, `run` on a silenced track, empty stages pass through); device test on the DT2 emulator: solo a track, only it sounds (PCM levels per track, as `sequencer-audio`), unsolo restores, unload of the solo module restores.

Later milestones: Change (builder-exit site finding, callbacks, `tick_budget`), Create (track claims, event emission), Repeat (schedule site).

## 8. As built (steps 1 and 2, uncommitted review)

Built as planned in `services/sequencer/src`: `skip_claims.rs`, `silence.rs`, `verdict.rs`, `trig_pipeline.rs` (with the empty `Change`, `Repeat` and `Create`), `sequencer.rs`; `MuteClaims`, `TrackMute`, `DKRT_SEQ_MUTE` and the old export are gone. Where the code differs from sections 3 to 5:

- **Export is a handle, not `ctx`.** SDK naming (docs/plans/sdk.md section 10): `dk_sequencer_open(ctx, &seq)` gives the calling module's handle (`E_CONTEXT` when `ctx` is not the running module's, `E_CONTRACT` for a null `out`, `E_DECL_FULL` when the table is full, `E_BUSY` when the owner is absent or busy), `dk_sequencer_skip_tracks(seq, mask)` sets that module's mask (`E_RANGE` at or above the device's voice-track count; an FX track cannot be skipped, `E_CONTEXT` when the running module (`CoreApi::current_source`) is not the handle's, `E_CONTRACT` for a handle never given out, `E_BUSY` as above). The C-ABI glue is in `dks/src/builder.rs`; `Sequencer` has typed verbs only. The handle is the consumer id as a pointer, as the samples service does.
- **`SkipClaims` has `open` as well as `set`, `release`, `combined`**: a row exists from `open` (mask 0) until `release`, so a handle stays valid while its mask is empty, and `set` on a consumer with no row is the bad-handle error. Rows are 8 (`HOLDERS`); 
- **`Silence` is a unit type over the static** `DKRT_SEQ_SILENCE` (a `Shared<u16>`, `#[no_mangle]`, private); `publish` is `pub(crate)`, which is how "owner only" is enforced; `TRACKS` lives there.
- **No carry [C]:** an earlier draft carried the claims through a `State` part. The core's reload takes consumers down first (`runtime/core/lifecycle/src/graph/take_down.rs`, `manager/take_down.rs`: every module's detach runs before `export_state`), so the claims are empty when exported, and the modules re-run `init` and re-open after the reload. The part is gone.
- **Surface baseline:** `services/sequencer/dks/surface.toml` was rewritten at 0.16.0 (the service is unreleased, no module links the old export) instead of a version bump.

## 9. As built (steps 3 and 4: key groups and the track-solo module, uncommitted review)

- **Shortcuts** ([shortcuts](shortcuts.md) sections 3, 4 and 4a): actions are declared in `module.toml` as `[[shortcut]]`, patchkit writes `DK_SHORTCUT_<ACTION>` into `build/gen/module_ids.h`, the module binds callbacks with `dk_shortcuts_open` and `dk_shortcuts_bind`, and a binding's press is a key range (`KeyRange`). `track-manager` and the fixture `test/shortcut-demo` moved to the new calls with their behaviour unchanged.
- **Track solo** (`modules/tool/digikit/track-solo`, policy only): the owner `solo` (`src/c/solo.c` and `solo.h`, one pair) holds the soloed tracks as private state and has the verbs `solo_init(tracks)`, `solo_toggle(track)`, `solo_clear()` and `solo_skip_mask()` (every track except the soloed ones, 0 when none). `init` opens both services and binds `DK_SHORTCUT_SOLO` (hold NO, press `group:track`); each press calls `solo_toggle(index)` and then `dk_sequencer_skip_tracks(seq, solo_skip_mask())`. The module's ports are all three devices: `solo_init` takes `dk_device_track_count()`, so the `track` group's 12 keys on Syntakt and 16 on the others need no constant. The audio device tests (`sequencer-audio`, `track-solo`) run only where the device has a SHARC (the record's `devices` selector); the relay test runs on all three.
- **State across reloads [C]:** the soloed tracks are the module's own state and are not carried. A reload of either service takes the module down first (its claim is released) and `init` starts with nothing soloed. Unloading the module releases the tracks.
- **Proof:** host test of `solo` (`tests/solo.hostc.test.ts`), unit tests of the key range, the binding table, the records and the stock check, and the device test `modules/tool/digikit/track-solo/tests/track-solo.device.test.ts` (hold NO, press TRIG 2: only track 2 sounds by tone level; the same keys restore track 1; unloading the module restores it). The song and tone helpers of the sequencer's device tests moved to `tests/regression/runtime/sequencer-song.ts` and `tone-level.ts`, which both tests use.
