| fx.dks, the click hooks of the effect knobs: the entries of the shared parameter page's key and turn handlers (`ParameterPageView` slots 2 and 17, which the effect pages
| inherit; ports/fw/page.toml `cf.page.hook.param_key` and `param_turn`). Both see the keys and turns of every page that shares the handlers, never consume one, and continue in the
| stock code through the exit the port file resolves (`fx_x_key`, `fx_x_turn`: the `[object.externs]` of module.toml). At the entry 0(sp) = the return address, 4(sp) = the view,
| 8(sp) = the event. `dks_fx_key` and `dks_fx_turn` are Rust (`click.rs`).

    .text
    .balignw 4, 0x4e71

    .globl fx_key_hook
fx_key_hook:
    move.l  8(%sp),-(%sp)       /* event */
    move.l  8(%sp),-(%sp)       /* view: 4(sp) at the entry, 8 after one push */
    jsr     dks_fx_key
    addq.l  #8,%sp
    jmp     fx_x_key

    .globl fx_turn_hook
fx_turn_hook:
    move.l  8(%sp),-(%sp)
    move.l  8(%sp),-(%sp)
    jsr     dks_fx_turn
    addq.l  #8,%sp
    jmp     fx_x_turn
