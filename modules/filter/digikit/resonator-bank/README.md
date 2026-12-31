# Resonator Bank

Eight resonant bandpass filters in place of the track's filter (`digikit/resonator-bank`).

| Knob | Does | Range |
| --- | --- | --- |
| FREQ | the middle of the bank; the filter envelope and key tracking move it | 20 Hz to 5 kHz |
| SPRD | the space between neighbouring bands | 0 to 2 octaves |
| Q | the resonance of every band | 0.7 to 50 |

At SPRD 0 the eight bands are one band. A band that would leave 20 Hz to 21.6 kHz waits at the limit. The gain at a band centre
stays about 1 or lower at every SPRD and Q, so more Q does not make a peak louder; a broad input gets quieter, because the bands
get narrower. Where bands wait together at a limit they add, up to about 2.3.

The level of the bands scales their input, not their output: what rings keeps its size when Q drops, so a fast drop does not make a
bang. A new note takes the knob values at once.

Knob moves, parameter locks and LFOs do not step: the three values move to their targets with a pole of 2 ms, in the
coefficient step. The pole is short because FREQ arrives with the filter envelope in it.

## State of the module

Only the DSP side is here. [src/dsp/resonator_bank.s](src/dsp/resonator_bank.s) joins the parts and has the two entry points of
[`<dk/filters/gen/filter.h>`](../../../../sdk/include/dk/filters/gen/filter.h):

| Part | File |
| --- | --- |
| knobs to eight frequencies and one Q (this module's choice) | [src/dsp/bands.inc](src/dsp/bands.inc) |
| knob range | [sdk/dsp/util/unit.inc](../../../../sdk/dsp/util/unit.inc) |
| smoothing | [sdk/dsp/util/smooth.inc](../../../../sdk/dsp/util/smooth.inc) |
| level of the bands | [sdk/dsp/filter/svf_level.inc](../../../../sdk/dsp/filter/svf_level.inc) |
| coefficients | [sdk/dsp/filter/rbank_coefs.inc](../../../../sdk/dsp/filter/rbank_coefs.inc) |
| the bank | [sdk/dsp/filter/rbank.inc](../../../../sdk/dsp/filter/rbank.inc) |

The list entry, the page and the curve need the filters service of the filter design, which is not built, so there is no
`module.toml` and the module cannot be packed or loaded yet.

## Check it

From the repository root:

```sh
pnpm nx:pilot run digikit/resonator-bank:test-dsp
```

It runs the module's tests on the SHARC rig: the common filter cases with the cost claim, the table of the knobs
(`tests/bands.rig.test.ts`) and the sound against a double-precision filter (`tests/sound.rig.test.ts`). The claim is 626 instructions for `coef` and 1196 for
`process`, in one block, on each device.
