# core/plock-class-step

Optional fix. On the stock firmware, holding FUNC while turning TUNE on the SRC page snaps the pitch to octaves, but the same gesture with a trig held (a p-lock edit) adds plain steps. With this adapter in the image, a p-lock turn with FUNC held uses the parameter's own class step, as the turn without a held trig does: hold a trig, hold FUNC, turn TUNE, and the lock lands on the next or previous octave. It is in no default patch set.

## How it works

- Without a held trig, the turn reaches `SoundParameterSet` vtable +0x2c (DT2 1.17 `0x4003baa0`, DN2 1.12 `0x4003780e`). With FUNC set and a step function in the code's value-class row (+0x3c), it calls that function (the `std::function` at row +0x34) with the value, the delta and the descriptor's min, max and default. For TUNE the function snaps to octaves ([finding 160](../../../docs/findings/160-plock-turn-step.md)).
- With a trig held, the turn edits the lock through `SoundParameterSet` vtable +0x4c (DT2 `0x4003a614`, DN2 `0x4003640c`, the same instructions): it reads the lock (+0x40), steps it with +0x20 (add and clamp) and stores it (+0x44). It is not told about FUNC.
- The hook `cf.param.hook.lock_step` replaces the 6 bytes of the step call in +0x4c (`jsr (a3); movea.l (a2),a0; move.l d3,-(a7)`, DT2 `0x4003a644`, DN2 `0x4003643c`). When FUNC is held (`cf.input.fn.key_down(0x11)`), the code is not 0x2c (the page turn passes no FUNC for it) and the class has a step function, it calls that function as +0x2c does. Otherwise it calls the stock step. Then it redoes the two displaced moves and returns to the store.
- TRK + turn edits every step through the lock setter (page vtable +0x5c, DT2 `0x4006c31a`): per step it adds the delta to the step's value and clamps. With FUNC held the page turn passes the coarse delta, so FUNC + TUNE jumped by a coarse add instead of an octave. The hook `cf.param.hook.lock_set_step` (`src/trk.s`, DT2 only) replaces the 6 bytes before its range call (`move.l d3,-(a7); lea $30(a7),a0`, DT2 `0x4006c43e`): with FUNC held, the code not 0x2c and a class step function it calls that function with the step's value, the delta and the descriptor's min, max and default and goes to the store; otherwise the stock add and clamp run. One detent with FUNC is one octave on every edited step; without FUNC TRK + TUNE keeps the stock fine add.
- The FUNC lead-in (DT2): the page turn re-arms the encoder's lead-in (4 ticks of its 10 ms timer swallow the next events) after a class step, but only when `SoundParameterSet` +0x2c reports one; the lock edits above never did, so a trig-held or TRK FUNC turn stepped once per encoder event, several octaves per detent (measured: a burst of 8 one-detent events 10 ms apart made 4 steps with a trig held against 2 without). The two hooks set a flag (`plock_stepped`, `src/hook.s`) when they take a class step, and the hook `cf.param.hook.page_turn_lead_in` (`src/lead_in.s`, on `tst.b -$25(a6); beq.b` after the setter of every path, DT2 `0x4006cd5e`) re-arms the lead-in then, as the stock does after +0x2c: one step per detent, the same steps as the turn without a trig. On DT2 the three hooks are one object (`build/plock-dt2.dko.json`); DN2 has `src/hook.s` alone.
- The hooks read min, max and default from core/rows' copy of the descriptor table (`pf_table`), which has the rows of module parameters too (a machine module's parameter with a FUNC step, `dk_param_step` of the machines service); the stock table ends at the stock codes. So the module needs core/rows.
- Both hooks clamp the class step's result to the descriptor's min and max before the store. A class step function does not clamp (the turn without a trig clamps after it, in the live setter `cf.param.fn.set_value`), and the parameter formatter prints ERR for a stored value outside the range (`SoundParameterSet` +0x64 asks +0x24, `min <= value <= max`). TUNE stops at -60 and +60.
- `src/hook.s` is one source for both devices. It allocates nothing and reads only the class and descriptor rows of the code being edited.

## Include it

```sh
mise run patch -- --firmware firmware/Digitakt_II_OS1.17.syx \
  --modules core/runtime,core/rows,core/dyndsp,core/plock-class-step \
  -o out/patch/digikit-dt2-plock.syx
```

## Scope

- Every code whose value class has a step function follows the FUNC step in a p-lock edit, not only TUNE. Most of them (LEV, PLAY and others) jump to their default under FUNC, as the turn without a trig does; so FUNC + LEV with a trig held locks the default level. The device test checks TUNE and one other knob of the first SRC page against the turn without a trig.
- Fine p-lock turns, codes without a class step function and TRK + turn without FUNC keep the stock behaviour. On DN2 1.12 TRK + FUNC + turn keeps it too: its lock setter site (`0x40066d9a`, the same bytes) is not declared yet.
- The turn without a held trig does not pass the hook; the device test compares its writes with the stock image.

## Tests

`tests/plock-class-step.device.test.ts` runs the same gestures on the stock image (the reference: FUNC + TUNE with a trig held does not land on an octave) and on the image with the fix (it lands on the octave the turn without a trig gives; without FUNC it moves one fine step). Values are read where the firmware writes them, with PC probes on the lock store, the TRK lock setter's store and the plain setter. On the fix it also sweeps TRK + FUNC + TUNE and trig + FUNC + TUNE to both range ends with slow and fast (16-detent) turns (one octave per writing event, every stored value in range, the end held), checks that TRK + TUNE without FUNC moves one fine step, and sends bursts of eight one-detent events 10 ms apart with FUNC held: the trig-held lock edit makes as many steps as the turn without a trig. It is a device test because only the firmware shows it: the page turn, the encoder filter, the lock edit and the class step functions are firmware code.
