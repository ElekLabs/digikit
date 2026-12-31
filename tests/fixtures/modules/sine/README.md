# SINE (test)

A pitched sine machine of the SDK contract with one level parameter (`level`), loaded at run time on both devices (one DSP body). It is the template of a machine module and the sound source of the run-time tests (`services/machines/tests/voice/machine-pcm.device.test.ts`, the pitch checks of `tests/dsp/sine.dsp.ts`). Pack it with `patchkit pack test/sine --device dt2 -o sine.dkm` (`--device dn2` for the Digitone II).
