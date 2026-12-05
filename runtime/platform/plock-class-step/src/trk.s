| core/plock-class-step: the add and clamp of the TRK lock setter (cf.param.hook.lock_set_step). ColdFire, gas, mcpu=54418. DT2 1.17 only (the DN2 1.12
| site has the same bytes but is not declared yet).
|
| Entered by `jmp` in place of `move.l d3,-(a7); lea $30(a7),a0` in page vtable +0x5c (TRK + turn), once per step it edits: d2 the step, d3 the code,
| d4 the step's value; the delta at 0x48(sp). d0, d1, a0, a1 and the flags are free (the range call clobbers them).
|
| FUNC held (key 0x11), the code not 0x2c and a step function in the code's value-class row (+0x3c set): d0 = invoker(row + 0x34, value, delta, min, max,
| default), as SoundParameterSet +0x2c and the trig-held hook (hook.s) do, then the store (site + 0x26). The class step moves one octave per event for
| TUNE and stays inside the range at both ends; with TUNE SNAP at SEMI a TUNE code moves one semitone instead (`plock_semi`, hook.s). Otherwise a plain turn: `plock_plain` (hook.s) where the class takes plain turns, then the store; else
| the displaced instructions and the stock add and clamp (site + 6).
    .text
    .even
    .globl plock_trk_step_hook
plock_trk_step_hook:
    moveq   #0x2c,%d0
    cmp.l   %d3,%d0
    beq     .Lstock
    moveq   #0x11,%d0
    move.l  %d0,-(%sp)
    jsr     pts_key_down
    addq.l  #4,%sp
    tst.l   %d0
    beq     .Lstock
    move.l  %d3,-(%sp)
    jsr     pts_value_class
    addq.l  #4,%sp
    movea.l %d0,%a0
    tst.l   0x3c(%a0)
    beq     .Lstock
    move.l  %d3,%d0                 | the descriptor row: table + 60 * code
    lsl.l   #6,%d0
    move.l  %d3,%d1
    lsl.l   #2,%d1
    sub.l   %d1,%d0
    lea     pts_table,%a1
    adda.l  %d0,%a1
    move.l  %d4,%d0                 | the value
    move.l  0x48(%sp),%d1           | the delta
    jsr     plock_semi
    tst.l   %d1
    bne.s   .Lstepped               | TUNE at SEMI: d0 is the semitone step
    move.l  0x10(%a1),-(%sp)        | default
    move.l  0x0c(%a1),-(%sp)        | max
    move.l  0x08(%a1),-(%sp)        | min
    move.l  0x54(%sp),-(%sp)        | the delta (0x48 + 12)
    move.l  %d4,-(%sp)              | the value
    pea     0x34(%a0)               | the std::function
    movea.l 0x40(%a0),%a0           | its invoker
    jsr     (%a0)
    move.l  12(%sp),%d1             | clamp to min and max, as the stock FUNC path does (set_value): a class step does not clamp
    cmp.l   %d1,%d0
    bge.s   1f
    move.l  %d1,%d0
1:  move.l  16(%sp),%d1
    cmp.l   %d1,%d0
    ble.s   2f
    move.l  %d1,%d0
2:
    lea     24(%sp),%sp
.Lstepped:
    moveq   #1,%d1
    move.b  %d1,plock_stepped       | a class step: the page turn re-arms the FUNC lead-in (lead_in.s)
    jmp     pts_site+0x26
.Lstock:
    move.l  0x48(%sp),-(%sp)        | a plain turn: the module's plain-turn function, where the class has one
    move.l  %d4,-(%sp)
    move.l  %d3,-(%sp)
    jsr     plock_plain
    lea     12(%sp),%sp
    tst.l   %d1
    beq.s   1f
    jmp     pts_site+0x26
1:  move.l  %d3,-(%sp)
    lea     0x30(%sp),%a0
    jmp     pts_site+6
