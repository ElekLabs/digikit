# dkcontrols

How a knob turns, and the interaction layer on the stock key events. Pure `no_std` leaf crate: no firmware types, no service state, no dependencies, so every rule is unit-tested on the host.

| File | Owns |
| --- | --- |
| `src/turn_step.rs` | `TurnStep`: one part (normal or coarse) of a stock row config: the velocity gain `p0`, the counts per step, the step size and the x256 output flag |
| `src/turn_curve.rs` | `TurnCurve`: the two parts, the lockout switch and the factors of the counts of a normal and a coarse event and the module words of one stock unit (`with_word_scale`: 256 for the sample slot, whose stock row holds whole slots); `TurnCurve::placeholder()` is a unit a count with no lockout, for a row the device files give no feel |
| `src/knob_motion.rs` | `KnobMotion`: the stock encoder filter (finding 201) over the per-knob state (stamp, touch, velocity, residue, bucket): `turn` (counts to a saturated new value) and `settle` (the 100 ms tick: velocity decay, bucket refill, the turning-ended countdown) |
| `src/settle_clock.rs` | `SettleClock`: elapsed milliseconds to the number of 100 ms settle steps due, the rest carrying |
| `src/control_event.rs`, `control.rs`, `event_flags.rs` | `ControlEvent` (a key with its flags, or an encoder turn with delta, coarse, pushed), `Control` (the role of a control, not a device id) and `EventFlags` (finding 202 section 1: down, FUNC, double, repeat, tap, hold, long hold). Mapping intended for the C `dk_input_event` (milestone A owns the header): a `flags` word with these bits, a `control` from the device's key-id table, the encoder `delta`, `coarse` and `pushed` |
| `src/key_timing.rs` | The stock key tick constants (8.33 ms; first repeat 24 ticks = 200 ms). Time reaches the behaviours only as the flags the firmware stamps |
| `src/list_cursor.rs` | `ListCursor` -> `ListAction` (Moved, Picked, Back, Adjusted, Consumed, Unhandled) |
| `src/dialog_result.rs` | `DialogResult` -> `DialogAction` / `DialogStep` |
| `src/page_peek.rs` | `PagePeek` -> `PeekAction` |
| `src/text_field.rs`, `char_set.rs` | `TextField<N>` -> `TextAction`; the stock character set A |
| `src/side_panel.rs` | `SidePanel` -> `PanelAction`, `PanelSide` |
| `src/focus.rs`, `component.rs`, `cell_page.rs`, `cells.rs` | `Focus`: the focus chain of one view (fixed capacity, no allocation): `add`, `set`, `focus_next`, `focus_previous`, `route` (the behaviour of the focused component, or of the one that took the press of a key for its repeats and release: `RouteResult`), `tick` (block clock), the pushed `ChordSink` chords. `CellPage`: the parameter page of cells (design-system.md section 16) |
| `src/track_toggle.rs` | `TrackToggle` -> `ToggleAction`: the TRIG keys and the page of a track toggle grid (finding 211) |

Values are the knob's raw words (unit times 256), signed halfwords.

## Use

The machines service (`services/machines`) keeps one `TurnCurve` and one `KnobMotion` per module parameter row. The curve is resolved once when a module's rows are applied (`Steps::set`): the parameter's role (`DK_ROW_*`, the tune slot is `DK_ROW_TUNE`) gives the class, the count factors and the word scale from the device files (`[modules.feel.roles]`, written to `services/machines/src/feel/tables.rs` by `patchkit gen`). `row_turn` in `services/machines/dks/src/fw.rs` calls `KnobMotion::turn` with the firmware event's raw counts and coarse byte, and the service file's `tick` reads the block clock (`dk_time_blocks`, converted by `dkrt_sdk::time::blocks_to_ms`), asks `SettleClock` how many 100 ms periods are due and calls `settle` that often.

`settle` returns true when the turning-ended countdown (40 ticks after a turn) reaches 0.

Not reproduced from the stock filter: the shared state slot of encoder ids of 10 and above (never refilled), and the FUNC-held touch word (`touch` stays 0). Every row has its own motion.

Test: `cargo test -p dkcontrols` (the unit tests sit beside the code in `<file>/tests.rs`).

## Interaction behaviours

Each is `(caller-owned state, event) -> action`; none reads a clock. Stock facts are finding 202 (`docs/findings/202-stock-interaction-conventions.md`, **[V]**) and 204.

- **ListCursor** (202 section 2). Clamps at both ends (it does not wrap: **[C]** against finding 71). UP/DOWN move 1 on any down, repeats included; FUNC + UP/DOWN page by `visible` rows. LEFT/RIGHT on a down give `Adjusted(-+1)`, with FUNC -+sens/2 (8 at sens 16). YES and the level push act on a tap; NO on a tap is `Back`. Encoder clicks are `Consumed`; TRIG keys, page keys and everything else are `Unhandled` (the stock list also closes on a page key before passing it on: the owner does that). The level encoder goes through `KnobMotion::turn` with the selected row as the value (range `0 ..= count-1`) and a caller-supplied `TurnCurve`: the stock list encoder is class E of finding 201 (lockout on, 6 counts per row, `TurnStep::new(0, 6, 1, false)`), so a knob at rest swallows its first 8 counts and each step locks the encoder until swallowed counts drain the bucket; x8 when pushed. Scroll is cursor-edge, step 1. Open: the edit flag (+0x50) and the selection on re-entry, as in 202 section 9; encoders 1 to 8 are not handled.
- **DialogResult** (202 section 3). Confirm: YES tap `Steps(Close, Confirmed(true))`, NO tap `Steps(Close, Confirmed(false))`, TRIG passes only with the ctor flag, all else swallowed. Choice: first press only (repeats swallowed), clamped, UP/DOWN or LEFT/RIGHT by flag; YES or level push tap `Steps(Chosen(i), Close)` (callback before close, opposite to Confirm); NO tap `Steps(Close, None)`; FUNC events are `Unhandled` (the view default). Message, popup and progress windows stay firmware.
- **PagePeek** (202 section 5). A first press of the page's own key arms (any other page key's first press disarms); a tap release of the own key with no peek is `NextPage`; the first repeat (200 ms) is `PeekStart`, not the hold flag (533 ms); the release after a peek is `PeekEnd`, never a page change. The page-group test is **[O]**.
- **TextField** (202 section 4). UP +1 / DOWN -1 over set A with wrap, on any down; LEFT/RIGHT clamp to `0 ..= min(len, N-1)`; YES tap trims and finishes (`call_done` when non-empty or allowed); NO tap cancels; FUNC + YES tap inserts a blank; FUNC + NO on any down deletes; SETTINGS tap makes a random name from the caller's seed (the stock word table is **[O]**, the words here are ours); FUNC down is `OpenPicker`. The order of set A follows the finding's text, not a dump of the table **[O]**; the data knob picking characters is **[O]**.
- **TrackToggle** (210). A TRIG key on a first press (down, not a repeat, FUNC ignored) is `Toggle(page * 16 + key)`; UP and DOWN on any down change the page and clamp at the ends (`Consumed` there). The on and off state of the cells is the caller's; the screen is `dk_track_grid_draw` (`sdk/include/dk/ui/components/track_grid.h`).
- **SidePanel** (204). Per-instance `has_left` / `has_right`. LEFT at the main list opens the left panel, RIGHT the right panel (never gated on a checked row); the opposite arrow returns; LEFT in the left panel (RIGHT in the right) does nothing; NO on a tap steps panel to main and main to `Close`. The bank overlay's LEFT/RIGHT is the owner's.
