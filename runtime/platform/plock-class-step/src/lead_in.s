| core/plock-class-step: the FUNC lead-in of the parameter page turn (cf.param.hook.page_turn_lead_in). ColdFire, gas, mcpu=54418. DT2 1.17 only.
|
| Entered by `jmp` in place of `tst.b -$25(a6); beq.b +$c` in the page turn (ParameterPageView slot 17), after the setter of every path, a6 the turn's
| frame. The stock re-arms the encoder's lead-in only when SoundParameterSet +0x2c took a class step (the flag byte at -$25(a6)): the next events of that
| encoder are swallowed for 4 ticks of its timer, so a detent's burst of events makes one step. The lock edits of a held trig (+0x9c, hook.s) and TRK
| (+0x5c, trk.s) take the class step but never set that flag, so every event of a detent stepped one octave. They set `plock_stepped` (hook.s) instead:
| here it re-arms the lead-in as well, and is cleared. d0 and the flags are free (the stock re-arm call clobbers them).
    .text
    .even
    .globl plock_lead_in_hook
plock_lead_in_hook:
    tst.b   plock_stepped
    bne.s   1f
    tst.b   -0x25(%a6)              | the stock flag: +0x2c took a class step
    bne.s   .Lrearm
    jmp     pli_site+0x12
1:  clr.b   plock_stepped
.Lrearm:
    jmp     pli_site+6              | the stock re-arm (block, index), then on
