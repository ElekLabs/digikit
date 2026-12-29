/* The interrupt handler of PIT1, level 6. It saves the four registers that a C function may change, hands the interrupted address and
 * status register to `dk_sampler_sample` and returns. ColdFire exception frame at entry: u16 format and vector, u16 SR, u32 PC.
 * It takes no lock, calls no firmware and waits for nothing. Stack: 8 (frame) + 16 + 8 + 4 bytes and what the C function saves. */
    .text
    .even
    .globl dk_sampler_interrupt
dk_sampler_interrupt:
    lea     -16(%sp),%sp
    movem.l %d0-%d1/%a0-%a1,(%sp)
    clr.l   %d0
    move.w  18(%sp),%d0
    move.l  20(%sp),-(%sp)          /* the interrupted PC; SR is in d0 */
    move.l  %d0,-(%sp)
    jsr     dk_sampler_sample
    addq.l  #8,%sp
    movem.l (%sp),%d0-%d1/%a0-%a1
    lea     16(%sp),%sp
    rte
