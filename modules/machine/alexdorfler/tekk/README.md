# Tekk

alexdorfler/tekk: a kick drum synth machine for the Digitakt II and the Digitone II, loaded at run time.

A note-on resets the voice and triggers a kick: a pitched sine body at the note's frequency, a sine an octave below scaled by
SUB, and a noise burst scaled by PUNCH under its own fast-decaying envelope. The mix goes through a drive stage (gain
1 + 2·DRIVE into a ±1.5 soft clip) and a one-pole lowpass whose coefficient is TONE, then the amplitude envelope
(DECAY: env *= exp2(-0.3·DECAY) per sample) and LEVEL·velocity. The voice ends (DK_DONE) once env < 2^-10. The sines are the
SDK's folded degree-9 odd Taylor, as in the sine template machine.

- `module.toml`: the module, its machine id and its objects.
- `src/module.c`: the machine, its page and its six parameters (DECAY, TONE, DRIVE, SUB, PUNCH, LEVEL), built in `init` with
  `dk_machine_add`, `dk_machine_add_page` and `dk_machine_page_add_param`.
- `src/dsp/tekk.s`: `_tekk_render`, `_tekk_note_on` and the descriptor (`<dk/gen/machine.h>`).
- `tests/rig/tekk.toml`: the module's rig sound checks (pitch, peak, decay time, no clipping).

The machine needs `machines.dks` on the card: the loader finds it through the NEED of the builder imports `init` calls, and
Transfer installs it. `requires = []` is right: it names patched-in core modules only. `module:check` writes the `[uses.*]`
lines, `record_bytes` included, and the gallery data the sound check needs.

```sh
mise run module:check -- alexdorfler/tekk        # build and conformance check on both devices
pnpm nx:pilot run alexdorfler/tekk:test-dsp     # the rig sound checks in tests/rig/tekk.toml
mise run module:pack -- alexdorfler/tekk --device dt2   # make the .dkm (or --device dn2)
mise run dk:run -- alexdorfler/tekk --emu --seconds 10  # run in the running emulator (mise run workbench)
```