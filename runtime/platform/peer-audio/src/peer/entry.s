    /* Section 7 of OS 1.42, checked by core/peer-image before extension. */
    .equ STOCK_IMAGE,          0x40000400
    .equ STOCK_ENTRY,          0x40001070
    .equ STOCK_STACK,          0x48000000
    .equ STOCK_STACK_OPERAND,  0x4000107c
    /* The stock machine stage FUN_40004324 (stock_machine_render) and the operand of its call (stock_machine_render_operand) are
     * externs of module.toml: anchors cf.peer.fn.machine_render and cf.peer.site.machine_render_operand of ports/fw/peer.toml. */

    .include "layout.inc"

    .section .text.peer_audio,"ax"
    .balign 2
    .globl peer_audio_entry, peer_audio_render, peer_audio_stock_render
peer_audio_entry:
    /* The boot record of the peer events (wire.h): each step is written once, always, whatever `enable` says, because a boot that fails does so before any debug module can
     * ask for events. Offsets of PeerAudioEvents (asserted in wire.h): 0 magic, 4 version and cpu, 8 generation, 12 enable, 16 step, 20 detail[6], 44 head. The step word comes
     * after its detail. The entry runs in place (it is not copied), so its own address is a pc-relative lea. */
    lea     -32(%sp),%sp
    movem.l %d0-%d3/%a0-%a3,(%sp)
    movea.l #PA_EVENTS,%a3
    move.l  (%a3),%d0
    cmpi.l  #PA_EVENTS_MAGIC,%d0
    bne.s   1f
    move.l  8(%a3),%d0              /* a boot after a boot: the next generation, MAIN's enable word stays */
    addq.l  #1,%d0
    bra.s   2f
1:  clr.l   12(%a3)                 /* a window nobody has written: no listener is known */
    moveq   #1,%d0
2:  move.l  %d0,8(%a3)
    moveq   #0,%d1
    move.l  %d1,16(%a3)
    move.l  %d1,20(%a3)
    move.l  %d1,24(%a3)
    move.l  %d1,28(%a3)
    move.l  %d1,32(%a3)
    move.l  %d1,36(%a3)
    move.l  %d1,40(%a3)
    move.l  %d1,44(%a3)
    move.l  #((PA_EVENTS_VERSION<<16)+PA_EVENTS_CPU_PEER),%d1
    move.l  %d1,4(%a3)
    move.l  #PA_EVENTS_MAGIC,%d1
    move.l  %d1,(%a3)
    /* step 1: entered, with the entry's program counter */
    lea     peer_audio_entry(%pc),%a0
    move.l  %a0,20(%a3)
    moveq   #1,%d1
    move.l  %d1,16(%a3)
    /* the receiver, copied to peer DDR */
    lea     peer_audio_render(%pc),%a0
    lea     peer_audio_end(%pc),%a1
    move.l  %a1,%d0
    sub.l   %a0,%d0
    lsr.l   #1,%d0
    move.l  %d0,%d2                 /* halfwords, kept for the read-back */
    movea.l #PA_RECEIVER,%a1
3:  move.w  (%a0)+,(%a1)+
    subq.l  #1,%d0
    bne.s   3b
    /* step 2: read it back; the detail is 0 or the address of the first halfword that differs */
    lea     peer_audio_render(%pc),%a0
    movea.l #PA_RECEIVER,%a1
    move.l  %d2,%d0
4:  move.w  (%a0)+,%d1
    cmp.w   (%a1)+,%d1
    bne.s   5f
    subq.l  #1,%d0
    bne.s   4b
    moveq   #0,%d1
    bra.s   6f
5:  move.l  %a1,%d1
    subq.l  #2,%d1
6:  move.l  %d1,24(%a3)
    moveq   #2,%d1
    move.l  %d1,16(%a3)
    /* the state area, cleared */
    movea.l #PA_STATE,%a1
    move.l  #((PA_PCM-PA_STATE)/4),%d1
7:  clr.l   (%a1)+
    subq.l  #1,%d1
    bne.s   7b
    /* step 3: read it back; the detail is 0 or the address of the first word that is not zero */
    movea.l #PA_STATE,%a1
    move.l  #((PA_PCM-PA_STATE)/4),%d0
8:  tst.l   (%a1)+
    bne.s   9f
    subq.l  #1,%d0
    bne.s   8b
    moveq   #0,%d1
    bra.s   10f
9:  move.l  %a1,%d1
    subq.l  #4,%d1
10: move.l  %d1,28(%a3)
    moveq   #3,%d1
    move.l  %d1,16(%a3)
    /* step 4: jumping to the stock entry, with the stack pointer it will see */
    lea     32(%sp),%a0
    move.l  %a0,32(%a3)
    moveq   #4,%d1
    move.l  %d1,16(%a3)
    movem.l (%sp),%d0-%d3/%a0-%a3
    lea     32(%sp),%sp
    jmp     STOCK_ENTRY

    .even
peer_audio_render:
    /* The stock machine stage FUN_40004324(buf, rec, start, release) of the audio interrupt (call at 0x40000a34):
     * four stack arguments, popped by the ISR, not by the callee. */
    move.l  16(%sp),-(%sp)
    move.l  16(%sp),-(%sp)
    move.l  16(%sp),-(%sp)
    move.l  16(%sp),-(%sp)
    movea.l peer_audio_stock_render(%pc),%a0
    jsr     (%a0)
    lea     16(%sp),%sp
    lea     -16(%sp),%sp
    movem.l %d0-%d1/%a0-%a1,(%sp)
    /* peer_audio_frame(wire, state, output, pcm, slots, stock, stats, timer, arena, records, events): the stock
     * machine call's first argument is the output lanes, its second the records. The frame hook reads the notes and knobs
     * from the stock frame copy. */
    pea     PA_EVENTS
    move.l  28(%sp),-(%sp)
    pea     PA_VOICE_BASE
    pea     PA_TIMER
    pea     PA_PEER_STATS
    pea     PA_STOCK_FRAME
    pea     PA_RENDERERS
    pea     PA_PCM
    move.l  52(%sp),-(%sp)
    pea     PA_STATE
    pea     PA_PEER_MAILBOX
    bsr.w   peer_audio_frame
    lea     44(%sp),%sp
    movem.l (%sp),%d0-%d1/%a0-%a1
    lea     16(%sp),%sp
    rts

    /* The stock machine stage address, stored by dk_peer_image_extend into the image copy (the receiver is copied and
     * holds no relocation: the copy has no fixup step). */
    .balign 4,0x4e71
peer_audio_stock_render:
    nop                             /* two nops: the ISA check reads the text section as code */
    nop

    .section .rodata
    .balign 4
    .globl peer_audio_layout, peer_audio_mailbox, peer_audio_stats, peer_audio_events
peer_audio_layout:
    .long STOCK_IMAGE,STOCK_ENTRY,STOCK_STACK,STOCK_STACK_OPERAND
    .long stock_machine_render,stock_machine_render_operand,PA_RECEIVER,PA_STATE,PA_RENDERERS
peer_audio_mailbox:
    .long PA_MAIN_MAILBOX
peer_audio_stats:
    .long PA_MAIN_STATS
    .globl peer_audio_events
peer_audio_events:
    .long PA_MAIN_EVENTS
