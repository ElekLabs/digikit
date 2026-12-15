# dkcontrols

How a knob turns. Pure `no_std` leaf crate: no firmware types, no service state, no dependencies, so every rule is unit-tested on the host.

| File | Owns |
| --- | --- |
| `src/turn_step.rs` | `TurnStep`: one part (normal or coarse) of a stock row config: the velocity gain `p0`, the counts per step, the step size and the x256 output flag |
| `src/turn_curve.rs` | `TurnCurve`: the two parts, the lockout switch and the factors of the counts of a normal and a coarse event and the module words of one stock unit (`with_word_scale`: 256 for the sample slot, whose stock row holds whole slots); `TurnCurve::placeholder()` is a unit a count with no lockout, for a row the device files give no feel |
| `src/knob_motion.rs` | `KnobMotion`: the stock encoder filter (finding 201) over the per-knob state (stamp, touch, velocity, residue, bucket): `turn` (counts to a saturated new value) and `settle` (the 100 ms tick: velocity decay, bucket refill, the turning-ended countdown) |
| `src/settle_clock.rs` | `SettleClock`: elapsed milliseconds to the number of 100 ms settle steps due, the rest carrying |

Values are the knob's raw words (unit times 256), signed halfwords.

## Use

The machines service (`services/machines`) keeps one `TurnCurve` and one `KnobMotion` per module parameter row. The curve is resolved once when a module's rows are applied (`Steps::set`): the parameter's role (`DK_ROW_*`, the tune slot is `DK_ROW_TUNE`) gives the class, the count factors and the word scale from the device files (`[modules.feel.roles]`, written to `services/machines/src/feel/tables.rs` by `patchkit gen`). `row_turn` in `services/machines/dks/src/fw.rs` calls `KnobMotion::turn` with the firmware event's raw counts and coarse byte, and the service file's `tick` reads the block clock (`dk_time_blocks`, converted by `dkrt_sdk::time::blocks_to_ms`), asks `SettleClock` how many 100 ms periods are due and calls `settle` that often.

`settle` returns true when the turning-ended countdown (40 ticks after a turn) reaches 0.

Not reproduced from the stock filter: the shared state slot of encoder ids of 10 and above (never refilled), and the FUNC-held touch word (`touch` stays 0). Every row has its own motion.

Test: `cargo test -p dkcontrols` (the unit tests sit beside the code in `<file>/tests.rs`; `knob_motion/tests.rs` runs the filter on the numbers of finding 201).
