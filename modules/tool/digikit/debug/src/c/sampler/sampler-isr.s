/* The sampler's interrupt handler: PIT1, level 6 (the module's [[interrupt]]). It sets the next period, which also clears the timer's flag,
 * and counts the interrupted address in the active bank (sample-bank.h). Idle loops and addresses outside RAM are sorted out when the window
 * closes. It takes no lock, calls nothing and waits for nothing. With no bank it only clears the flag. When `left` samples pass with no new
 * value from the owner, it stops its own timer: nothing reads the run.
 *
 * At most 52 instructions for a sample. ColdFire exception frame at entry: u16 format and vector, u16 SR, u32 PC. */
    .equ PCSR, 0xfc084000
    .equ PMR, 0xfc084002
    /* dk_sampler_shared: the bank, the random state, the mask, the base, the samples left (sampler.h) */
    .equ BANK, 0
    .equ RANDOM, 4
    .equ MASK, 8
    .equ BASE, 12
    .equ LEFT, 16
    /* SampleBank: taken, handler, dropped, then the slots of address and count */
    .equ TAKEN, 0
    .equ HANDLER, 4
    .equ DROPPED, 8
    .equ SLOTS, 12

    /* one probe: take a free slot, or the slot of this address */
    .macro probe step=8
    move.l  (%a1),%d1
    beq.s   2f
    cmp.l   %d0,%d1
    beq.s   3f
    .if \step
    addq.l  #\step,%a1
    .endif
    .endm

    .text
    .even
    .globl dk_sampler_interrupt
    .type dk_sampler_interrupt, @function
dk_sampler_interrupt:
    lea     -16(%sp),%sp
    movem.l %d0-%d1/%a0-%a1,(%sp)
    movea.l dk_sampler_shared+RANDOM,%a0
    lea     1(%a0,%a0.l*4),%a0          /* r = 5 r + 1 */
    move.l  %a0,dk_sampler_shared+RANDOM
    move.l  %a0,%d0
    swap    %d0                         /* the high bits are the random ones */
    and.l   dk_sampler_shared+MASK,%d0
    add.l   dk_sampler_shared+BASE,%d0
    move.w  %d0,PMR
    move.l  dk_sampler_shared+BANK,%d0
    beq.s   5f
    movea.l %d0,%a0
    subq.l  #1,dk_sampler_shared+LEFT
    bne.s   6f
    clr.w   PCSR
6:  addq.l  #1,TAKEN(%a0)
    move.b  18(%sp),%d0                 /* the high byte of the interrupted SR: its low bits are the level */
    andi.l  #7,%d0
    beq.s   1f
    addq.l  #1,HANDLER(%a0)
1:  move.l  20(%sp),%d0                 /* the interrupted PC */
    move.l  %d0,%d1
    lsr.l   #8,%d1
    lsr.l   #3,%d1
    eor.l   %d0,%d1
    lsl.l   #2,%d1
    andi.l  #0x3ff8,%d1                 /* ((pc ^ pc >> 11) >> 1) % 2048, in slots of 8 bytes */
    lea     SLOTS(%a0,%d1.l),%a1
    probe
    probe
    probe
    probe   0
    addq.l  #1,DROPPED(%a0)
    bra.s   5f
2:  move.l  %d0,(%a1)
3:  addq.l  #1,4(%a1)
5:  movem.l (%sp),%d0-%d1/%a0-%a1
    lea     16(%sp),%sp
    rte
    .size dk_sampler_interrupt, . - dk_sampler_interrupt
