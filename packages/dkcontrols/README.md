# dkcontrols

How a knob turns. Pure `no_std` leaf crate: no firmware types, no service state, no dependencies, so every rule is unit-tested on the host.

| File | Owns |
| --- | --- |
| `src/turn_step.rs` | `TurnStep`: one part (normal or coarse) of a curve: the acceleration of the raw counts, the counts per step and the step size |
| `src/turn_curve.rs` | `TurnCurve`: the two parts plus the flags; `TurnCurve::placeholder()` is the rule the machines service had in `steps.rs` (counts 1 to 4 are one unit, one more per further 4, clamped), until device data supplies curves |
| `src/knob_motion.rs` | `KnobMotion`: the per-knob state (stamp, touch, velocity, residue, bucket) with `turn` (counts to a clamped new value) and `settle` (the turning-ended countdown) |
| `src/settle_clock.rs` | `SettleClock`: elapsed milliseconds to the number of 100 ms settle steps due, the rest carrying |

Values are the knob's raw words (unit times 256), signed halfwords.

## Use

The machines service (`services/machines`) keeps one `TurnCurve` and one `KnobMotion` per module parameter row. The curve is resolved once when a module's rows are applied (`Steps::set`, the one place device data will plug in); `row_turn` in `services/machines/dks/src/fw.rs` calls `KnobMotion::turn` with the firmware event's counts and coarse byte, and the service file's `tick` reads the block clock (`dk_time_blocks`, converted by `dkrt_sdk::time::blocks_to_ms`), asks `SettleClock` how many 100 ms periods are due and calls `settle` that often.

`settle` returns true when the turning-ended countdown reaches 0. The placeholder turn does not arm the countdown, so it returns false until the filter that replaces the placeholder arms it.

Test: `cargo test -p dkcontrols` (the unit tests sit beside the code in `<file>/tests.rs`).
