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

| cf.voice.hook.seq_gate, in place of `cmpa.l (a1,d2.l*4),a5; blt.w skip`: a5 the event's priority, a1 the per-track priority table, d2 the
| track, a0 the event. An event below the priority of the note that holds the track (a sequencer trig under a held live note) goes on when
| vp_seq_under says so (a pool track), else it is dropped as stock drops it.
    .globl voice_pool_gate_hook
voice_pool_gate_hook:
    cmpa.l  (%a1,%d2.l*4),%a5
    bge.s   1f
    lea     -16(%sp),%sp
    movem.l %d0-%d1/%a0-%a1,(%sp)
    move.l  %a0,-(%sp)
    move.l  %d2,-(%sp)
    jsr     vp_seq_under
    addq.l  #8,%sp
    tst.l   %d0
    movem.l (%sp),%d0-%d1/%a0-%a1
    lea     16(%sp),%sp
    bne.s   1f
    jmp     vp_gate_skip
1:
    jmp     vp_gate_site+8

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

| cf.voice.hook.rec_len, a retarget of the live recorder's `jsr len_set_all` (track object, step, length on the stack) in FUN_40046cbc(project,
| track, note, duration): calls vp_rec_len(track object, step, length, note, project), the note and project from the recorder's frame (a6).
    .globl vp_rec_len_shim
vp_rec_len_shim:
    move.l  8(%a6),-(%sp)
    move.l  0x10(%a6),-(%sp)
    move.l  20(%sp),-(%sp)
    move.l  20(%sp),-(%sp)
    move.l  20(%sp),-(%sp)
    jsr     vp_rec_len
    lea     20(%sp),%sp
    rts

| cf.voice.hook.reset_notes, in place of `pea (-1).w; move.l d2,-(sp)` in the trig reset (a2 the track object, d2 the step): the step's list is cut to
| four entries (vp_reset_notes, guard.c) before the reset sets NOT2..NOT4 to none.
    .globl voice_pool_reset_hook
voice_pool_reset_hook:
    lea     -16(%sp),%sp
    movem.l %d0-%d1/%a0-%a1,(%sp)
    move.l  %d2,-(%sp)
    move.l  %a2,-(%sp)
    jsr     vp_reset_notes
    addq.l  #8,%sp
    movem.l (%sp),%d0-%d1/%a0-%a1
    lea     16(%sp),%sp
    move.l  #-1,-(%sp)
    move.l  %d2,-(%sp)
    jmp     vp_reset_site+6

| cf.voice.hook.not_resize and note_add_resize, retargets of the NOTn setters' `jsr vec_resize` (vector, n, fill on the stack; a2 the track
| object at both sites): calls vp_not_resize(vector, n, fill, track).
    .globl vp_not_resize_shim
vp_not_resize_shim:
    move.l  %a2,-(%sp)
    move.l  16(%sp),-(%sp)
    move.l  16(%sp),-(%sp)
    move.l  16(%sp),-(%sp)
    jsr     vp_not_resize
    lea     16(%sp),%sp
    rts

| cf.voice.hook.rec_pass_clear, in place of `move.l d0,-(sp); move.l d2,-(sp); move.l a3,-(sp); jsr (a4)` in the sequencer's step callback: the trig
| clear of step d2 for track d3, whose live-recorded note is held over it. A pool track (VOICES above 1) keeps its trigs: a note held under
| later chords leaves them (a VOICES 1 track clears them, stock). The caller pops the three pushes.
    .globl voice_pool_pass_clear_hook
voice_pool_pass_clear_hook:
    move.l  %d0,-(%sp)
    move.l  %d2,-(%sp)
    move.l  %a3,-(%sp)
    moveq   #16,%d1
    cmp.l   %d1,%d3
    bcc.s   1f
    lea     vp_voices,%a0
    move.b  (%a0,%d3.l),%d1
    cmpi.b  #1,%d1
    bhi.s   2f
1:
    jsr     (%a4)
2:
    jmp     vp_pass_clear_site+8
