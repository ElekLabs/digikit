| core/direct-jump: the three hooks of the pattern change in the sequencer's tick interrupt (DT2 1.17, finding 161). ColdFire, gas, mcpu=54418.
|
| The stock change: on tick 2 of the last step of a pattern the interrupt stages the next request; on tick 0 of the next step it peeks the ring again,
| switches pattern, master length and start step (0) and derives the global step and the track starts from the start; the trigs of the new step are
| read on the tick after. With `dj_on` set and a new request list for another pattern (a pick while playing, or the first pattern of a chain), the
| apply hook stages it on tick 0 of any step, so the change is the next step boundary, wherever in the step the pick came; the start hook makes the
| start the global step modulo the new length; the reseat hook starts every track on that step (on a PER TRACK pattern: each track at its old next
| step modulo its own length). `dj_pend` carries the choice through the change: 1 staged, 2 started. The three sites run in one pass of tick 0 and
| nothing else branches into the change, so `dj_pend` never outlives the tick that set it (the apply hook clears it first).
    .bss
    .globl dj_on
dj_on:      .space 1                | the switch: 0 off (stock), 1 on
dj_pend:    .space 1
    .even

    .text
    .even

| cf.seq.hook.apply_test, in place of `tst.l staged` on tick 0 of a step (the global step has advanced): d3, d4..d7 and a2..a6 are live, d0, d1, d2, a0,
| a1 free. With the switch on, nothing staged, a request list that is new (ring index -1: a pick or a chain the change has not taken yet), the ring as
| the request source now and next (no song object: its rows change at their ends, as stock) and a first entry for another pattern without the stop
| flag: send its program change as the stock staging does, stage it and mark it ours (dj_pend 1). The stock apply that follows peeks the ring again
| (the interrupt is not interrupted by the task that writes the ring, so it reads the same request), and this step boundary is the change. The pending
| start and end words the stock staging writes (0 and -1) are not written here: no code of the image stores another value in them.
    .globl direct_jump_apply_hook
direct_jump_apply_hook:
    clr.b   dj_pend
    tst.l   dj_staged
    bne.s   .Lapply_stock
    tst.b   dj_on
    beq.s   .Lapply_stock
    moveq   #-1,%d0
    cmp.l   dj_request_index,%d0    | not a new request list: stock
    bne.s   .Lapply_stock
    move.l  dj_request_source,%d0   | a song object waits: stock
    cmp.l   dj_request_next,%d0
    bne.s   .Lapply_stock
    cmp.l   #dj_request_ring,%d0    | a song object is the source (song mode): stock
    bne.s   .Lapply_stock
    movea.l %d0,%a1
    movea.l 4(%a1),%a1              | the peek: copies the next request to a0
    lea     0x64(%sp),%a0
    jsr     (%a1)
    move.l  0x64(%sp),%d0           | its pattern
    beq.s   .Lapply_stock
    cmp.l   dj_pattern,%d0          | the playing pattern: nothing to jump to (the stock change comes at the end)
    beq.s   .Lapply_stock
    moveq   #1,%d1
    cmp.b   0x78(%sp),%d1           | a request that stops after the pattern: stock
    beq.s   .Lapply_stock
    move.b  %d1,dj_pend             | 1: staged by us
    move.l  %d1,dj_staged
    move.l  %d0,-(%sp)
    jsr     dj_program_change
    addq.l  #4,%sp
.Lapply_stock:
    tst.l   dj_staged               | the flags for the `beq.w` after the site
    jmp     dj_apply_site+6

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
| The stock loop before the site derived each track's start and part-step wait from the start step with the speeds of the old pattern (its a5), which
| is right for the stock start 0 only: a pattern or a track at another speed would start at a scaled step, past its end when the old one was faster.
| For our change every track starts on this boundary instead: at the start step, or on a PER TRACK pattern at its old next step modulo its own length;
| the part-step waits (the 16 words 0x20 after the starts, as the stock loop addresses them) are 0 and the delay bits stay as they were, which is what
| the stock change leaves for start 0.
    .globl direct_jump_reseat_hook
direct_jump_reseat_hook:
    move.b  dj_pend,%d0
    moveq   #2,%d1
    cmp.b   %d1,%d0
    beq.s   .Lreseat_ours
    move.w  %d4,dj_delay_mask
    jmp     dj_reseat_site+6
.Lreseat_ours:
    clr.b   dj_pend
    move.l  %a2,-(%sp)
    move.l  %d3,-(%sp)
    movea.l dj_pattern,%a0
    move.l  #0x1db79,%d0
    mvs.b   (%a0,%d0.l),%d3         | the new pattern's length mode: 1 PER TRACK
    lea     dj_track_step,%a1
    lea     dj_track_start,%a2
    moveq   #16,%d2
.Lreseat_loop:
    move.l  dj_start,%d0            | the start step (below the new length)
    moveq   #1,%d1
    cmp.l   %d1,%d3
    bne.s   4f
    mvs.w   0x48c(%a0),%d1          | PER TRACK: the track's length
    ble.s   4f                      | no length: the start step
    mvz.b   (%a1),%d0               | its next step in the old pattern
    cmp.l   %d1,%d0
    blt.s   4f
    move.l  %d0,%d4                 | d0 = d0 mod d1
    divs.l  %d1,%d4
    muls.l  %d1,%d4
    sub.l   %d4,%d0
4:  move.w  %d0,(%a2)
    clr.w   0x20(%a2)               | no part-step wait
    addq.l  #1,%a1
    addq.l  #2,%a2
    lea     0x6a5(%a0),%a0
    subq.l  #1,%d2
    bne.s   .Lreseat_loop
    move.l  (%sp)+,%d3
    movea.l (%sp)+,%a2
    jmp     dj_reseat_site+6
