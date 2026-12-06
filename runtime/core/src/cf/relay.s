/* core/runtime: the shared stub of the site relay (docs/plans/site-relay.md sections 3.4 and 3.5).
 *
 * A relay site is patched once with `jmp.l` to the thunk of its pool entry (RuntimeMemory's relay pool, 128 bytes an entry; layout in package/loader/relay/entry.rs):
 *     +0   lea    -4(%sp),%sp        4FEF FFFC   (LEA and MOVEM leave the condition codes alone; a MOVE would clobber them)
 *     +4   movem.l %a0,(%sp)         48D7 0100
 *     +8   lea    <desc>,%a0         41F9 <abs32>
 *     +14  jmp    relay_shared       4EF9 <abs32>
 *     +20  nop padding to +32        4E71
 *     +32  desc: row u32 (0 = empty), arg u32, tail u32, resume u32
 *     +48  tail bytes
 * `row` is the address of the callback that the owner of the site installed, 0 when no one owns the site now; `tail` is the runtime address of the tail of the site inside the entry
 * (the displaced instructions as patchkit relocated them, ending in a jump back behind the site or in a jump that does not return); `resume` is the address inside the tail where a
 * Consumed action continues, always a valid address (the start of the tail for a site that does not consume).
 *
 * Callback contract:
 *     u32 row(SiteFrame *frame, u32 arg)         extern "C"
 *     SiteFrame = u32 d[8], u32 a[7], u32 ccr    (64 bytes; frame->a[0] is the a0 the site had; ccr: the low byte is the condition codes the site had, and the callback may
 *                                                 change it for CONTINUE)
 * The site's stack starts at frame + 68: for a function-entry site frame + 68 holds the return address and the arguments follow at +72. Word 64 of the frame (the slot) is the
 * stub's. Return value (an action): 0 = CONTINUE (run the displaced instructions through the tail, then the firmware goes on), 1 = RETURN (leave the firmware function at once: the
 * registers and the condition codes come back from the frame, d0 is frame->d[0] (the result), and the stub returns through the return address at frame + 68; valid only at a
 * function-entry site, the site's doc says whether RETURN is valid), 2 = CONSUMED (the service did the work of the site's first instruction, a call: the registers come back from the
 * frame with d0 = frame->d[0], and the firmware goes on at `resume` as if the call had returned; on a site that does not consume, `resume` is the start of the tail and CONSUMED
 * acts as CONTINUE with d0 changed). Any other value is CONTINUE. The callback runs in the context of the site (an interrupt for a CTX_IRQ site,
 * possibly re-entrantly) and follows the interrupt rules. The condition codes are saved and restored, so a relay is safe at any site.
 */
    .equ    DESC_ROW, 0                 /* the words of the descriptor (RelayEntry::DESC_* in relay/entry.rs, compared by a host test) */
    .equ    DESC_ARG, 4
    .equ    DESC_TAIL, 8
    .equ    DESC_RESUME, 12
    .equ    ACTION_RETURN, 1             /* the actions the row returns (dkrt_abi::site_frame::Action, compared by a host test) */
    .equ    ACTION_CONSUMED, 2
    .equ    FRAME_D, 0                  /* the frame the stub builds (dkrt_abi::site_frame, compared by a host test): d0..d7 */
    .equ    FRAME_A0, 32                /* a0..a6 */
    .equ    FRAME_CCR, 60               /* the condition codes */
    .equ    FRAME_BYTES, 64             /* the saved registers and the condition codes; the stub's slot follows */
    .equ    SITE_STACK, 68              /* the site's stack: the slot is the word before it */
    .text
    .even
    .globl relay_shared
relay_shared:                       /* entry: (%sp) = the site's a0, pushed by the thunk; %a0 = desc */
    lea     -FRAME_BYTES(%sp),%sp
    movem.l %d0-%d7/%a0-%a6,FRAME_D(%sp)   /* frame: d0..d7 at 0..28, a0..a6 at 32..56 */
    move.w  %ccr,%d0
    andi.l  #0xff,%d0               /* move.w leaves the high bits of d0 stale */
    move.l  %d0,FRAME_CCR(%sp)      /* frame.ccr */
    move.l  FRAME_BYTES(%sp),FRAME_A0(%sp)  /* frame.a0 = the site's a0 (the slot holds it until the stub overwrites it) */
    move.l  %a0,%a2                 /* a2 = desc (callee-saved) */
    move.l  DESC_TAIL(%a2),FRAME_BYTES(%sp)  /* slot = the tail address (the CONTINUE target) */
    move.l  DESC_ROW(%a2),%d0       /* row */
    beq.s   1f
    move.l  %d0,%a1
    move.l  DESC_ARG(%a2),-(%sp)    /* arg */
    pea     4(%sp)                  /* the frame pointer */
    jsr     (%a1)                   /* u32 row(SiteFrame *frame, u32 arg) */
    addq.l  #8,%sp
    moveq   #ACTION_CONSUMED,%d1
    cmp.l   %d1,%d0
    beq.s   2f
    moveq   #ACTION_RETURN,%d1
    cmp.l   %d1,%d0
    bne.s   1f
    move.l  FRAME_CCR(%sp),%d0
    move.w  %d0,%ccr
    movem.l FRAME_D(%sp),%d0-%d7/%a0-%a6   /* RETURN: d0 from frame.d0 (movem/lea/rts leave CCR) */
    lea     SITE_STACK(%sp),%sp             /* drop the frame and the slot: sp = the site's sp (the return address) */
    rts
2:  move.l  DESC_RESUME(%a2),FRAME_BYTES(%sp)   /* CONSUMED: the slot = the resume address; the frame is restored and dropped as for CONTINUE, d0 is the service's */
1:  move.l  FRAME_CCR(%sp),%d0
    move.w  %d0,%ccr
    movem.l FRAME_D(%sp),%d0-%d7/%a0-%a6   /* CONTINUE (0), CONSUMED (the slot holds resume) and any other value */
    lea     FRAME_BYTES(%sp),%sp
    rts                             /* pops the slot: jumps to the tail (CONTINUE) or to resume (CONSUMED) */
