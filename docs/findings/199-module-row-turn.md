# 199: the turn of a module's parameter row

Marks: **[D]** measured or read once here; **[O]** open.

The machines service takes the turn of its module rows on every device; the stock row keeps only storage, p-locks, LFO and CC routing and saving.

## The stock turn path

| Item | DT2 1.17 | DN2 1.12 | ST 1.42 |
| --- | --- | --- | --- |
| `cf.page.fn.source_turn` (hook entry) **[D]** | `0x400184ea` | `0x4001704e` | `0x40030070` (`MachineParameterPageView`, shared with the MIDI page) |
| `cf.page.fn.source_key` **[D]** | `0x400181fe` | `0x40016480` | `0x4004488e` (thunk) |
| Slot-24 knob word, `SoundParameterSet` **[D]** | `0x401f2ec8` | `0x401dbc6c` | `0x401c3dac` |

On the Syntakt the handler runs `ParameterPageView::vfunc_17` (`0x4003b870`), whose step function `FUN_400f6a96` accumulates the encoder counts and holds a lockout, so one detent of a row whose value class is the stock Decay row (`0xd5`, the template of every module row on this device) does not step: SHOT's SMP did not move on one detent. **[D]** (read from the decompile; the exact count per step was not isolated, the red test `smp-turn` shows that one count steps nothing.) The setter is vtable slot `0x58` `FUN_40037f9a`, which reaches `FUN_4000d94a` / `FUN_4000da32`. **[D]**

## The rule

`services/machines/src/steps.rs`: one unit for an event of 1 to 4 counts and one more per further 4 counts (a fast turn moves further; the stock step of the working pages takes 4 counts for a unit, so their feel stays), clamped to the range the module declared, stored through the stock setter (`cf.param.fn.set_value`). The value word is a signed halfword in 1/256 units, so a declared range lies in -128 .. 127 units (256 values; a full sweep is at most 255 detents): the builder, `Machines::validate` and `module:check` refuse a wider one, since it would wrap in the word. The step adds whole units to the stored word as it is (a fraction that a CC or LFO set stays) and a turn of no counts changes nothing. A held mode key (TRK, FUNC, PAGE: the stock page refuses the write), a held step key (TRIG1 .. TRIG16: the turn is a p-lock the stock page records, so the base value stays) and rows of no module stay with the stock page. The coarse flag is ignored (module rows are whole units). **[D]**

## Draw on the Syntakt

No `source_draw` hook is needed: that hook serves native callback pages. A module's knob glyph is drawn by the slot-24 knob method patch (`cf.page.hook.sound_param_set.knob`, finding 189), which the Syntakt already has (`0x401c3dac`). **[D]**

## A tune-role parameter on the stock TUNE slot

A module reads a `DK_ROLE_TUNE` parameter as the device stores it and gets its display step from the service: the page frame carries `word_steps[8]` (eighths of a semitone for each unit of the value: 3 for the module's own knob, 8 on a device with a stock TUNE knob, whose word counts one semitone for each unit around 64; `tune_step` in `build/lower.rs`). An overlay draws `(value - 64) * step` eighths, with no rounding and no device check. (A first version converted the stock word into the declared 3/8 units, which rounded one semitone to 1 1/8.) The voice side: the peer-CPU voice host clamps each word to the range of its install request, which now carries the commit's word ranges (`declared.rs`), the tune-role word pinned to its default; before, the request carried the widest range, the pinned range reached no clamp and the voice read the pitch word as 0 (24 semitones down). **[D]** (host tests; the Syntakt run is still to confirm)
