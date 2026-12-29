| machines.dks (the peer-audio file), the entries of the source view whose page count is set live: the knob's code (SourcePageView::vfunc_47) and the multi-track edit's code lookup
| (slot 28 of ParameterPageView). Each continues in the stock code through the tail the port file makes (`dk_tail_<hash of the hook>`) and leaves as `rts` through `jmp mf_ret_*`
| (the aliases are the `[object.externs]` of module.toml). At the entry 0(sp) = the return address, 4(sp) = the view; d0/d1/a0/a1 are free. `dks_native_code` and `dks_multi_code` are Rust
| (`native.rs`, `source_pages.rs`); -1 resumes the stock code. The first routine is the one of hooks-common.s, which this file does not include.

    .text
    .balignw 4, 0x4e71

| the knob's code: 8(sp) = the knob
    .globl mf_code_hook
mf_code_hook:
    move.l  8(%sp),-(%sp)
    move.l  8(%sp),-(%sp)
    jsr     dks_native_code
    addq.l  #8,%sp
    cmpi.l  #-1,%d0
    beq.s   1f
    jmp     mf_ret_code
1:  jmp     dk_tail_1e264a23

| the multi-track edit's code: 8(sp) = the track, 12(sp) = the code of the first track, 16(sp) = the knob
    .globl mf_multi_hook
mf_multi_hook:
    move.l  16(%sp),-(%sp)      /* knob */
    move.l  16(%sp),-(%sp)      /* the code of the first track (unused): each push moves the next argument to 16(sp) */
    move.l  16(%sp),-(%sp)      /* track */
    move.l  16(%sp),-(%sp)      /* view */
    jsr     dks_multi_code
    lea     16(%sp),%sp
    cmpi.l  #-1,%d0
    beq.s   1f
    jmp     mf_ret_multi
1:  jmp     dk_tail_03999f27
