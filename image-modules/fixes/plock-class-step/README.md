# core/plock-class-step

Optional fix. On the stock firmware, holding FUNC while turning TUNE on the SRC page snaps the pitch to octaves, but the same gesture with a trig held (a p-lock edit) adds plain steps. With this adapter in the image, a p-lock turn with FUNC held uses the parameter's own class step, as the turn without a held trig does: hold a trig, hold FUNC, turn TUNE, and the lock lands on the next or previous octave. It is in no default patch set.

## How it works

- Without a held trig, the turn reaches `SoundParameterSet` vtable +0x2c (DT2 1.17 `0x4003baa0`, DN2 1.12 `0x4003780e`). With FUNC set and a step function in the code's value-class row (+0x3c), it calls that function (the `std::function` at row +0x34) with the value, the delta and the descriptor's min, max and default. For TUNE the function snaps to octaves ([finding 160](../../../docs/findings/160-plock-turn-step.md)).
- With a trig held, the turn edits the lock through `SoundParameterSet` vtable +0x4c (DT2 `0x4003a614`, DN2 `0x4003640c`, the same instructions): it reads the lock (+0x40), steps it with +0x20 (add and clamp) and stores it (+0x44). It is not told about FUNC.
- The hook `cf.param.hook.lock_step` replaces the 6 bytes of the step call in +0x4c (`jsr (a3); movea.l (a2),a0; move.l d3,-(a7)`, DT2 `0x4003a644`, DN2 `0x4003643c`). When FUNC is held (`cf.input.fn.key_down(0x11)`), the code is not 0x2c (the page turn passes no FUNC for it) and the class has a step function, it calls that function as +0x2c does. Otherwise it calls the stock step. Then it redoes the two displaced moves and returns to the store.
- `src/hook.s` is one source for both devices. It allocates nothing and reads only the class and descriptor rows of the code being edited.

## Include it

```sh
mise run patch -- --firmware firmware/Digitakt_II_OS1.17.syx \
  --modules core/runtime,core/rows,core/dyndsp,core/plock-class-step \
  -o out/patch/digikit-dt2-plock.syx
```

## Scope

- Every code whose value class has a step function follows the FUNC step in a p-lock edit, not only TUNE. Most of them (LEV, PLAY and others) jump to their default under FUNC, as the turn without a trig does; so FUNC + LEV with a trig held locks the default level. The device test checks TUNE and one other knob of the first SRC page against the turn without a trig.
- Fine p-lock turns, codes without a class step function and TRK + turn (lock setter +0x5c, all 16 steps) keep the stock behaviour.
- The turn without a held trig does not pass the hook; the device test compares its writes with the stock image.

## Tests

`tests/plock-class-step.device.test.ts` runs the same gestures on the stock image (the reference: FUNC + TUNE with a trig held does not land on an octave) and on the image with the fix (it lands on the octave the turn without a trig gives; without FUNC it moves one fine step). Values are read where the firmware writes them, with PC probes on the lock store and the plain setter. It is a device test because only the firmware shows it: the page turn, the encoder filter, the lock edit and the class step functions are firmware code.
