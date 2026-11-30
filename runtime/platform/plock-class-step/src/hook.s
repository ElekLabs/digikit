| core/plock-class-step: the step call of the p-lock delta edit (cf.param.hook.lock_step). ColdFire, gas, mcpu=54418. One source for DT2 1.17 and DN2 1.12.
|
| Entered by `jmp` in place of `jsr (a3); movea.l (a2),a0; move.l d3,-(a7)` in SoundParameterSet vtable +0x4c, with the arguments of the stock step on the
| stack: (obj, code, value, delta) at 0(sp)..12(sp); a2 the object, a3 the stock step (vtable +0x20), d2 the code, d3 the step. d0, d1, a0, a1 and the flags
| are free (the stock step clobbers them).
|
| FUNC held (key 0x11), the code not 0x2c (the page turn's FUNC flag) and a step function in the code's value-class row (+0x3c set):
| d0 = invoker(row + 0x34, value, delta, min, max, default) with min, max and default from the descriptor row (+8), as SoundParameterSet
| +0x2c does. Otherwise d0 = the stock step. Then the displaced moves
| and back to the store (site + 6).
    .bss
    .globl plock_stepped
plock_stepped:
    .space  2                       | set by a class step of the lock edits; lead_in.s takes it

    .text
    .even
    .globl plock_class_step_hook
plock_class_step_hook:
    moveq   #0x2c,%d0               | code 0x2c: the page turn never passes FUNC for it
    cmp.l   %d2,%d0
    beq.s   .Lstock
    moveq   #0x11,%d0
    move.l  %d0,-(%sp)
    jsr     pcs_key_down
    addq.l  #4,%sp
    tst.l   %d0
    beq.s   .Lstock
    move.l  %d2,-(%sp)
    jsr     pcs_value_class
    addq.l  #4,%sp
    movea.l %d0,%a0
    tst.l   0x3c(%a0)
    beq.s   .Lstock
    move.l  %d2,%d0                 | the descriptor row: table + 60 * code
    lsl.l   #6,%d0
    move.l  %d2,%d1
    lsl.l   #2,%d1
    sub.l   %d1,%d0
    lea     pcs_table,%a1
    adda.l  %d0,%a1
    move.l  0x10(%a1),-(%sp)        | default
    move.l  0x0c(%a1),-(%sp)        | max
    move.l  0x08(%a1),-(%sp)        | min
    move.l  24(%sp),-(%sp)          | the delta (12 + 12)
    move.l  24(%sp),-(%sp)          | the value (8 + 16)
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
    moveq   #1,%d1
    move.b  %d1,plock_stepped       | a class step: the page turn re-arms the FUNC lead-in (lead_in.s, DT2)
    bra.s   .Lstore
.Lstock:
    jsr     (%a3)
.Lstore:
    movea.l (%a2),%a0
    move.l  %d3,-(%sp)
    jmp     pcs_site+6
