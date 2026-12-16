# dkcontrols

How a knob turns, and the interaction layer on the stock key events. Pure `no_std` leaf crate: no firmware types, no service state, no dependencies, so every rule is unit-tested on the host.

| File | Owns |
| --- | --- |
| `src/turn_step.rs` | `TurnStep`: one part (normal or coarse) of a curve: the acceleration of the raw counts, the counts per step and the step size |
| `src/turn_curve.rs` | `TurnCurve`: the two parts plus the flags; `TurnCurve::placeholder()` is the rule the machines service had in `steps.rs` (counts 1 to 4 are one unit, one more per further 4, clamped), until device data supplies curves |
| `src/knob_motion.rs` | `KnobMotion`: the per-knob state (stamp, touch, velocity, residue, bucket) with `turn` (counts to a clamped new value) and `settle` (the turning-ended countdown) |
| `src/settle_clock.rs` | `SettleClock`: elapsed milliseconds to the number of 100 ms settle steps due, the rest carrying |
| `src/control_event.rs`, `control.rs`, `event_flags.rs` | `ControlEvent` (a key with its flags, or an encoder turn with delta, coarse, pushed), `Control` (the role of a control, not a device id) and `EventFlags` (finding 202 section 1: down, FUNC, double, repeat, tap, hold, long hold). Mapping intended for the C `dk_input_event` (milestone A owns the header): a `flags` word with these bits, a `control` from the device's key-id table, the encoder `delta`, `coarse` and `pushed` |
| `src/key_timing.rs` | The stock key tick constants (8.33 ms; first repeat 24 ticks = 200 ms). Time reaches the behaviours only as the flags the firmware stamps |
| `src/list_cursor.rs` | `ListCursor` -> `ListAction` (Moved, Picked, Back, Adjusted, Consumed, Unhandled) |
| `src/dialog_result.rs` | `DialogResult` -> `DialogAction` / `DialogStep` |
| `src/page_peek.rs` | `PagePeek` -> `PeekAction` |
| `src/text_field.rs`, `char_set.rs` | `TextField<N>` -> `TextAction`; the stock character set A |
| `src/side_panel.rs` | `SidePanel` -> `PanelAction`, `PanelSide` |

Values are the knob's raw words (unit times 256), signed halfwords.

## Use

The machines service (`services/machines`) keeps one `TurnCurve` and one `KnobMotion` per module parameter row. The curve is resolved once when a module's rows are applied (`Steps::set`, the one place device data will plug in); `row_turn` in `services/machines/dks/src/fw.rs` calls `KnobMotion::turn` with the firmware event's counts and coarse byte, and the service file's `tick` reads the block clock (`dk_time_blocks`, converted by `dkrt_sdk::time::blocks_to_ms`), asks `SettleClock` how many 100 ms periods are due and calls `settle` that often.

`settle` returns true when the turning-ended countdown reaches 0. The placeholder turn does not arm the countdown, so it returns false until the filter that replaces the placeholder arms it.

Test: `cargo test -p dkcontrols` (the unit tests sit beside the code in `<file>/tests.rs`).

## Interaction behaviours

Each is `(caller-owned state, event) -> action`; none reads a clock. Stock facts are finding 202 (`docs/findings/202-stock-interaction-conventions.md`, **[V]**) and 204.

- **ListCursor** (202 section 2). Clamps at both ends (it does not wrap: **[C]** against finding 71). UP/DOWN move 1 on any down, repeats included; FUNC + UP/DOWN page by `visible` rows. LEFT/RIGHT on a down give `Adjusted(-+1)`, with FUNC -+sens/2 (8 at sens 16). YES and the level push act on a tap; NO on a tap is `Back`. Encoder clicks are `Consumed`; TRIG keys, page keys and everything else are `Unhandled` (the stock list also closes on a page key before passing it on: the owner does that). The level encoder goes through `KnobMotion::turn` with the selected row as the value (range `0 ..= count-1`) and a caller-supplied `TurnCurve`: the stock list encoder is class E of finding 201, 6 counts per row, device data **[O]** until the encoder-feel branch lands; x8 when pushed. Scroll is cursor-edge, step 1. Open: the edit flag (+0x50) and the selection on re-entry, as in 202 section 9; encoders 1 to 8 are not handled.
- **DialogResult** (202 section 3). Confirm: YES tap `Steps(Close, Confirmed(true))`, NO tap `Steps(Close, Confirmed(false))`, TRIG passes only with the ctor flag, all else swallowed. Choice: first press only (repeats swallowed), clamped, UP/DOWN or LEFT/RIGHT by flag; YES or level push tap `Steps(Chosen(i), Close)` (callback before close, opposite to Confirm); NO tap `Steps(Close, None)`; FUNC events are `Unhandled` (the view default). Message, popup and progress windows stay firmware.
- **PagePeek** (202 section 5). A first press of the page's own key arms (any other page key's first press disarms); a tap release of the own key with no peek is `NextPage`; the first repeat (200 ms) is `PeekStart`, not the hold flag (533 ms); the release after a peek is `PeekEnd`, never a page change. The page-group test is **[O]**.
- **TextField** (202 section 4). UP +1 / DOWN -1 over set A with wrap, on any down; LEFT/RIGHT clamp to `0 ..= min(len, N-1)`; YES tap trims and finishes (`call_done` when non-empty or allowed); NO tap cancels; FUNC + YES tap inserts a blank; FUNC + NO on any down deletes; SETTINGS tap makes a random name from the caller's seed (the stock word table is **[O]**, the words here are ours); FUNC down is `OpenPicker`. The order of set A follows the finding's text, not a dump of the table **[O]**; the data knob picking characters is **[O]**.
- **SidePanel** (204). Per-instance `has_left` / `has_right`. LEFT at the main list opens the left panel, RIGHT the right panel (never gated on a checked row); the opposite arrow returns; LEFT in the left panel (RIGHT in the right) does nothing; NO on a tap steps panel to main and main to `Close`. The bank overlay's LEFT/RIGHT is the owner's.
