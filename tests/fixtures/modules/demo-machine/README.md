# test/demo-machine

The design-system demo machine ([design system](../../../../docs/design/design-system.md), scenarios). **One source, three uses:**

- **Host stories**: `sdk/stories/scenarios/demo_machine.c` includes `src/page.c` and draws every page in typical state, with a cell selected, and with all values at min, mid and max, plus the key script as four frames; the goldens are `sdk/stories/golden/<device>/demo-machine-*.png` (`mise run stories`, `stories:check`).
- **The emulator**: the module is a machine `demo` with three canvas pages (and the knob page `DEMO` the stock row templates draw).
- **The device test**: `tests/device/demo-machine.device.test.ts` plays the same key script and compares the page rectangle with the same goldens.

The look has one owner. `src/demo.h` and `src/page.c` hold the **parameter table** (name, kind, range, default, row template, glyph skin; plain data) and the pure page draw. `src/module.c` reads the same table to register the machine's words and pages; the host stories read it to draw. A page is the stock parameter page (`dk_param_page_draw`): the 4 x 2 grid of knob cells with the page's three parameters first and the empty placeholder in the other five cells; the page canvas holds nothing else, as on the stock knob pages.

| Page | Cells (kind of value, skin) |
| --- | --- |
| 1 FILTER | CUT: value glyph `filter/cutoff`; DEC: value glyph `env/decay`; PAN: bipolar knob |
| 2 OUTPUT | LEV: fader; ACT: switch; TUNE: tune ring |
| 3 SAMPLE | SMP: sample slot (`DK_ROW_SLOT`); SHP: choice icon (wave shapes); ZOOM: zoom, a local control |

The selected cell is the one whose word changed last (the turn that moved it); it is inverted and shows its value in place of the label. The voices do nothing (`src/dsp/machine.s`, `src/voice/peer.c`).

## Look at it

```sh
mise run dk:module test/demo-machine            # the faceplate on the emulator (--device dt2 for the other)
mise run dk:dev -- --module test/demo-machine --device dn2 --no-panel --keys 'shot:a'
```

The device test is `pnpm nx:pilot run demo-machine-tests:test-device` (written; it runs at the gate).
