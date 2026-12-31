# __TITLE__

__ID__: a SHARC+ effect for the Digitakt II and the Digitone II, loaded at run time. It scales the master block by one
GAIN knob. Replace the loop in `src/dsp/__NAME__.s` with your own processing.

- `module.toml`: the module, its effect id and its objects.
- `src/module.c`: the tables that declare the effect and its knob (`<dk/platform/declaration.h>`).
- `src/__NAME__.h`: the knob word and the knob count, for the assembly.
- `src/dsp/__NAME__.s`: the process routine and the descriptor (`<dk/fx/gen/fx.h>`).

The effect's entry also sets the routes it may run on (`routes`: master, send or both, and `route_def`) and the default of the MIX knob (`mix_def`); a signed knob uses `DK_BIPOLAR`.

The effect needs `fx.dks` on the card: the loader finds it through the NEED that its effect table gives the module, and Transfer installs it. `requires = []` is right: it names
patched-in core modules only. `module:check` writes the `[uses.*]` lines, `record_bytes` included, and the gallery data the sound check needs.

```sh
mise run module:check -- __ID__    # build and conformance check on both devices
pnpm nx:pilot run __ID__:test-dsp  # check the wet gain in tests/dsp/gain.dsp.ts
mise run module:pack -- __ID__ --device dt2     # make the .dkm (or --device dn2)
mise run dk:run -- __ID__ --emu --seconds 10    # run in the running emulator (mise run workbench)
```
