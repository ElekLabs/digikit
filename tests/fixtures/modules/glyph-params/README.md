# glyph params (test)

A machine `gmach` with two parameters and an effect `gfx` with one, declared by builder calls in `init`. `LEVEL` (machine) and `DEPTH` (effect) have the default set's
filter/cutoff glyph (`dk_machine_param_set_glyph`, `dk_fx_param_set_glyph`); `PLAIN` has none. The DSP routines do nothing. It is the fixture of
`services/machines/tests/device/glyph.device.test.ts`: the glyph in the cell on screen, the stock knob where a parameter has none, and the frame that follows the value.
