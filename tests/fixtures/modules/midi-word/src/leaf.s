| The leaf the CC word points at: one instruction of its own, then a jump to the stock handler. It never blocks, calls or pushes, so none of its code is on the stack once the
| stock handler runs. The counter is read by the test through the absolute address in the first instruction.
    .text
    .balignw 4, 0x4e71

    .globl midi_word_leaf
midi_word_leaf:
    addq.l  #1,midi_word_count
    jmp     cf.midi.fn.cc_handler

    .section .bss
    .balign 4
    .globl midi_word_count
midi_word_count:
    .space 4
