| machines.dks, the page click hooks: the machine page's key and turn entries (SourcePageView / MultiSourcePageView, vfunc_2 and vfunc_17; on the Syntakt the thunk of the SourcePageView
| slot 2 and the shared handler of MachineParameterPageView). The same code on every device and in both service files (the peer-audio file takes only these two), so no routine names
| firmware bytes; each continues in the stock code through the tail the port file makes (`dk_tail_<hash of the hook>`). At the entry 0(sp) = the return address, 4(sp) = the view,
| 8(sp) = the event. `dks_page_key` and `dks_page_turn` are Rust (`fw.rs`).

    .text
    .balignw 4, 0x4e71

    .globl mf_key_hook
mf_key_hook:
    move.l  8(%sp),-(%sp)       /* event */
    move.l  8(%sp),-(%sp)       /* view: 4(sp) at the entry, 8 after one push */
    jsr     dks_page_key
    addq.l  #8,%sp
    jmp     dk_tail_6113bd45

    .globl mf_turn_hook
mf_turn_hook:
    move.l  8(%sp),-(%sp)
    move.l  8(%sp),-(%sp)
    jsr     dks_page_turn
    addq.l  #8,%sp
    tst.b   %d0
    beq.s   1f
    moveq   #1,%d0                      /* the native dispatcher consumes a nonzero D0b */
    jmp     mf_ret_turn
1:  jmp     dk_tail_d46e3075
