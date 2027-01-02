#include "dsp/contract/call.inc"
#include "dsp/contract/dk_image_slots.inc"
#include "dsp/contract/dk_memory_port.inc"
#include "dsp-memory-dsp-dn2.inc"
// core/dsp-memory-port on the Digitone II 1.12: the boot-time cache window of the LP0 receive buffer, the port block and the entry of the
// interrupt that fills the DSP's memory. Unchanged from the private proof (core/dsp-lp0-proof, finding 95) except for the names: it runs at
// boot, before the stock cache enable, and puts one 4,352-byte window around the LP0 descriptor, driver state and receive buffer into the
// noncacheable range RR4 (selector 0x604). Keep the existing startup stack and DAG context: no replacement stack, no L or B reset. A refused or
// failed boot leaves _memory_boot_status at 0 or 2, which the page receiver reads as a dead link
// (services/samples/dks/dsp/page-receiver-dn2.s).
.SECTION/PM seg_pmco;
.GLOBAL _memory_boot_hook;
.GLOBAL _memory_page_entry;
.GLOBAL _memory_page_leave;
.GLOBAL _memory_arm;
.EXTERN _lp0_submit;
.EXTERN _dl_slots;
.EXTERN _memory_boot_back;
.EXTERN _memory_cache_range;
_memory_boot_hook:
    // Test PEYEN without a scratch register, then evaluate BTF in SISD.
    // BIT CLR retains BTF. Unexpected SIMD is refused before any save or call.
    BIT TST MODE1 0x200000;
    BIT CLR MODE1 0x200000;
    NOP; NOP;
    IF TF JUMP _memory_boot_refuse_simd;
    DM(_memory_boot_save + 0) = R0;
    DM(_memory_boot_save + 4) = R1;
    DM(_memory_boot_save + 8) = R2;
    DM(_memory_boot_save + 12) = R3;
    DM(_memory_boot_save + 16) = R4;
    DM(_memory_boot_save + 20) = R5;
    DM(_memory_boot_save + 24) = R6;
    DM(_memory_boot_save + 28) = R7;
    DM(_memory_boot_save + 32) = R8;
    DM(_memory_boot_save + 36) = R9;
    DM(_memory_boot_save + 40) = R10;
    DM(_memory_boot_save + 44) = R11;
    DM(_memory_boot_save + 48) = R12;
    DM(_memory_boot_save + 52) = R13;
    DM(_memory_boot_save + 56) = R14;
    DM(_memory_boot_save + 60) = R15;
    R0 = I0;
    DM(_memory_boot_save + 64) = R0;
    R0 = I1;
    DM(_memory_boot_save + 68) = R0;
    R0 = I2;
    DM(_memory_boot_save + 72) = R0;
    R0 = I3;
    DM(_memory_boot_save + 76) = R0;
    R0 = I4;
    DM(_memory_boot_save + 80) = R0;
    R0 = I5;
    DM(_memory_boot_save + 84) = R0;
    R0 = I6;
    DM(_memory_boot_save + 88) = R0;
    R0 = I7;
    DM(_memory_boot_save + 92) = R0;
    R0 = I8;
    DM(_memory_boot_save + 96) = R0;
    R0 = I9;
    DM(_memory_boot_save + 100) = R0;
    R0 = I10;
    DM(_memory_boot_save + 104) = R0;
    R0 = I11;
    DM(_memory_boot_save + 108) = R0;
    R0 = I12;
    DM(_memory_boot_save + 112) = R0;
    R0 = I13;
    DM(_memory_boot_save + 116) = R0;
    R0 = I14;
    DM(_memory_boot_save + 120) = R0;
    R0 = I15;
    DM(_memory_boot_save + 124) = R0;
    R0 = M0;
    DM(_memory_boot_save + 128) = R0;
    R0 = M1;
    DM(_memory_boot_save + 132) = R0;
    R0 = M2;
    DM(_memory_boot_save + 136) = R0;
    R0 = M3;
    DM(_memory_boot_save + 140) = R0;
    R0 = M4;
    DM(_memory_boot_save + 144) = R0;
    R0 = M5;
    DM(_memory_boot_save + 148) = R0;
    R0 = M6;
    DM(_memory_boot_save + 152) = R0;
    R0 = M7;
    DM(_memory_boot_save + 156) = R0;
    R0 = M8;
    DM(_memory_boot_save + 160) = R0;
    R0 = M9;
    DM(_memory_boot_save + 164) = R0;
    R0 = M10;
    DM(_memory_boot_save + 168) = R0;
    R0 = M11;
    DM(_memory_boot_save + 172) = R0;
    R0 = M12;
    DM(_memory_boot_save + 176) = R0;
    R0 = M13;
    DM(_memory_boot_save + 180) = R0;
    R0 = M14;
    DM(_memory_boot_save + 184) = R0;
    R0 = M15;
    DM(_memory_boot_save + 188) = R0;
    R0 = L0;
    DM(_memory_boot_save + 192) = R0;
    R0 = L1;
    DM(_memory_boot_save + 196) = R0;
    R0 = L2;
    DM(_memory_boot_save + 200) = R0;
    R0 = L3;
    DM(_memory_boot_save + 204) = R0;
    R0 = L4;
    DM(_memory_boot_save + 208) = R0;
    R0 = L5;
    DM(_memory_boot_save + 212) = R0;
    R0 = L6;
    DM(_memory_boot_save + 216) = R0;
    R0 = L7;
    DM(_memory_boot_save + 220) = R0;
    R0 = B0;
    DM(_memory_boot_save + 224) = R0;
    R0 = B1;
    DM(_memory_boot_save + 228) = R0;
    R0 = B2;
    DM(_memory_boot_save + 232) = R0;
    R0 = B3;
    DM(_memory_boot_save + 236) = R0;
    R0 = B4;
    DM(_memory_boot_save + 240) = R0;
    R0 = B5;
    DM(_memory_boot_save + 244) = R0;
    R0 = B6;
    DM(_memory_boot_save + 248) = R0;
    R0 = B7;
    DM(_memory_boot_save + 252) = R0;
    R0 = MR0F;
    DM(_memory_boot_save + 256) = R0;
    R0 = MR1F;
    DM(_memory_boot_save + 260) = R0;
    R0 = MR2F;
    DM(_memory_boot_save + 264) = R0;
    R0 = MR0B;
    DM(_memory_boot_save + 268) = R0;
    R0 = MR1B;
    DM(_memory_boot_save + 272) = R0;
    R0 = MR2B;
    DM(_memory_boot_save + 276) = R0;
    R0 = MODE1;
    DM(_memory_boot_save + 280) = R0;
    R0 = LCNTR;
    DM(_memory_boot_save + 284) = R0;
    R0 = STKYX;
    DM(_memory_boot_save + 288) = R0;
    BIT CLR MODE1 0x200000;
    NOP; NOP;
    // Compute all DMA pointers exactly once, even on a refused boot context.
    R0 = _memory_dma_storage;
    R1 = 63; R0 = R0 + R1; R1 = -64; R0 = R0 AND R1;
    DM(_memory_dma_base) = R0;
    DM(_memory_descriptor) = R0;
    R1 = 64; R1 = R0 + R1; DM(_memory_link_state) = R1;
    R1 = 192; R1 = R0 + R1; DM(_memory_buffer) = R1;
    R1 = 4352; R1 = R0 + R1; DM(_memory_dma_limit) = R1;
    R0 = L4; R0 = PASS R0; IF NE JUMP _memory_boot_context_error;
    R0 = L5; R0 = PASS R0; IF NE JUMP _memory_boot_context_error;
    R0 = M5; R0 = PASS R0; IF NE JUMP _memory_boot_context_error;
    R0 = M6; R1 = 1; COMP(R0, R1); IF NE JUMP _memory_boot_context_error;
    R0 = M7; R1 = -1; COMP(R0, R1); IF NE JUMP _memory_boot_context_error;
    R0 = M14; R1 = 1; COMP(R0, R1); IF NE JUMP _memory_boot_context_error;
    R4 = DM(_memory_dma_base);
    R8 = DM(_memory_dma_limit); R8 = R8 - 1;
    R12 = 0x604;
    R0 = 1; DM(I7, M7) = R0;
    DK_CALL(_memory_cache_range, _memory_boot_after_range);
    MODIFY(I7, 1) (NW);
    DM(_memory_boot_error) = R0;
    R0 = PASS R0; IF NE JUMP _memory_boot_failed;
    R0 = 1; DM(_memory_boot_status) = R0;
    JUMP _memory_boot_restore;
_memory_boot_context_error:
    R0 = 0x100; JUMP _memory_boot_record_error;
_memory_boot_record_error:
    DM(_memory_boot_error) = R0;
_memory_boot_failed:
    R0 = 2; DM(_memory_boot_status) = R0;
_memory_boot_restore:
    R0 = DM(_memory_boot_save + 128);
    M0 = R0;
    R0 = DM(_memory_boot_save + 132);
    M1 = R0;
    R0 = DM(_memory_boot_save + 136);
    M2 = R0;
    R0 = DM(_memory_boot_save + 140);
    M3 = R0;
    R0 = DM(_memory_boot_save + 144);
    M4 = R0;
    R0 = DM(_memory_boot_save + 148);
    M5 = R0;
    R0 = DM(_memory_boot_save + 152);
    M6 = R0;
    R0 = DM(_memory_boot_save + 156);
    M7 = R0;
    R0 = DM(_memory_boot_save + 160);
    M8 = R0;
    R0 = DM(_memory_boot_save + 164);
    M9 = R0;
    R0 = DM(_memory_boot_save + 168);
    M10 = R0;
    R0 = DM(_memory_boot_save + 172);
    M11 = R0;
    R0 = DM(_memory_boot_save + 176);
    M12 = R0;
    R0 = DM(_memory_boot_save + 180);
    M13 = R0;
    R0 = DM(_memory_boot_save + 184);
    M14 = R0;
    R0 = DM(_memory_boot_save + 188);
    M15 = R0;
    R0 = DM(_memory_boot_save + 192);
    L0 = R0;
    R0 = DM(_memory_boot_save + 196);
    L1 = R0;
    R0 = DM(_memory_boot_save + 200);
    L2 = R0;
    R0 = DM(_memory_boot_save + 204);
    L3 = R0;
    R0 = DM(_memory_boot_save + 208);
    L4 = R0;
    R0 = DM(_memory_boot_save + 212);
    L5 = R0;
    R0 = DM(_memory_boot_save + 216);
    L6 = R0;
    R0 = DM(_memory_boot_save + 220);
    L7 = R0;
    R0 = DM(_memory_boot_save + 224);
    B0 = R0;
    R0 = DM(_memory_boot_save + 228);
    B1 = R0;
    R0 = DM(_memory_boot_save + 232);
    B2 = R0;
    R0 = DM(_memory_boot_save + 236);
    B3 = R0;
    R0 = DM(_memory_boot_save + 240);
    B4 = R0;
    R0 = DM(_memory_boot_save + 244);
    B5 = R0;
    R0 = DM(_memory_boot_save + 248);
    B6 = R0;
    R0 = DM(_memory_boot_save + 252);
    B7 = R0;
    R0 = DM(_memory_boot_save + 256);
    MR0F = R0;
    R0 = DM(_memory_boot_save + 260);
    MR1F = R0;
    R0 = DM(_memory_boot_save + 264);
    MR2F = R0;
    R0 = DM(_memory_boot_save + 268);
    MR0B = R0;
    R0 = DM(_memory_boot_save + 272);
    MR1B = R0;
    R0 = DM(_memory_boot_save + 276);
    MR2B = R0;
    R0 = DM(_memory_boot_save + 288);
    STKYX = R0;
    R0 = DM(_memory_boot_save + 284);
    LCNTR = R0;
    R0 = DM(_memory_boot_save + 64);
    I0 = R0;
    R0 = DM(_memory_boot_save + 68);
    I1 = R0;
    R0 = DM(_memory_boot_save + 72);
    I2 = R0;
    R0 = DM(_memory_boot_save + 76);
    I3 = R0;
    R0 = DM(_memory_boot_save + 80);
    I4 = R0;
    R0 = DM(_memory_boot_save + 84);
    I5 = R0;
    R0 = DM(_memory_boot_save + 96);
    I8 = R0;
    R0 = DM(_memory_boot_save + 100);
    I9 = R0;
    R0 = DM(_memory_boot_save + 104);
    I10 = R0;
    R0 = DM(_memory_boot_save + 108);
    I11 = R0;
    R0 = DM(_memory_boot_save + 112);
    I12 = R0;
    R0 = DM(_memory_boot_save + 116);
    I13 = R0;
    R0 = DM(_memory_boot_save + 120);
    I14 = R0;
    R0 = DM(_memory_boot_save + 124);
    I15 = R0;
    R0 = DM(_memory_boot_save + 88);
    I6 = R0;
    R0 = DM(_memory_boot_save + 92);
    I7 = R0;
    R0 = DM(_memory_boot_save + 280);
    MODE1 = R0;
    NOP; NOP;
    R0 = DM(_memory_boot_save + 0);
    R1 = DM(_memory_boot_save + 4);
    R2 = DM(_memory_boot_save + 8);
    R3 = DM(_memory_boot_save + 12);
    R4 = DM(_memory_boot_save + 16);
    R5 = DM(_memory_boot_save + 20);
    R6 = DM(_memory_boot_save + 24);
    R7 = DM(_memory_boot_save + 28);
    R8 = DM(_memory_boot_save + 32);
    R9 = DM(_memory_boot_save + 36);
    R10 = DM(_memory_boot_save + 40);
    R11 = DM(_memory_boot_save + 44);
    R12 = DM(_memory_boot_save + 48);
    R13 = DM(_memory_boot_save + 52);
    R14 = DM(_memory_boot_save + 56);
    R15 = DM(_memory_boot_save + 60);
    // Re-execute the displaced stock load before the stock OR/enable path.
    R2 = DM(0x3e000);
    JUMP _memory_boot_back;

_memory_boot_refuse_simd:
    // Keep status zero (unconfigured): the task hook denies all LP0 admission.
    // Restore the sole changed MODE1 bit and replay only the original stock load.
    BIT SET MODE1 0x200000;
    NOP; NOP;
    R2 = DM(0x3e000);
    JUMP _memory_boot_back;

// The callback the stock LP0 driver holds: this flashed entry, never code from the card. It jumps to the receiver in the slot `memory_page` of
// the slot block, which core/dsp-link fills when the samples service is up and zeroes before that code is freed. It runs with interrupts
// off from the read of the slot until _memory_page_leave, so the block handler, which writes the slot, cannot come in between: once the zero is
// acknowledged nothing is in the old code and nothing enters it.
//
// Registers of _memory_page_entry (called by the driver, in the interrupt):
//   in      R4 context, R8 event (4: a receive is complete), R12 address of the buffer; I6, I7 the C stack; M5 = 0, M6 = 1, M7 = -1,
//           M14 = 1 (the driver's C environment)
//   kept    everything that the C convention keeps (R3 is saved here); MODE1 and M13 are as on entry at the return
//   a receiver in the slot is entered with R4, R8 and R12 as above, M13 = 0 and interrupts off; it saves R3 in slot 2 of its own
//   frame and ends in `JUMP _memory_page_leave`
//
// With no receiver in the slot the frame is dropped and counted in _memory_dropped. After a complete receive (event 4) on a port that is
// not dead the receive is submitted again, so that no order of the card's writes, and no card that leaves, stops the port: the sender
// sends a frame without an answer again (services/sound-memory), and one more interrupt needs one more whole frame, so this cannot
// loop. The driver also calls this for a port or DMA error, with the error bits as the event: then nothing is submitted, because a
// submit on a faulty port could raise it again without end. The port is left with no receive; the next receiver that starts submits one.
_memory_page_entry:
    R0 = MODE1;
    BIT CLR MODE1 0x1000;
    NOP; NOP;
    DM(_memory_entry_mode) = R0;
    R0 = M13;
    DM(_memory_entry_m13) = R0;
    M13 = 0;
    R0 = 0;
    DM(_memory_armed) = R0;
    R0 = DM(_dl_slots + DK_SLOT_MEMORY_PAGE);
    R0 = PASS R0;
    IF EQ JUMP _memory_page_drop;
    I12 = R0;
    NOP; NOP; NOP;
    JUMP (M13, I12);
_memory_page_drop:
    DK_ENTER(1);
    DK_SAVE(2, R3);
    BIT CLR MODE1 0x200000;               // one condition flag, whatever the interrupted code used
    NOP; NOP;
    R0 = DM(_memory_dropped);
    R0 = R0 + 1;
    DM(_memory_dropped) = R0;
    R0 = 4;
    COMP(R8, R0);
    IF NE JUMP _memory_page_leave;
    R0 = DM(_memory_status);
    R4 = 3;
    COMP(R0, R4);
    IF EQ JUMP _memory_page_leave;
    DK_CALL(_memory_arm, _memory_after_drop);
_memory_page_leave:
    DK_RETADDR;
    R0 = DM(_memory_entry_m13);
    M13 = R0;
    R0 = DM(_memory_entry_mode);
    MODE1 = R0;
    NOP; NOP;
    DK_LEAVE(R3, 2);

// _memory_arm: submit one receive of a frame (a tag word and 1,024 words) into the buffer of the port block. The one place that does
// it: the entry above after a dropped frame, and the receiver on the card when it opens the port and after each frame. The port must
// be open (_memory_handle and _memory_descriptor are set).
//   call    DK_CALL, with interrupts off, from the driver's callback or the block tail; M5 = 0, M6 = 1, M7 = -1, M13 = 0, M14 = 1
//   in      nothing
//   out     accepted: _memory_armed = 1, and _memory_status 0 becomes 1. Refused by the driver: _memory_error = 9, _memory_status = 3
//   clobbers what a C call may (R0, R1, R2, R4, R8, R12, I4, I12, M4); R3 is kept
_memory_arm:
    DK_ENTER(1);
    DK_SAVE(2, R3);
    // the descriptor, all seven words: the driver may have changed them
    I4 = DM(_memory_descriptor);
    R0 = 0;
    DM(0, I4) = R0;
    R0 = DM(_memory_buffer);
    DM(1, I4) = R0;
    R0 = 0x00100000;
    DM(2, I4) = R0;
    R0 = 0x401;
    DM(3, I4) = R0;
    R0 = 4;
    DM(4, I4) = R0;
    R0 = 0;
    DM(5, I4) = R0;
    DM(6, I4) = R0;
    R4 = DM(_memory_handle);
    R8 = DM(_memory_descriptor);
    R12 = 1;
    DM(I7, M7) = R0;
    DK_CALL(_lp0_submit, _memory_after_submit);
    MODIFY(I7, 1) (NW);
    R0 = PASS R0;
    IF NE JUMP _memory_arm_refused;
    R0 = 1;
    DM(_memory_armed) = R0;
    // an armed port is at least "armed and idle": no frame can complete while the status still says "not armed"
    R0 = DM(_memory_status);
    R0 = PASS R0;
    IF NE JUMP _memory_arm_done;
    R0 = 1;
    DM(_memory_status) = R0;
    JUMP _memory_arm_done;
_memory_arm_refused:
    R0 = 9;
    DM(_memory_error) = R0;
    R0 = 3;
    DM(_memory_status) = R0;
_memory_arm_done:
    DK_RETADDR;
    NOP; NOP; NOP;
    DK_LEAVE(R3, 2);

.SECTION/DM seg_dmda;
.VAR _memory_entry_mode = 0;
.VAR _memory_entry_m13 = 0;
// The two buffers take room in memory and none in the image: the boot stream does not fill them. The save area is written before it is
// read; the page receiver zeroes the driver state before it opens the port.
.PKBSS _memory_boot_save, 292;
// One 4352-byte aligned DMA window: descriptor [0,28), state [64,192),
// RX [192,4292), rounded through 4352. 64 bytes allow all word placements.
.PKBSS _memory_dma_storage, 4416;
.GLOBAL _memory_dma_base; .VAR _memory_dma_base = 0;
.GLOBAL _memory_dma_limit; .VAR _memory_dma_limit = 0;
.GLOBAL _memory_boot_error; .VAR _memory_boot_error = 0;
// The port block (dsp/contract/dk_memory_port.inc): these words are consecutive and in this order, and new ones go at the end only. The
// first four state the block to a later card. The page receiver (of the samples service) writes the words from _memory_status to
// _memory_armed; _memory_base and _memory_page_count are the range as this core was built for it: the receiver has no range of its own.
// _memory_status: 0 not armed, 1 armed and idle, 2 armed after an error, 3 dead; also the callback's context word. _memory_error: 1, 2,
// 3, 8 set-up failures; 4, 5 a rejected page; 9 the rearm failed. _memory_error_count counts rejected pages, _memory_received accepted
// pages since boot, _memory_last_tag is the last accepted tag.
.GLOBAL _memory_port_block; .VAR _memory_port_block = DK_MEMORY_BLOCK_BYTES;
.GLOBAL _memory_version; .VAR _memory_version = DK_MEMORY_VERSION_NUMBER;
.GLOBAL _memory_buffer_bytes; .VAR _memory_buffer_bytes = DK_MEMORY_BUFFER_ROOM;
.GLOBAL _memory_buffers; .VAR _memory_buffers = DK_MEMORY_BUFFER_COUNT;
.GLOBAL _memory_descriptor; .VAR _memory_descriptor = 0;
.GLOBAL _memory_link_state; .VAR _memory_link_state = 0;
.GLOBAL _memory_buffer; .VAR _memory_buffer = 0;
.GLOBAL _memory_boot_status; .VAR _memory_boot_status = 0;
.GLOBAL _memory_status; .VAR _memory_status = 0;
.GLOBAL _memory_error; .VAR _memory_error = 0;
.GLOBAL _memory_error_count; .VAR _memory_error_count = 0;
.GLOBAL _memory_received; .VAR _memory_received = 0;
.GLOBAL _memory_last_tag; .VAR _memory_last_tag = 0xd0000000;
.GLOBAL _memory_handle; .VAR _memory_handle = 0;
.GLOBAL _memory_opened; .VAR _memory_opened = 0;
.GLOBAL _memory_armed; .VAR _memory_armed = 0;
.GLOBAL _memory_base; .VAR _memory_base = DSP_MEMORY_BASE_NW32;
.GLOBAL _memory_page_count; .VAR _memory_page_count = DSP_MEMORY_PAGES;
// DK_MEMORY_SPARE_WORDS words
.GLOBAL _memory_spare; .VAR _memory_spare = 0; .VAR = 0; .VAR = 0; .VAR = 0;
// Frames that completed with no receiver in the slot, since boot.
.GLOBAL _memory_dropped; .VAR _memory_dropped = 0;
