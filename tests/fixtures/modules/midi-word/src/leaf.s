| The leaf the CC word points at: one instruction of its own, then a jump to the stock handler. It never blocks, calls or pushes, so none of its code is on the stack once the
| stock handler runs. The counter is read by the test through the absolute address in the first instruction.
    .text
    .balignw 4, 0x4e71

    .globl midi_word_leaf
midi_word_leaf:
    addq.l  #1,midi_word_count
    jmp     cf.midi.fn.cc_handler

| The rewrite leaf (finding 249 section on rewriting), 12 bytes after midi_word_leaf: the test points the CC word at it. It searches 64 entries for (status, number), and
| hands the stock handler a message of its own with the status of the target track's channel, another number and a scaled value, or rewrites the message in place (mode 1).
| Entry at SP: return, message pointer, size, flags. Uses d0, d1, a0, a1 only (the C scratch registers); never blocks, calls or pushes; leaves by jmp or rts.
| midi_rw: +0 address of the track channel words, +4 address of the auto channel word, +8 mapped, +12 unmapped, +16 dropped, +20 the message, +24 mode,
| +28 64 entries of 8 bytes: status, number, track, new number, value low, value high, 2 unused.
    .balignw 4, 0x4e71
    .globl midi_rewrite_leaf
midi_rewrite_leaf:
    lea     midi_rw,%a1
    movea.l 4(%sp),%a0
    move.w  (%a0),%d0
    lea     28(%a1),%a1
    moveq   #64,%d1
1:  cmp.w   (%a1),%d0
    beq.s   2f
    addq.l  #8,%a1
    subq.l  #1,%d1
    bne.s   1b
    addq.l  #1,midi_rw+12
    jmp     cf.midi.fn.cc_handler
2:  moveq   #2,%d0
    cmp.l   midi_rw+24,%d0
    beq.w   midi_rw_store              | mode 2 (B): store the value for the UI tick
    bcs.w   midi_rw_direct             | mode 3 (D): call the stock setter of one parameter here
    mvz.b   2(%a1),%d0
    movea.l midi_rw,%a0
    move.l  (%a0,%d0.l*4),%d0         | the track's channel; above 15: off
    moveq   #15,%d1
    cmp.l   %d0,%d1
    bcs.w   3f
    movea.l midi_rw+4,%a0
    cmp.l   (%a0),%d0                 | on the auto channel it would reach the active track
    beq.w   3f
    addq.l  #1,midi_rw+8
    lea     midi_rw+20,%a0
    addi.l  #0xb0,%d0
    move.b  %d0,(%a0)
    move.b  3(%a1),%d0
    move.b  %d0,1(%a0)
    mvz.b   5(%a1),%d0
    mvz.b   4(%a1),%d1
    sub.l   %d1,%d0                   | high - low
    movea.l 4(%sp),%a0
    mvz.b   2(%a0),%d1
    mulu.w  %d1,%d0
    addi.l  #63,%d0
    divu.w  #127,%d0
    mvz.w   %d0,%d0
    mvz.b   4(%a1),%d1
    add.l   %d1,%d0
    lea     midi_rw+20,%a1
    move.b  %d0,2(%a1)
    moveq   #0x10,%d0                 | the dispatch said "auto channel": say the plain value of its port
    cmp.l   12(%sp),%d0
    bne.s   4f
    moveq   #8,%d0
    move.l  %d0,12(%sp)
4:  moveq   #4,%d0
    cmp.l   12(%sp),%d0
    bne.s   5f
    moveq   #2,%d0
    move.l  %d0,12(%sp)
5:  tst.l   midi_rw+24
    bne.s   6f
    move.l  %a1,4(%sp)
    jmp     cf.midi.fn.cc_handler
6:  move.b  (%a1)+,(%a0)+                | three bytes: a DIN message's fourth byte is the next message's status
    move.b  (%a1)+,(%a0)+
    move.b  (%a1),(%a0)
    jmp     cf.midi.fn.cc_handler
3:  addq.l  #1,midi_rw+16
    rts

| B: the entry's byte 6 is the value, byte 7 says it is new. Then the message is consumed.
midi_rw_store:
    movea.l 4(%sp),%a0
    move.b  2(%a0),6(%a1)
    move.b  #1,7(%a1)
    addq.l  #1,midi_rw+8
    rts

| D: the object of the code and track, then slot 13 of its vtable (obj, code, raw, track, lock), as stock's CC does for a sound or FX set. Both calls
| may block, so the leaf stays on the stack: midi_rw+560 counts the calls in flight and the service's can_stop answers busy while it is not 0.
midi_rw_direct:
    addq.l  #1,midi_rw+560
    addq.l  #1,midi_rw+8
    lea     -12(%sp),%sp
    movem.l %d2-%d3/%a2,(%sp)          | the message pointer is now at 16(sp)
    movea.l %a1,%a2
    bsr.w   midi_rw_value              | d2 = code, d3 = track, d0 = raw value of the byte in d0
    movea.l 16(%sp),%a0
    mvz.b   2(%a0),%d0
    bsr.w   midi_rw_raw
    move.l  %d0,-(%sp)                | keep the raw value
    move.l  %d3,-(%sp)
    move.l  %d2,-(%sp)
    movea.l midi_rw+552,%a0
    jsr     (%a0)                     | project()
    move.l  %d0,-(%sp)
    movea.l midi_rw+544,%a0
    jsr     (%a0)                     | object_of(project, code, track)
    lea     12(%sp),%sp
    movea.l (%sp)+,%a0                | raw
    pea     1.w
    move.l  %d3,-(%sp)
    move.l  %a0,-(%sp)
    move.l  %d2,-(%sp)
    move.l  %d0,-(%sp)
    movea.l %d0,%a0
    movea.l (%a0),%a0
    movea.l 52(%a0),%a0               | slot 13
    jsr     (%a0)
    lea     20(%sp),%sp
    movem.l (%sp),%d2-%d3/%a2
    lea     12(%sp),%sp
    subq.l  #1,midi_rw+560
    rts

| entry a2 -> d2 = code, d3 = track
midi_rw_value:
    move.l  midi_rw+540,%d2
    mvz.b   2(%a2),%d3
    rts
| d0 = the 7-bit value, entry a2 -> d0 = (low + (v*(high-low)+63)/127) << 8. Uses d1.
midi_rw_raw:
    mvz.b   5(%a2),%d1
    move.l  %d0,-(%sp)
    mvz.b   4(%a2),%d0
    sub.l   %d0,%d1
    move.l  (%sp)+,%d0
    mulu.w  %d1,%d0
    addi.l  #63,%d0
    divu.w  #127,%d0
    mvz.w   %d0,%d0
    mvz.b   4(%a2),%d1
    add.l   %d1,%d0
    lsl.l   #8,%d0
    rts

| The service's tick, once per UI pass (B): sets every new value with the firmware's setter, switches (1, 0, 1). Also holds the mutex at
| midi_rw+576 while midi_rw+568 is not 0, so that a test can block a D call in the MIDI task.
    .globl midi_rw_tick
midi_rw_tick:
    addq.l  #1,midi_rw+556
    lea     -16(%sp),%sp
    movem.l %d2-%d4/%a2,(%sp)
    tst.l   midi_rw+568
    beq.s   1f
    tst.l   midi_rw+572
    bne.s   2f
    move.l  midi_rw+576,-(%sp)
    movea.l midi_rw+580,%a0
    jsr     (%a0)
    addq.l  #4,%sp
    moveq   #1,%d0
    move.l  %d0,midi_rw+572
    bra.s   2f
1:  tst.l   midi_rw+572
    beq.s   2f
    move.l  midi_rw+576,-(%sp)
    movea.l midi_rw+584,%a0
    jsr     (%a0)
    addq.l  #4,%sp
    clr.l   midi_rw+572
2:  lea     midi_rw+28,%a2
    moveq   #64,%d4
3:  tst.b   7(%a2)
    beq.s   4f
    clr.b   7(%a2)                    | first: a new message after this sets it again
    bsr.w   midi_rw_value
    mvz.b   6(%a2),%d0
    bsr.w   midi_rw_raw
    move.l  %d0,-(%sp)
    move.l  %d3,-(%sp)
    move.l  %d2,-(%sp)
    movea.l midi_rw+552,%a0
    jsr     (%a0)
    move.l  %d0,-(%sp)
    movea.l midi_rw+544,%a0
    jsr     (%a0)
    lea     12(%sp),%sp
    movea.l (%sp)+,%a0
    pea     1.w                       | redraw
    clr.l   -(%sp)                    | send
    pea     1.w                       | lock
    move.l  %d3,-(%sp)
    move.l  %a0,-(%sp)
    move.l  %d2,-(%sp)
    move.l  %d0,-(%sp)
    movea.l midi_rw+548,%a0
    jsr     (%a0)
    lea     28(%sp),%sp
4:  addq.l  #8,%a2
    subq.l  #1,%d4
    bne.s   3b
    movem.l (%sp),%d2-%d4/%a2
    lea     16(%sp),%sp
    rts

    .section .bss
    .balign 4
    .globl midi_word_count
midi_word_count:
    .space 4

    .balign 4
    .globl midi_rw
midi_rw:
    .space 600
