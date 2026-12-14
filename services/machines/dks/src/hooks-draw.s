| machines.dks, the machine page's draw entry (SourcePageView, MultiSourcePageView and, on the Syntakt, the shared MachineParameterPageView::vfunc_4; the peer-audio file takes it too). It continues in the
| stock code through the tail the port file makes (`dk_tail_<hash of the hook>`), calls the stock draw from its first instruction (`mf_stock_draw`) for an overlay page and leaves as `rts` through
| `jmp mf_ret_draw` (the aliases are the `[object.externs]` of module.toml). At the entry 0(sp) = the return address, 4(sp) = the view, 8(sp) = the canvas; d0/d1/a0/a1 are free.
| `dks_native_draw` and `dks_native_overlay` are Rust (`native.rs`): 0 resumes the stock draw, 1 the page is drawn, 2 asks for the stock draw first and the overlay after it.

    .text
    .balignw 4, 0x4e71

    .globl mf_draw_hook
mf_draw_hook:
    move.l  8(%sp),-(%sp)
    move.l  8(%sp),-(%sp)
    jsr     dks_native_draw
    addq.l  #8,%sp
    tst.l   %d0
    beq.s   1f
    cmpi.l  #2,%d0
    beq.s   2f
    jmp     mf_ret_draw
1:  jmp     dk_tail_04bb3ae8
2:  move.l  8(%sp),-(%sp)               | original stack: return, view, canvas; each callee sees return, view, canvas
    move.l  8(%sp),-(%sp)
    jsr     mf_stock_draw               | the stock function from its first instruction: called, so the stock `rts` returns here
    addq.l  #8,%sp
    move.l  8(%sp),-(%sp)
    move.l  8(%sp),-(%sp)
    jsr     dks_native_overlay
    addq.l  #8,%sp
    jmp     mf_ret_draw
