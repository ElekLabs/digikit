| The leaf the CC word of the MIDI task's status table points at (patch cf.midi.hook.cc_word). Entry as the handler's: return, message, size, flags; the C scratch
| registers only. It blocks nothing and takes no lock. `midi_cc_take` returns not 0 when a mapping set a knob: then the firmware's handler does not see the message.
| Else it leaves by jmp, with nothing of this file on the stack while the handler runs.
    .text
    .balignw 4, 0x4e71

    .globl midi_cc_leaf
midi_cc_leaf:
    move.l  4(%sp),-(%sp)
    jsr     midi_cc_take
    addq.l  #4,%sp
    tst.l   %d0
    bne.s   1f
    jmp     midi_cc_stock
1:  rts
