# test/demo-fx

The design-system demo effect ([design system](../../../../docs/design/design-system.md), scenarios). **A digikit FX page design: on the device once fx step F6 adds an FX canvas hook.** Until then an effect cannot draw its own page, so the two halves are separate:

- **On the device** the module is an effect on the **stock FX page**: `dk_fx_add`, a page of three knobs (time, feedback, mode) and the framework's MIX knob, routes master and send (`dk_fx_set_routes`), a pass-through DSP (`src/dsp/fxdemo.s`). No canvas hook and no new service or declaration surface. Its glyphs are the knob glyphs of the stock cells.
- **In the host stories** `sdk/stories/scenarios/demo_fx.c` includes `src/page.c` and draws the design: the parameter page is `dk_param_page_draw` at its stock 4 x 2 default (the four parameters, placeholders in the other cells; the mode is a cell whose picture is the choice icon), and the second page shows the effect's routes with the `route` component (`dk_route_draw`). Stories per state (insert, send, both, one route only; a selected cell; min and max) and a key-script scenario, goldens in `sdk/stories/golden/<device>/demo-fx-*.png` (`mise run stories`, `stories:check`).

The look has one owner. `src/fxdemo.h` and `src/page.c` hold the **parameter table** (name, kind, range, default, glyph skin; plain data) and the pure page draw; `src/module.c` reads the same table to register the effect.

| Page | Draws |
| --- | --- |
| 1 | the grid: MIX (the effect's MIX knob), TIME (value glyph `fx/delay`), FDBK (value glyph `fx/feedback`), MODE (choice icon, wave shapes) and four placeholders |
| 2 | the route tags |

No device test: what the firmware shows for a stock-page effect (it loads, its knobs are on the FX page, a route in force) is proven for `test/dyn-fx-gain-both` by `services/fx/tests/pages` and `services/fx/tests/send`; a second module of the same contract adds nothing to them. The device test comes with step F6, when the page is drawn by the module.

```sh
mise run dk:module test/demo-fx                 # the effect on the emulator (--device dt2 for the other)
mise run stories:check
```
