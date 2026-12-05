| core/plock-class-step: the step call of the p-lock delta edit (cf.param.hook.lock_step). ColdFire, gas, mcpu=54418. One source for DT2 1.17 and DN2 1.12.
|
| Entered by `jmp` in place of `jsr (a3); movea.l (a2),a0; move.l d3,-(a7)` in SoundParameterSet vtable +0x4c, with the arguments of the stock step on the
| stack: (obj, code, value, delta) at 0(sp)..12(sp); a2 the object, a3 the stock step (vtable +0x20), d2 the code, d3 the step. d0, d1, a0, a1 and the flags
| are free (the stock step clobbers them).
|
| FUNC held (key 0x11), the code not 0x2c (the page turn's FUNC flag) and a step function in the code's value-class row (+0x3c set):
| d0 = invoker(row + 0x34, value, delta, min, max, default) with min, max and default from the descriptor row (+8), as SoundParameterSet
| +0x2c does. With TUNE SNAP at SEMI (`plock_tune_semi`) a TUNE code steps by whole semitones instead (`plock_semi`, below). Otherwise the stock step,
| and for a plain turn d0 = `plock_plain` (below) instead where the class takes plain turns. Then the displaced moves and back to the store (site + 6).
    .bss
    .globl plock_stepped
plock_stepped:
    .space  1                       | set by a class step of the lock edits; lead_in.s takes it
    .globl plock_tune_semi
plock_tune_semi:
    .space  1                       | TUNE SNAP: 0 OCT (the class step, stock), 1 SEMI; set by plock_class_step_ctl (ctl.c)

    .text
    .even
    .globl plock_class_step_hook
plock_class_step_hook:
    moveq   #0x2c,%d0               | code 0x2c: the page turn never passes FUNC for it
    cmp.l   %d2,%d0
    beq     .Lstock
    moveq   #0x11,%d0
    move.l  %d0,-(%sp)
    jsr     pcs_key_down
    addq.l  #4,%sp
    tst.l   %d0
    beq     .Lstock
    move.l  %d2,-(%sp)
    jsr     pcs_value_class
    addq.l  #4,%sp
    movea.l %d0,%a0
    tst.l   0x3c(%a0)
    beq     .Lstock
    move.l  %d2,%d0                 | the descriptor row: table + 60 * code
    lsl.l   #6,%d0
    move.l  %d2,%d1
    lsl.l   #2,%d1
    sub.l   %d1,%d0
    lea     pcs_table,%a1
    adda.l  %d0,%a1
    move.l  8(%sp),%d0              | the value
    move.l  12(%sp),%d1             | the delta
    jsr     plock_semi
    tst.l   %d1
    bne.s   .Lstepped               | TUNE at SEMI: d0 is the semitone step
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
.Lstepped:
    moveq   #1,%d1
    move.b  %d1,plock_stepped       | a class step: the page turn re-arms the FUNC lead-in (lead_in.s, DT2)
    bra.s   .Lstore
.Lstock:
    jsr     (%a3)                   | the stock add and clamp, always (the firmware's own state around the edit stays as stock)
    move.l  %d0,-(%sp)              | its value; a plain turn: the module's plain-turn function, where the class has one, replaces it
    move.l  16(%sp),-(%sp)          | the delta (12 + 4)
    move.l  16(%sp),-(%sp)          | the value (8 + 8)
    move.l  %d2,-(%sp)
    jsr     plock_plain
    lea     12(%sp),%sp
    tst.l   %d1
    bne.s   1f
    move.l  (%sp),%d0               | not taken: the stock value
1:  addq.l  #4,%sp
.Lstore:
    movea.l (%a2),%a0
    move.l  %d3,-(%sp)
    jmp     pcs_site+6

| d0 = plock_plain(code, value, delta): the plain turn (no FUNC) of a code whose value-class row takes plain turns (a step function, +0x3c, and the
| mark "dkpl" in its second functor word, +0x38: a module parameter with dk_param_plain, core/services/machines). The invoker gets a copy of the
| function object whose data word has bit 31 set (a plain turn) and the descriptor's min, max and default; its result is clamped to min and max.
| d1 = 1 then; else d1 = 0 and d0 is undefined (the caller takes the stock add and clamp). Clobbers d0, d1, a0, a1 and the flags.
    .globl plock_plain
plock_plain:
    move.l  4(%sp),-(%sp)
    jsr     pcs_value_class
    addq.l  #4,%sp
    movea.l %d0,%a0
    tst.l   0x3c(%a0)
    beq.s   .Lpno
    move.l  0x38(%a0),%d1
    cmpi.l  #0x646b706c,%d1         | "dkpl"
    bne.s   .Lpno
    move.l  4(%sp),%d0              | the descriptor row: table + 60 * code
    move.l  %d0,%d1
    lsl.l   #6,%d0
    lsl.l   #2,%d1
    sub.l   %d1,%d0
    lea     pcs_table,%a1
    adda.l  %d0,%a1
    move.l  0x34(%a0),%d0           | the function object's data word, marked as a plain turn
    bset    #31,%d0
    movea.l 0x40(%a0),%a0           | its invoker
    clr.l   -(%sp)                  | the copy of the function object: {data | bit 31, 0}
    move.l  %d0,-(%sp)
    move.l  %sp,%d1
    move.l  0x10(%a1),-(%sp)        | default
    move.l  0x0c(%a1),-(%sp)        | max
    move.l  0x08(%a1),-(%sp)        | min
    move.l  32(%sp),-(%sp)          | the delta (12 + 20)
    move.l  32(%sp),-(%sp)          | the value (8 + 24)
    move.l  %d1,-(%sp)              | the function object
    jsr     (%a0)
    move.l  12(%sp),%d1             | clamp to min and max
    cmp.l   %d1,%d0
    bge.s   1f
    move.l  %d1,%d0
1:  move.l  16(%sp),%d1
    cmp.l   %d1,%d0
    ble.s   2f
    move.l  %d1,%d0
2:  lea     32(%sp),%sp
    moveq   #1,%d1
    rts
.Lpno:
    moveq   #0,%d1
    rts

| d0 = plock_semi(d0 value, d1 delta, a1 descriptor row): TUNE SNAP at SEMI (`plock_tune_semi`) on a TUNE code (the descriptor's range 0x400..0x7c00,
| default 0x4000: +-60 semitones of 256) moves the value to the next whole semitone in the delta's direction (from a value between two semitones, the
| nearer one that way), clamped to min and max; d1 = 1 then. Else d1 = 0 and d0 is undefined (the caller takes the class step: the octave snap).
| Clobbers d0, d1 and the flags; keeps a0 and a1.
    .globl plock_semi
plock_semi:
    tst.b   plock_tune_semi
    beq.s   .Lsno
    move.l  %d1,-(%sp)              | the delta
    move.l  0x08(%a1),%d1
    cmpi.l  #0x400,%d1
    bne.s   .Lsno4
    move.l  0x0c(%a1),%d1
    cmpi.l  #0x7c00,%d1
    bne.s   .Lsno4
    move.l  0x10(%a1),%d1
    cmpi.l  #0x4000,%d1
    bne.s   .Lsno4
    move.l  (%sp)+,%d1
    beq.s   .Lsdone                 | no move
    bmi.s   1f
    andi.l  #0xffffff00,%d0         | up: down to the semitone, then one up
    addi.l  #0x100,%d0
    bra.s   2f
1:  addi.l  #0xff,%d0               | down: up to the semitone, then one down
    andi.l  #0xffffff00,%d0
    subi.l  #0x100,%d0
2:  move.l  0x08(%a1),%d1           | clamp to min and max
    cmp.l   %d1,%d0
    bge.s   3f
    move.l  %d1,%d0
3:  move.l  0x0c(%a1),%d1
    cmp.l   %d1,%d0
    ble.s   .Lsdone
    move.l  %d1,%d0
.Lsdone:
    moveq   #1,%d1
    rts
.Lsno4:
    addq.l  #4,%sp
.Lsno:
    moveq   #0,%d1
    rts
