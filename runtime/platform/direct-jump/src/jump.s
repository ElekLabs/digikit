| core/direct-jump: the three hooks of the pattern change in the sequencer's tick interrupt (DT2 1.17, finding 161). ColdFire, gas, mcpu=54418.
|
| The stock change: on tick 2 of a step the interrupt peeks at the next pattern request and, when the next step ends the pattern, stages it (site + 0x78);
| on tick 0 of the next step it switches pattern, master length and start step (0) and derives the global step and the track starts from the start.
| With `dj_on` set and exactly one request for another pattern (a pick while playing; not a chain, a song or a stop request), the test hook stages it on
| any step, so the change happens on the next step; the start hook makes the start the global step modulo the new length; on a PER TRACK pattern the
| reseat hook sets each track's start to its old next step modulo its own length. `dj_pend` carries the choice from tick 2 to tick 0: 1 staged, 2 started.
    .bss
    .globl dj_on
dj_on:      .space 1                | the switch: 0 off (stock), 1 on
dj_pend:    .space 1
    .even

    .text
    .even

| cf.seq.hook.change_test, in place of `mvs.w master_len,d1`: d0 the next request's pattern, d4 1 when a song or chain object waits, the entry at 0x64(sp).
    .globl direct_jump_test_hook
direct_jump_test_hook:
    tst.b   dj_on
    beq.s   .Ltest_stock
    tst.l   %d4                     | a song or chain object waits: stock
    bne.s   .Ltest_stock
    tst.l   %d0                     | no pattern (stop at the end): stock
    beq.s   .Ltest_stock
    cmp.l   dj_pattern,%d0          | the same pattern: stock (loop)
    beq.s   .Ltest_stock
    moveq   #1,%d1
    cmp.b   0x78(%sp),%d1           | a request that stops after the pattern (flag byte 1; -1 none): stock
    beq.s   .Ltest_stock
    cmp.l   dj_request_count,%d1    | a chain of requests: stock
    bne.s   .Ltest_stock
    move.b  %d1,dj_pend             | 1: staged by us
    jmp     dj_test_site+0x78
.Ltest_stock:
    mvs.w   dj_master_len,%d1
    jmp     dj_test_site+6

| cf.seq.hook.start_load, in place of `move.l start,d0`; d2 and d7 are live, d0, d1, d4, a0, a1 free.
    .globl direct_jump_start_hook
direct_jump_start_hook:
    move.b  dj_pend,%d0
    moveq   #1,%d1
    cmp.b   %d1,%d0
    bne.s   .Lstart_stock
    moveq   #2,%d0
    move.b  %d0,dj_pend
    mvs.w   dj_master_len,%d1       | the new length: the master length, below 2 the pattern length
    moveq   #1,%d0
    cmp.l   %d1,%d0
    blt.s   1f
    movea.l dj_pattern,%a0
    move.l  #0x1db74,%d0
    mvs.w   (%a0,%d0.l),%d1
1:  mvz.w   dj_step,%d0             | the global step, already advanced and wrapped by the old length
    tst.l   %d1
    ble.s   2f
    move.l  %d0,%d4                 | d0 = d0 mod d1
    divs.l  %d1,%d4
    muls.l  %d1,%d4
    sub.l   %d4,%d0
2:  move.l  %d0,dj_start
    jmp     dj_start_site+6
.Lstart_stock:
    move.l  dj_start,%d0
    jmp     dj_start_site+6

| cf.seq.hook.reseat_tail, in place of `move.w d4,delay_mask`; d0, d1, d2, d4, a0, a1 free (a call follows; d2 and d4 are loaded again before use).
    .globl direct_jump_reseat_hook
direct_jump_reseat_hook:
    move.w  %d4,dj_delay_mask
    move.b  dj_pend,%d0
    moveq   #2,%d1
    cmp.b   %d1,%d0
    bne.s   .Lreseat_out
    clr.b   dj_pend
    movea.l dj_pattern,%a0
    move.l  #0x1db79,%d0
    move.b  (%a0,%d0.l),%d0
    moveq   #1,%d1
    cmp.b   %d1,%d0                 | PER TRACK lengths only: otherwise every track starts at the start step
    bne.s   .Lreseat_out
    move.l  %a2,-(%sp)
    lea     dj_track_step,%a1
    lea     dj_track_start,%a2
    moveq   #16,%d2
.Lreseat_loop:
    mvs.w   0x48c(%a0),%d1          | the track's length
    mvz.b   (%a1),%d0               | its next step in the old pattern
    tst.l   %d1
    ble.s   3f
    cmp.l   %d1,%d0
    blt.s   4f
    move.l  %d0,%d4                 | d0 = d0 mod d1
    divs.l  %d1,%d4
    muls.l  %d1,%d4
    sub.l   %d4,%d0
4:  move.w  %d0,(%a2)
3:  addq.l  #1,%a1
    addq.l  #2,%a2
    lea     0x6a5(%a0),%a0
    subq.l  #1,%d2
    bne.s   .Lreseat_loop
    movea.l (%sp)+,%a2
.Lreseat_out:
    jmp     dj_reseat_site+6
