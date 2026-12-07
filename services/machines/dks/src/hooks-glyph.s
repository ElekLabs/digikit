| machines.dks, parameter glyphs: the hook on the knob call of the stock cell paint (docs/findings/189). The cell paint pushes the seven arguments of `ParameterSet` slot 24
| `(code, value, fd, value2, bitmap, x, y+7)` and then `this`, loads the slot and calls it: `move.l <this>,-(sp); movea.l (0x60,a0),a0; jsr (a0)` (8 bytes; the site is the first 6, the length of the runtime's jump). The hook
| pushes `this` itself, asks `dks_glyph_draw(code, value, bitmap, x, y+7)` whether the parameter has a glyph and, if it does, leaves the call out; otherwise it makes the stock call itself.
| The site is the first six bytes (the push and the load), the length of the runtime's jump; the exit is the `jsr (a0)` after them, which calls what the hook left in a0: the stock knob routine or a routine that returns at once. The call's end pops the eight words. a0 is the vtable and survives the C call. The text and the highlight that follow are stock.
|
| The stock paint keeps `this` in a4, the multi-source page's own paint in a5. Both leave through the end of their site.

    .text
    .balignw 4, 0x4e71

    .macro MFG_HOOK name, this, exit
    .globl \name
\name:
    move.l  \this,-(%sp)                | the displaced push of this
    move.l  %a0,-(%sp)                  | the vtable
    | at this point: a0 0, this 4, code 8, value 12, fd 16, value2 20, bitmap 24, x 28, y+7 32 (the cell paint pushed y+7 first and the code last; each push below moves everything 4 further)
    move.l  32(%sp),-(%sp)              | y + 7
    move.l  32(%sp),-(%sp)              | x
    move.l  32(%sp),-(%sp)              | the bitmap
    move.l  24(%sp),-(%sp)              | the value
    move.l  24(%sp),-(%sp)              | the code
    jsr     dks_glyph_draw
    lea     20(%sp),%sp
    move.l  (%sp)+,%a0
    tst.l   %d0
    bne.s   8f
    movea.l 0x60(%a0),%a0               | the stock knob: the site is the first 6 bytes (`move.l this,-(sp); movea.l (0x60,a0),a0`), so the exit runs the `jsr (a0)` that follows
    jmp     \exit
8:  lea     mf_glyph_nop(%pc),%a0       | a drawn glyph: that `jsr (a0)` goes to a routine that returns at once
    jmp     \exit
    .endm

    .globl mf_glyph_nop
mf_glyph_nop:
    rts

    MFG_HOOK mf_glyph_a4, %a4, mf_x_gl_a4
    MFG_HOOK mf_glyph_a5, %a5, mf_x_gl_a5
