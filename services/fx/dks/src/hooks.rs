//! The eight hooks of the effect pages, in assembler (ColdFire, GNU syntax). They were in the image (the point `core/fxpages`, RC4-2 moved them here); the code for the two devices was the same
//! with other numbers. Here the numbers are read when the hook runs, from `DKRT_FXP_TAB` (the service binds it from the generated device facts and `rows_info`, `image::bind`), so one
//! file serves both devices. Design: docs/design/digikit-registry.md ("Effect pages"), docs/findings/61-fx-pages.md.
//!
//! Each hook runs in place of the first whole instructions of its stock site (6 bytes, or 8 for two of them) and ends in the stock code behind them: the displaced
//! instructions are redone by the hook, and it leaves by `jmp` to an exit that the port file resolves (`dk_exit_<hook>_<n>`, an absolute address: `fx_x_*`; n = 0 is the
//! site plus its length, n >= 1 another place of the stock routine, the `exits` of the hook in `ports/fw/page.toml`). A routine that ends the hooked function leaves by
//! `jmp fx_ret_acc` (`dk_ret_`), and `fxp_acc` calls the stock accessor with `jsr fx_stock_acc` (`dk_stock_`). `jmp abs.l` leaves every register and flag (the code behind
//! `fxp_label` tests the flags of the compare). The aliases are the `[object.externs]` of module.toml; the stock page list of the FX view is `fx_stock` (`dk_fw_`).
//! Registers: the hook may clobber what `ports/fw/page.toml` lists for it.
//!
//! - `fxp_acc`: the page descriptor accessor `row = f(int page)`. A page number `first + k` (k below the effect slots) answers with row k of `DKRT_FXP_ROWS`; the number
//!   `first + slots` answers with the send row; every other number runs the stock code.
//! - `fxp_label`: the tab label of the FX view's page: an effect page pushes the name of its row and runs the tail of the label code.
//! - `fxp_graph`: the FX view skips the filter graph over the knobs 5 and 6 on page 15; the effect pages skip it too.
//! - `fxp_master`: the default draw of the master view: the stock page, then for an effect page the tab label (`fxp_label` names it). A stock page that falls through there is as it was.
//! - `fxp_sound`: the end of the sound loader counts the loads (`DKRT_FXP_NSOUND`).
//! - `fxp_load`, `fxp_init`: the kit's effect values (design section 9 of digikit-project.md). The values are not in any stock file: the loader (which runs on a kit in place: a project
//!   decode, Reload kit, the undo of a paste) only marks the kit it ran on (`DKRT_FXP_KITS`, bit `k`), and the next pass of fx gives the kit its saved values. The initialiser gives a
//!   new or cleared kit the defaults of the placed effects. The loader gives the same defaults to an array that is not one of the project's kits (Load Kit makes one and copies it in).
//! - `fxp_copy`, `fxp_assign`: a kit from a file has no send amounts, so each kit it is written into is marked (`DKRT_FXP_FILE_KITS`, bit `k`), and the next pass of fx gives it the
//!   start amounts. `fxp_copy` is the plain copy into an empty pattern's kit (LOAD TO ALL EMPTY PATTERNS), `fxp_assign` follows the copy in the stock assignment of a kit object to
//!   the live kit (Load Kit from the +Drive, the SysEx kit load; finding 244), while the copy's destination is still on the stack: a pattern change meanwhile changes nothing. A
//!   read of a kit file (the Load Kit list reads each row's) runs the loader but writes no kit.
//!
//! Table offsets (bytes): the words `image::bind_table` makes from the device facts and the blocks of `rows_info`, and the computed words from `ROWS_N`. The return of each hook is the
//! file's firmware words (`dk_exit_`).
#[cfg(target_arch = "m68k")]
use core::arch::global_asm;
#[cfg(target_arch = "m68k")]
use dkfw::view::ParameterPageViewVtable;
// the click entries of the effect knobs (`click.rs`): the key and turn handlers the parameter pages share
#[cfg(target_arch = "m68k")]
global_asm!(include_str!("hooks-click.s"));
#[cfg(target_arch = "m68k")]
global_asm!(
    r#"
    .equ ROW_SIZE, 0x2c         | the firmware's page descriptor row: name, title (char pointers), 9 codes

    .equ T_ARRAY_OFF, 56        | the offset of the Fx array in a kit object
    .equ T_FIRST, 20            | the page number of effect row 0
    .equ T_SLOTS, 24            | effect rows
    .equ T_VIDX, 80             | the array index of each value (bytes)
    .equ T_KIT_ARRAY0, 148      | the offset of the Fx array of kit 0 from the project's data block
    .equ T_KIT_STRIDE, 152      | the distance between two kit objects (0: the port has none)
    .equ T_PROJECT_PTR, 252     | the address of the firmware's pointer to the Project object
    .equ T_TRACKPAGE, 244       | the track FX page number
    .equ T_TAIL, 248            | byte offset of the last word of the array that stock moves with the storage record
    .equ T_ROWS_N, 256          | effect rows with values in the kit (8 values each)

    .text
    .balignw 4, 0x4e71

    .globl fxp_acc
fxp_acc:
    move.l  4(%sp),%d0
    sub.l   DKRT_FXP_TAB+T_FIRST,%d0
    move.l  DKRT_FXP_TAB+T_SLOTS,%d1
    addq.l  #1,%d1
    cmp.l   %d1,%d0
    bcc.s   1f                          | not one of our pages (also a number below the first)
    subq.l  #1,%d1
    cmp.l   %d1,%d0
    beq.s   2f                          | the send page
    moveq   #ROW_SIZE,%d1
    muls.l  %d1,%d0
    addi.l  #DKRT_FXP_ROWS,%d0
    jmp     fx_ret_acc
1:  move.l  4(%sp),%d0                  | the displaced instructions (the stock bound: the pages below the first)
    move.l  DKRT_FXP_TAB+T_FIRST,%d1
    subq.l  #1,%d1
    jmp     fx_x_acc
2:  move.l  DKRT_FXP_TAB+T_TRACKPAGE,-(%sp)  | the send page: the track FX page's name, title and level slot, from the stock accessor
    jsr     fx_stock_acc                | the stock accessor from its first instruction: called, so the stock `rts` returns here
    addq.l  #4,%sp
    movea.l %d0,%a0
    lea     DKRT_FXP_SEND_ROW,%a1
    move.l  (%a0),(%a1)                 | name
    move.l  4(%a0),4(%a1)               | title
    move.l  8+4*8(%a0),8+4*8(%a1)       | the level slot (the ninth code)
    move.l  %a1,%d0
    jmp     fx_ret_acc

    .globl fxp_sound
fxp_sound:
    addq.l  #1,DKRT_FXP_NSOUND               | D0 (the loader's result) is not touched
    movem.l (%sp),%d2-%d4/%a2-%a6       | the displaced instructions
    lea     0x20(%sp),%sp
    jmp     fx_x_sound

    .globl fxp_master
fxp_master:
    movea.l 4(%sp),%a0                  | the view
    movea.l (%a0),%a1
    movea.l {current_page}(%a1),%a1     | its "current page number" method
    move.l  %a0,-(%sp)
    jsr     (%a1)
    addq.l  #4,%sp
    sub.l   DKRT_FXP_TAB+T_FIRST,%d0
    cmp.l   DKRT_FXP_TAB+T_SLOTS,%d0
    bcc.s   1f                          | a stock page
    move.l  8(%sp),-(%sp)               | the canvas
    move.l  8(%sp),-(%sp)               | the view
    jsr     fx_draw_page                | the stock draw (it may write its argument slots, so they are pushed again)
    addq.l  #8,%sp
    move.l  8(%sp),-(%sp)
    move.l  8(%sp),-(%sp)
    jsr     fx_tab_label
    addq.l  #8,%sp
    rts
1:  jmp     fx_draw_page                | the displaced instruction

    .globl fxp_label
fxp_label:
    move.l  %d0,%d1
    sub.l   DKRT_FXP_TAB+T_FIRST,%d1
    cmp.l   DKRT_FXP_TAB+T_SLOTS,%d1
    bcc.s   1f
    moveq   #ROW_SIZE,%d0
    muls.l  %d0,%d1
    addi.l  #DKRT_FXP_ROWS,%d1
    movea.l %d1,%a0
    move.l  (%a0),-(%sp)                | the tab label, as the stock code pushes its string
    jmp     fx_x_label_tail
1:  movea.l #fx_stock,%a0               | the displaced instructions: the first page of the stock list (DEL; D0 is untouched)
    move.l  (%a0),%d1
    cmp.l   %d0,%d1
    jmp     fx_x_label                  | jmp abs.l keeps the flags of the compare for the stock `bne.b`

    .globl fxp_graph
fxp_graph:
    cmp.l   %d0,%d5                     | the stock compare: page 15
    beq.s   1f
    cmp.l   DKRT_FXP_TAB+T_FIRST,%d0
    bcs.s   2f
1:  jmp     fx_x_graph_skip             | no graph
2:  jmp     fx_x_graph

    .globl fxp_assign
fxp_assign:
    movea.l (%sp),%a1                   | the destination of the copy that just returned (the live kit object): its first argument, still on the stack
    adda.l  DKRT_FXP_TAB+T_ARRAY_OFF,%a1
    lea     DKRT_FXP_FILE_KITS,%a0
    bsr.w   fxp_mark
    movea.l (%a2),%a0                   | the displaced instructions
    clr.l   -(%sp)
    move.l  %a2,-(%sp)
    jmp     fx_x_assign

    .globl fxp_copy
fxp_copy:
    jsr     (%a0)                       | the displaced call: the copy of the loaded kit into the kit of an empty pattern
    move.l  %d2,%d1                     | the kit number
    lsr.l   #3,%d1
    lea     DKRT_FXP_FILE_KITS,%a1
    adda.l  %d1,%a1
    bset.b  %d2,(%a1)                   | after the copy: the pass that takes the bit writes over the copied words
    lea     0x14(%sp),%sp               | the displaced instruction
    jmp     fx_x_copy

    .globl fxp_load
fxp_load:
    move.l  0x98(%a0),%d0               | the displaced instruction (A0 = storage record, A1 = the array)
    move.l  DKRT_FXP_TAB+T_TAIL,%d1
    move.l  %d0,(0,%a1,%d1.l)
    move.l  %a1,DKRT_FXP_LAST_LOAD
    addq.l  #1,DKRT_FXP_NLOAD
    lea     DKRT_FXP_KITS,%a0           | the fx pass gives the kit its saved values
    bsr.w   fxp_mark
    bne.s   9f
    move.l  %a1,%a2                     | a kit that is not in the project (Load Kit makes one and copies it in): it gets the defaults of the placed effects
    bsr.w   fxp_fill
9:  jmp     fx_x_load

    .globl fxp_init
fxp_init:
    tst.l   %a2                         | the function was given no array: nothing to do
    beq.s   9f
    addq.l  #1,DKRT_FXP_NINIT
    bsr.w   fxp_fill
9:  movem.l (%sp),%d2/%a2-%a5          | the displaced instructions
    lea     0x20(%sp),%sp
    jmp     fx_x_init

    | The bit of the kit whose value array is at A1, k = (array - data - T_KIT_ARRAY0) / stride, into the set at A0. Z set: it is none of the project's kits (a scratch kit, or the
    | port has no kit geometry), and nothing is written. Clobbers D0, D1 and A0.
fxp_mark:
    move.l  DKRT_FXP_TAB+T_KIT_STRIDE,%d1
    beq.s   7f
    move.l  %a0,-(%sp)
    move.l  DKRT_FXP_TAB+T_PROJECT_PTR,%a0
    move.l  (%a0),%a0                   | the Project object
    move.l  %a1,%d0
    sub.l   0x10(%a0),%d0               | less the data block
    movea.l (%sp)+,%a0                  | the set (the flags stay)
    sub.l   DKRT_FXP_TAB+T_KIT_ARRAY0,%d0
    bcs.s   7f                          | an array below the first kit
    divu.l  %d1,%d0                     | d0 = the kit number
    cmpi.l  #129,%d0
    bcc.s   7f                          | not one of the 129 kits
    move.l  %d0,%d1
    lsr.l   #3,%d1
    andi.l  #7,%d0
    adda.l  %d1,%a0
    bset.b  %d0,(%a0)
    moveq   #1,%d0
    rts
7:  moveq   #0,%d0
    rts

    | The defaults of the placed effects into the array in A2. Clobbers D0, D1 and A0.
fxp_fill:
    lea     -20(%sp),%sp
    movem.l %d2-%d4/%a3-%a4,(%sp)
    lea     DKRT_FXP_IDS,%a0
    lea     DKRT_FXP_DEFS,%a3
    lea     DKRT_FXP_TAB+T_VIDX,%a4
    move.l  DKRT_FXP_TAB+T_ROWS_N,%d0
1:  mvz.w   (%a0)+,%d1                  | the effect in this row (0: none)
    bne.s   2f
    lea     16(%a3),%a3                 | no effect: the row stays 0
    lea     8(%a4),%a4
    bra.s   4f
2:  moveq   #8,%d4
3:  mvz.w   (%a3)+,%d2                  | the default
    mvz.b   (%a4)+,%d3                  | the array index of this value
    move.w  %d2,(0,%a2,%d3.l*2)
    subq.l  #1,%d4
    bne.s   3b
4:  subq.l  #1,%d0
    bne.s   1b
    movem.l (%sp),%d2-%d4/%a3-%a4
    lea     20(%sp),%sp
    rts

"#,
    current_page = const core::mem::offset_of!(ParameterPageViewVtable, current_page)
);
