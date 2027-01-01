| device-knobs.dks, the hooks where the firmware replaces a sound as a whole (ports/fw/project.toml, finding 258). The same code on every device that has the site.
| Each runs in place of the site's instructions, in a task, calls the service and leaves by `jmp` to its tail (`device_knobs_t_*`, `[object.externs]` of module.toml):
| the displaced instructions, then the rest of the stock code. The stock code keeps every register and the flags: strict liveness proves none of them dead at a call.
|
| The frame of `dkn_save` is 20 bytes: D0 at 0, D1 at 4, A0 at 8, A1 at 12, the condition codes at 16. The stack of the site is at 20.

    .text
    .balignw 4, 0x4e71

    .macro dkn_save
    lea     -20(%sp),%sp
    movem.l %d0/%d1/%a0/%a1,(%sp)
    move.w  %sr,%d0                     | the low byte is the condition codes (move from CCR is not in this ISA)
    move.l  %d0,16(%sp)
    .endm
    .macro dkn_restore
    move.l  16(%sp),%d0
    move.w  %d0,%ccr
    movem.l (%sp),%d0/%d1/%a0/%a1
    lea     20(%sp),%sp
    .endm

| The site is the notify call of a Sound object, which lies at the top of the stack.
    .macro dkn_sound name, tail
    .globl  \name
\name:
    dkn_save
    move.l  20(%sp),-(%sp)
    jsr     dkn_sound_written
    addq.l  #4,%sp
    dkn_restore
    jmp     \tail
    .endm

| The site is the copy or the clear of a kit; D0 is the kit record that it writes.
    .macro dkn_kit name, tail
    .globl  \name
\name:
    dkn_save
    move.l  (%sp),-(%sp)
    jsr     dkn_kit_written
    addq.l  #4,%sp
    dkn_restore
    jmp     \tail
    .endm

    dkn_sound dkn_sound_load, device_knobs_t_sound_load
    dkn_sound dkn_sound_paste, device_knobs_t_sound_paste
    dkn_sound dkn_sound_clear, device_knobs_t_sound_clear
    dkn_sound dkn_sound_undo, device_knobs_t_sound_undo

    dkn_kit dkn_kit_assigned, device_knobs_t_kit_assigned
    dkn_kit dkn_kit_filled, device_knobs_t_kit_filled
    dkn_kit dkn_kit_cleared, device_knobs_t_kit_cleared
    dkn_kit dkn_kit_pasted, device_knobs_t_kit_pasted

| The undo copy of a kit: D0 is the record, A0 the copy it gets, and the bytes of a kit are at the top of the stack.
    .globl  dkn_kit_restored
dkn_kit_restored:
    dkn_save
    move.l  20(%sp),-(%sp)              | the bytes
    move.l  12(%sp),-(%sp)              | A0
    move.l  8(%sp),-(%sp)               | D0
    jsr     dkn_kit_copied
    lea     12(%sp),%sp
    dkn_restore
    jmp     device_knobs_t_kit_restored
