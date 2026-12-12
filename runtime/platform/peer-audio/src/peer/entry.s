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
    lea     -16(%sp),%sp
    movem.l %d0-%d1/%a0-%a1,(%sp)
    lea     peer_audio_render(%pc),%a0
    lea     peer_audio_end(%pc),%a1
    move.l  %a1,%d0
    sub.l   %a0,%d0
    lsr.l   #1,%d0
    movea.l #PA_RECEIVER,%a1
1:  move.w  (%a0)+,(%a1)+
    subq.l  #1,%d0
    bne.s   1b
    movea.l #PA_STATE,%a1
    move.l  #((PA_PCM-PA_STATE)/4),%d1
2:  clr.l   (%a1)+
    subq.l  #1,%d1
    bne.s   2b
    movem.l (%sp),%d0-%d1/%a0-%a1
    lea     16(%sp),%sp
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
    /* peer_audio_frame(wire, state, output, pcm, slots, stock, stats, timer, arena, records): the stock
     * machine call's first argument is the output lanes, its second the records. The frame hook reads the notes and knobs
     * from the stock frame copy. */
    move.l  24(%sp),-(%sp)
    pea     PA_VOICE_BASE
    pea     PA_TIMER
    pea     PA_PEER_STATS
    pea     PA_STOCK_FRAME
    pea     PA_RENDERERS
    pea     PA_PCM
    move.l  48(%sp),-(%sp)
    pea     PA_STATE
    pea     PA_PEER_MAILBOX
    bsr.w   peer_audio_frame
    lea     40(%sp),%sp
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
    .globl peer_audio_layout, peer_audio_mailbox, peer_audio_stats
peer_audio_layout:
    .long STOCK_IMAGE,STOCK_ENTRY,STOCK_STACK,STOCK_STACK_OPERAND
    .long stock_machine_render,stock_machine_render_operand,PA_RECEIVER,PA_STATE,PA_RENDERERS
peer_audio_mailbox:
    .long PA_MAIN_MAILBOX
peer_audio_stats:
    .long PA_MAIN_STATS
