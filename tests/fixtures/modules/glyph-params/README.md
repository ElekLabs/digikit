# glyph params (test)

A machine `gmach` with two parameters, declared by builder calls in `init`. `LEVEL` has the default set's filter/cutoff glyph (`dk_machine_param_set_glyph`); `PLAIN` has none.
The voices do nothing: the SHARC voice where a DSP plays the audio, the peer voice (`src/voice/peer.c`) where the secondary ColdFire does. It is the fixture of
`services/machines/tests/device/glyph.device.test.ts` and `glyph-peer.device.test.ts`: the glyph in the cell on screen, the stock knob where a parameter has none, and the frame
that follows the value. An effect parameter's glyph is the business of the `test/glyph-set` fixture (its effect pages).
