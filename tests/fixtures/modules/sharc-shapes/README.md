# SHARC SHAPES (test)

One machine, `probe`, whose parameter PROBE (knob value 0 to 127, word = value x 256) picks the SHARC+ instruction or loop shape the DSP runs. Each shape is its own routine with its own symbol, does a fixed, data-independent amount of work per render call from constants and tables of the module, and writes a result that depends on that work (the sample value, times 2^-20, so a device run is silent). The list of shapes, with the instruction forms they stand for (from the census of the stock 1.17 image, Pluck, ASCEND and TB-303), is the header of `src/dsp/sharc_shapes.s`; `0` (the default) is the idle baseline and a value past the last shape runs it too.

The module is the same on every target: nothing in it depends on the emulator, and the shape is chosen at run time, so one build serves the rig, the emulator and a device. A voice ends (`DK_DONE`) after 10 s, the way the SDK template's does, so a profile case holds one voice for its window and the voice is gone before the next case; one note gives one call per block until then. A probe case's warm-up plus capture window must therefore stay under 10 s: the voice is gone after that.

`tests/shapes.rig.test.ts` runs every shape on the rig for both devices and checks the output against a model of its arithmetic (float32, 32-bit and 80-bit integers) and that the instruction count per block is fixed. How to profile one shape on each target: [docs/INSTRUMENTATION.md "SHARC shapes"](../../../../docs/INSTRUMENTATION.md#sharc-shapes).

Not probed: a double-precision operation (the SHARC+ of both devices has 32-bit floats only) and absolute DM addresses outside the module's own memory (firmware data differs per device and image).
