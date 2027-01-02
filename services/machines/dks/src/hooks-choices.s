| machines.dks, the hook at the end of the frame builder's smoother (finding 04, "The smoother"), on every device: the choices of our machines go over its output
| and its state before the frame builder reads them (`dks_copy_choices`, `ChoiceWords`). Site (6 bytes): `move.l #<output>,d0`, the last value of the smoother, its
| saved registers restored and its frame of 0x1c bytes still on the stack, so its argument (the raw rows it read) is at 0x20(sp). d0, d1, a0 and a1 are free (a
| function's return). The aliases are the `[object.externs]` of module.toml: the output, the state and the machine types of the device (0: the input holds them).

    .text
    .balignw 4, 0x4e71

    .globl mf_choices
mf_choices:
    move.l  0x20(%sp),%d0
    pea     mf_sm_types
    pea     mf_sm_state
    pea     mf_sm_out
    move.l  %d0,-(%sp)
    jsr     dks_copy_choices
    lea     16(%sp),%sp
    move.l  #mf_sm_out,%d0          | the instruction of the site
    jmp     mf_x_choices
