| core/input: the hook of the button decoder's swallow branch (ports/fw/input.toml, `cf.input.hook.key_release_dropped`; finding 220). The decoder runs in the panel UART interrupt (IPL 3). When
| a key that a stock view swallowed is released it clears the bit of its swallow map and queues no record; this hook queues one of ours, a record of the type 0x80, which the UI loop of core/platform
| hands to `key_dropped_take` (src/rs/src/seams.rs). The stub holds no decision: the slot, its fill and the full case are `key_dropped_post` of the Rust object (keys/src/dropped_releases.rs).
|
| At the site (the decoder's frame, the three instructions `move.l D3,D0; not.l D0; and.l D1,D0` displaced to the tail):
|   d0 = the flags word of the record that is not queued;  d4 = the bit index;  a2 = the key table of the channel, so the key code is *(a2 + d4*4), the value the decoder stores in a queued record;
|   a4 = the firmware's queue push `void f(Queue *, void *item)`;  0x38(sp) = the timer word of the decoder's records.
| Strict liveness (tools.coldfire.liveness, DT2 1.17, DN2 1.12, Syntakt 1.42, the same on all three) after the displaced instructions: only d7, a0 and the flags are dead; d0 is written by the
| displaced instructions. The Rust call may clobber d0, d1, a0, a1: d1 and a1 are live, so they are saved around it. d2-d7 and a2-a6 are the callee's to keep.
| The push is the decoder's own (the same queue, the same function): it raises SR to 0x2700, so the order on the one queue is exact.
| `input_queue_lit` is the literal of the UI loop's `pea <queue>`: the queue object the decoder pushes to.

    .text
    .balignw 4, 0x4e71

    .globl input_release_hook
input_release_hook:
    lea     -8(%sp),%sp
    movem.l %d1/%a1,(%sp)
    move.l  64(%sp),-(%sp)              | time: 0x38 + 8 (the saved d1 and a1) from the site's sp
    move.l  %d0,-(%sp)                  | flags
    move.l  (%a2,%d4.l*4),-(%sp)        | key code
    jsr     key_dropped_post
    lea     12(%sp),%sp
    tst.l   %d0
    beq.b   9f                          | every slot in use: counted lost, nothing queued
    move.l  %d0,-(%sp)                  | item: the record
    move.l  input_queue_lit,-(%sp)      | the queue
    jsr     (%a4)
    addq.l  #8,%sp
9:  movem.l (%sp),%d1/%a1
    lea     8(%sp),%sp
    jmp     input_release_tail
