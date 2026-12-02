| core/plock-class-step: the add and clamp of the plain turn (cf.param.hook.turn_step). ColdFire, gas, mcpu=54418. DT2 1.17 only (the DN2 1.12 site is
| not declared).
|
| Entered by `jmp` in place of `move.l d2,-(a7); move.l a2,-(a7); jsr (a3)` in SoundParameterSet vtable +0x2c (the turn without FUNC, or with FUNC on a
| code whose class has no step function): the value at 0(sp) and the delta at 4(sp), d2 the code, a2 the object, a3 the stock step (vtable +0x20, add
| and clamp). d0, d1, a0, a1 and the flags are free (the stock step clobbers them).
|
| The displaced moves (the caller drops what they push) and the stock step run as stock; where the code's class takes plain turns (`plock_plain`, hook.s: a
| module parameter with dk_param_plain) d0 is then the module's value instead. On at site + 6, the live setter.
    .text
    .even
    .globl plock_turn_step_hook
plock_turn_step_hook:
    move.l  %d2,-(%sp)              | the displaced moves and the stock add and clamp, always
    move.l  %a2,-(%sp)
    jsr     (%a3)
    move.l  %d0,-(%sp)              | its value; the module's plain-turn function replaces it where the class has one
    move.l  16(%sp),-(%sp)          | the delta (12 + 4)
    move.l  16(%sp),-(%sp)          | the value (8 + 8)
    move.l  %d2,-(%sp)              | the code
    jsr     plock_plain
    lea     12(%sp),%sp
    tst.l   %d1
    bne.s   1f
    move.l  (%sp),%d0               | not taken: the stock value
1:  addq.l  #4,%sp
    jmp     ptu_site+6
