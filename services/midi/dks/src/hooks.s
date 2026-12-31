| The leaves that the status table of the MIDI task points at (patches cf.midi.hook.cc_word, note_on_word and note_off_word). Entry as the handler's: return,
| message, size, flags; the C scratch registers only. They block nothing and take no lock. `midi_take` returns not 0 when a mapping or LEARN takes the message: then
| the firmware's handler does not see it. Else the leaf leaves by jmp, with nothing of this file on the stack while the handler runs.
    .text
    .balignw 4, 0x4e71

    .macro leaf name, stock
    .globl \name
\name:
    move.l  4(%sp),-(%sp)
    jsr     midi_take
    addq.l  #4,%sp
    tst.l   %d0
    bne.s   1f
    jmp     \stock
1:  rts
    .endm

    leaf    midi_cc_leaf, midi_cc_stock
    leaf    midi_note_on_leaf, midi_note_on_stock
    leaf    midi_note_off_leaf, midi_note_off_stock
