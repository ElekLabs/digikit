| core/voice-pool: the three replace hooks in the block interrupt (vector 191, DT2 1.17; ports/fw/voice.toml). ColdFire, gas, mcpu=54418.
| Each saves the scratch registers the C code clobbers (d0, d1, a0, a1), calls pool.c and redoes the instructions it displaced.
    .text
    .even

| cf.voice.hook.note_on, in place of `movea.l -0x64(a6),a1; move.l 0x38(a1),d1`: d2 the track, a5 the trig's first note entry, -0x64(a6) the event.
    .globl voice_pool_on_hook
voice_pool_on_hook:
    lea     -16(%sp),%sp
    movem.l %d0-%d1/%a0-%a1,(%sp)
    move.l  -0x64(%a6),-(%sp)
    move.l  %a5,-(%sp)
    move.l  %d2,-(%sp)
    jsr     vp_note_on
    lea     12(%sp),%sp
    movem.l (%sp),%d0-%d1/%a0-%a1
    lea     16(%sp),%sp
    movea.l -0x64(%a6),%a1
    move.l  0x38(%a1),%d1
    jmp     vp_on_site+8

| cf.voice.hook.note_off, in place of `mvs.b 2(a5),d0; move.l d0,-(sp)`: a0 the event, d2 the track, a5 the note entry.
    .globl voice_pool_off_hook
voice_pool_off_hook:
    lea     -16(%sp),%sp
    movem.l %d0-%d1/%a0-%a1,(%sp)
    move.l  %a0,-(%sp)
    move.l  %a5,-(%sp)
    move.l  %d2,-(%sp)
    jsr     vp_note_off
    lea     12(%sp),%sp
    movem.l (%sp),%d0-%d1/%a0-%a1
    lea     16(%sp),%sp
    mvs.b   2(%a5),%d0
    move.l  %d0,-(%sp)
    jmp     vp_off_site+6

| cf.voice.hook.frame_end, in place of `move.w track_gates,d1`: the frame of the next block is built.
    .globl voice_pool_frame_hook
voice_pool_frame_hook:
    lea     -8(%sp),%sp
    movem.l %a0-%a1,(%sp)
    jsr     vp_frame
    movem.l (%sp),%a0-%a1
    lea     8(%sp),%sp
    move.w  vp_track_gates,%d1
    jmp     vp_frame_site+6
