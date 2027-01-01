// core/dsp-link: the DSP end of the code channel (docs/findings/31-dsp-link.md; plan: docs/plans/digikit-runtime.md, Phase 5).
//
// The ColdFire writes a chunk into the tail of its per-block frame (the data halves of the last frame entries, which no
// stock code reads, finding 23 S4b). This routine runs once per block at the very end of the block handler, reads the chunk
// from the receive ring that handler worked on, checks it and copies the payload into a reserved area of free L2 (_dl_area).
// After the last chunk it invalidates the instruction caches, so that code written to the area can run. It reports progress
// in an acknowledgement in the record the DSP sends back to the ColdFire.
//
// What we write into that record (dk_reply.inc, [dsp.reply] of sdk/decl, docs/findings/257): the firmware reads or sends to USB every byte of it but
// two. In every block the tail writes only one of the two, the block count and the guards' fault count (byte +0x1a as the ColdFire counts, the second
// here); the other, who runs now (+0x1b, the first here), is the services'. Everything else is written only while asked: a byte of a slot row is audio that goes to USB, so a row takes our words, in the least
// significant byte of some samples, for a page of the stats window while stats are on, for the fault table in the reply of a block whose frame tail
// starts with DK_REPLY_ASK, and for the acknowledgement while a transfer is active. Header word 2, the playhead, is touched only while a track is
// selected; otherwise it is stock's.
//
// Where it runs. The hook replaces `DM(<ring toggle>) = R1`, the second last instruction of the block handler's common tail
// (every command path ends there). At that point the handler has built the whole record (the engine clears and refills the
// record each block, so an acknowledgement written earlier would be erased) and is about to store the record's first word:
//   in    I4 = the record pointer (live), R1 = the ring toggle value (live), R2 = the record's first word (live),
//         I6 = the handler's frame: DM(I6 - 3) is the pointer to the receive ring in use, DM(I6 - 2) the record pointer.
//   free  R10, R11, R13, R14, R15, I2, I3, I5: the epilogue reloads them from the frame right after (checked in the stock code for the stats fold, which uses R11 and I2:
//         `R11 = DM(I6 - 21)` and `I2 = DM(I6 - 17)` follow the site at DT2 1.17 0x1c75cd and 0x1c75c5, DN2 1.12 0x1c9e6b and 0x1c9e63; the instruction after the site is
//         `DM(I4, M5) = R2`, so R2 is the live record word the fold reads and I4 the record pointer).
//   saved here  R0, R3, R4, R5, R6, and M5, M6, L2, L3 (set to 0, 1, 0, 0 for the routine and put back at the exit: the
//         firmware restores these per DSP context, so their values here are the context's, not constants, finding 45).
//         Not touched: R1, R2, I4, I6, I7, I12, the other M registers. No DO loop is open at the site of a hook that itself
//         runs two (the epilogue's own).
// The displaced instruction runs in the patchkit tail after the final jump.
//
// Wire format of a chunk (little-endian words of the ring; the ColdFire writes the halves, low half first):
//   w0  bits 0-15 DL_MAGIC, bits 16-29 idx (chunk number, 0 for the first of a transfer), bits 30-31 win (the window)
//   w1  bits 0-16 off (destination, in words from the start of the window), bits 17-24 n (payload words),
//       bit 25 LAST, bit 26 END (stop acknowledging), bits 27-31 xid (transfer id, 1..31)
// Windows: 0 is the slot block `_dl_slots` (words 0 to 15, DK_SLOTS of sdk/dsp/contract/dk_stub.inc) followed by _dl_area (DL_AREA_WORDS - DK_SLOTS words, from word 16; a chunk that starts in the slots must end there; the window is DL_AREA_WORDS long); 1 is the first row registry (_dl_win1_base, 24 * _dl_win1_rows words: a row is 24 words), which the digikit
// runtime fills one word per transfer so that the render scan never sees a half-written row; 2 is the second row registry (_dl_win2_base, 24 *
// _dl_win2_rows words, all rows of the registry, free rows included), filled the same way (the pc word last). Windows 1 and 2 refuse every write
// when their registry is not in the image (the externs are 0). Window 3 is the control block (P8d, below): 4 words, `_dl_stctl`.
//   w2 ... w(n+1)  the payload
//   w(n+2)  check = s1 XOR s2 over w0 ... w(n+1), where s1 += w and s2 += s1 for each word w (both start at 0)
// A chunk is taken when xid and magic are right, idx equals the number of chunks taken so far (cum) and the check holds.
// idx 0 with a new xid starts a transfer. A chunk with an old idx (resent) or a later idx (one was lost) is ignored.
// A bad check is counted (nerr) and the chunk is dropped; the ColdFire resends from cum. A destination or size outside
// the area stops the transfer for good (status 3) until a new xid starts.
//
// Acknowledgement (the two `ack` words of the rows):
//   a0  bits 0-15 DL_ACK_MAGIC, bits 16-31 cum;   a1  bits 0-7 xid, bits 8-15 status, bits 16-31 nerr
// status: 0 running, 1 done (every chunk taken, last one flagged, caches invalidated), 3 destination out of range.
// It is written in every block while a transfer is active (xid != 0): the engine clears the rows each block.
//
// Playhead: header word 2 of the record (byte +0x08) is the stock sampler's play position on the Digitakt II, so the tail touches it only while a
// track is selected. It then carries the position of the voice of that track, packed as in sdk/dsp/contract/dk_playhead.inc (bit 31 active, bits 25
// to 28 the slot, bits 0 to 24 the frame) plus, in bits 29 and 30, the generation of the selection, also when no voice published. Window 3 word 3
// selects the track (bits 0 to 4: track + 1, 0 none) and carries the generation. From the record of the block that takes a new word on, the
// position is of the new selection. The engine does not clear the word, so the two blocks after a selection ends write 0, one into each ring. The
// voices store into `_dk_playhead` during the block; the tail copies it and clears it, so a value reaches the ColdFire in the block it was made.
// Diagnostics (dl_diag, findings 45, 48 and 77): the fault table, 32 words gathered in every block and put into the rows of the record, as the
// `diag` words of [dsp.reply], only in a block that asks for them.
//   0 DL_DG_MAGIC (low half 0xD1A6) and the word count 32 (high half)     1 blocks that ran this hook (the heartbeat)
//   2 blocks that reached core/dsp-voice's hook (its heartbeat)            3 M5     4 M6     5 M7     6 M13     7 M14     8 M15
//   9 I6     10 I7     11 B7     12 L7     13 MODE1  (registers as the firmware left them at the first voice of the block)
//   14 the voice site's `last`, the breadcrumb: stage | voice << 8 | machine type << 16 (stages: dsp-voice.s, _dv_crumb; the Digitone II wrapper writes only stage 4
//      (the routine is about to be called) and 5 (it returned), with the slot as the voice)
//   15 dispatches to registered machine types since the start (counted before the routine is called)
//   16 routines that returned (15 - 16 is 1 while a routine runs; a core stopped inside one leaves it at 1)
//   17 the guard's fault count (low 16 bits) | kind of the last fault << 16 (1 Inf or NaN, 2 over the level bound) | types it disabled << 24
//   18 type | voice << 16 of the last fault   19 to 22 the 8 parameter words of that call, in pairs (knob 2k | knob 2k + 1 << 16)
//   23 the machine type the guard disabled last (docs/findings/51)
//   24 the effect site's `last` (core/fx, fx.s _fx_mark): stage (4 the core is about to call the module, 5 it returned) | site << 8 (2 master route, 3 send route) |
//      the row's byte offset in the effect table << 16 (96 bytes a row)
//   25 the module step: the number the module stores into `_dk_step` (the import core/dyndsp exports). The sites (core/fx, core/dsp-voice) clear `_dk_step` right
//      before each call into a module; the block tail copies it into this block's record, after all module calls of the block, and clears it; a block in which the
//      last module stored nothing carries 0
//   26 module calls of the master route   27 module calls of the send route (core/fx)
//   28 effect faults (low 16 bits) | the row of the last fault (byte offset + 1) << 16   31 the row switched off last (byte offset + 1)
//   29 the address of this block's reply record   30 the address of the one before (the two rings)
// The words 2 to 23 are filled when core/dsp-voice is in the image, 24 and 26 to 28 and 31 when core/fx is; 0, 1, 29 and 30 always. The block tail copies what the
// sites keep in DM (`_dv_diag`, `_fx_diag`) and the static `_dk_step`.
// The block tail also stores the address of `_dk_step` into the sites' tables (_dv_rec, _fx_rec, word [2]). Words [0] and [1], the records a service file from
// before [dsp.reply] writes into, stay 0, so such a file writes nothing. The tail stores the addresses of the two `who` bytes (this record's, the one before's) for
// the service files of this layout.
// The ColdFire side is dl_diag(out, n) in dsp-link.c.
//
// The stats window (P8d, docs/plans/profiling.md 13.1). Window 3 holds four control words (the fourth is the playhead's track + 1: the header of this file), the first three written only by the runtime for the module that owns the
// span channel: word 0 stats on (bit 0), word 1 the clear generation (the window is zeroed whenever it differs from the last one seen), word 2 the block
// period in cycles (0: no overrun is counted). After each window 3 write the block tail sets `_dl_stptr`, the window's byte address while stats are on
// and 0 while they are off, and copies it into the word the dispatch code of each service tests: `_dv_diag` word 31 (the machines) and `_fx_diag` word 7 (the
// effects). With the word 0 the services' DK_SPAN_BEGIN/END (sdk/dsp/contract/dk_trace.inc) cost three instructions each and nothing else runs.
// The window `_dk_stats` has 100 words (sdk/include/dk/core/trace.h): a header of 4 words (blocks, largest stock block delta, overruns, the start of the span
// running: scratch), then 16 rows of 6 words (calls, cycles low, cycles high, largest call, largest block, the sum of the running block: scratch), and 4
// private words behind it (the spans' register save area). Rows 0 to 7 are the machine rows (the voices registry order, the last one takes the rest),
// rows 8 to 15 the effect rows. The services add the spans; this tail folds each block: it counts the block, keeps the largest stock block delta (the
// engine's own measure, in the record's first word, rotated by 16 bits: R2 here) and counts a delta of at least the period as an overrun, then closes the
// block of every row (the largest block, the sum back to 0).
// While stats are on and no transfer is being acknowledged, the tail also writes one page of the window per block into the stats words of the rows: a tag word (bits 0-15 DL_STATS_MAGIC, 16-23 the page, 24-31 the generation), then two window words. A page is taken every block (a
// transfer is being acknowledged, so that block's page is skipped and the ColdFire drops the sweep: dl_tick, core/runtime link::stats).

#define DL_MAGIC 0xD15C
#define DL_ACK_MAGIC 0xA5D1
#define DL_DG_MAGIC 0xD1A6
#define DL_SHL1C_CFG 0x3E000
#define DL_STATS_MAGIC 0x57A7
#define DL_STATS_WORDS 100
#define DL_STATS_PAGES 50
#define DL_STATS_ROWS 16
#define DL_STATS_CTL_WORDS 4

#include "dk_reply.inc"
#include "dk_image_slots.inc"

.SECTION/PM seg_pmco;
.GLOBAL _dl_hook;
.EXTERN _dl_back;
#ifdef DL_CHAIN_SLOT
.GLOBAL _dl_chain_ret;
#endif
.EXTERN _dl_area;
.EXTERN _dl_win1_base;
.EXTERN _dl_win1_rows;
.EXTERN _dl_win2_base;
.EXTERN _dl_win2_rows;
.EXTERN _dv_diag;
.EXTERN _dv_rec;
.EXTERN _fx_diag;
.EXTERN _fx_rec;

_dl_hook:
    DM(_dl_sv0) = R0;
    DM(_dl_sv3) = R3;
    DM(_dl_sv4) = R4;
    DM(_dl_sv5) = R5;
    DM(_dl_sv6) = R6;
    R0 = M5;
    DM(_dl_svm5) = R0;
    R0 = M6;
    DM(_dl_svm6) = R0;
    R0 = L2;
    DM(_dl_svl2) = R0;
    R0 = L3;
    DM(_dl_svl3) = R0;
    M5 = 0;
    M6 = 1;
    L2 = 0;
    L3 = 0;
    R0 = 0;                               // what this block was asked for
    DM(_dl_asked) = R0;
    DM(_dl_paged) = R0;
    R0 = DM(-3, I6);                      // the receive ring in use
    R3 = DL_TAIL_OFF;
    R0 = R3 + R0;
    I3 = R0;
    R10 = DM(I3, M6);                     // w0
    R3 = DK_REPLY_ASK;                    // no chunk: the ColdFire asks for the fault table in this block's reply
    COMP(R10, R3);
    IF NE JUMP _dl_chunk;
    R3 = 1;
    DM(_dl_asked) = R3;
    JUMP _dl_ack;
_dl_chunk:
    R3 = 0xffff;
    R4 = R10 AND R3;
    R3 = DL_MAGIC;
    COMP(R4, R3);
    IF NE JUMP _dl_ack;
    R13 = FEXT R10 BY 16:14;              // idx
    R14 = DM(I3, M6);                     // w1
    R4 = FEXT R14 BY 27:5;                // xid
    R4 = PASS R4;
    IF EQ JUMP _dl_ack;
    R3 = DM(_dl_xid);
    COMP(R4, R3);
    IF EQ JUMP _dl_same;
    // another transfer: only its first chunk (idx 0) starts it
    R5 = 0x4000000;
    R5 = R14 AND R5;                      // END of a transfer that is not the current one: nothing to do
    IF NE JUMP _dl_ack;
    R13 = PASS R13;
    IF NE JUMP _dl_ack;
    DM(_dl_xid) = R4;
    R3 = 0;
    DM(_dl_cum) = R3;
    DM(_dl_status) = R3;
    DM(_dl_nerr) = R3;
_dl_same:
    R5 = 0x4000000;
    R5 = R14 AND R5;
    IF EQ JUMP _dl_notend;
    R3 = 0;
    DM(_dl_xid) = R3;                     // END: stop acknowledging
    JUMP _dl_out;
_dl_notend:
    R3 = DM(_dl_status);
    R5 = 2;
    COMP(R3, R5);
    IF GE JUMP _dl_ack;                   // a stopped transfer stays stopped
    R3 = DM(_dl_cum);
    COMP(R13, R3);
    IF NE JUMP _dl_ack;                   // old (resent) or later (lost) chunk
    // n and off, and the limits
    R5 = FEXT R14 BY 17:8;                // n (zero extended)
    R6 = FEXT R14 BY 0:17;                // off
    R3 = DL_TAIL_WORDS - 3;
    COMP(R5, R3);
    IF GT JUMP _dl_range;
    R0 = FEXT R10 BY 30:2;                // the window
    R0 = PASS R0;
    IF NE JUMP _dl_win1;
    R3 = DK_SLOTS;                        // window 0, words 0 to 15: the slot block (a chunk must not cross word 16)
    COMP(R6, R3);
    IF LT JUMP _dl_w0slots;
    R3 = DL_AREA_WORDS;                   // window 0 from word 16: the area (word 16 is the first word of _dl_area)
    R4 = _dl_area;
    R0 = DK_SLOT_BYTES;
    R4 = R4 - R0;
    JUMP _dl_wdone;
_dl_w0slots:
    R4 = _dl_slots;
    JUMP _dl_wdone;
_dl_win1:
    R3 = 1;
    COMP(R0, R3);
    IF NE JUMP _dl_win2;
    R3 = _dl_win1_rows;                      // window 1: the rows (24 words each, the terminator row excluded)
    R4 = LSHIFT R3 BY 4;
    R3 = LSHIFT R3 BY 3;
    R3 = R3 + R4;                         // count * 24
    R4 = _dl_win1_base;
    JUMP _dl_wdone;
_dl_win2:
    R3 = 2;
    COMP(R0, R3);
    IF NE JUMP _dl_win3;
    R3 = _dl_win2_rows;                      // window 2: the rows (24 words each, the terminator row excluded)
    R4 = LSHIFT R3 BY 4;
    R3 = LSHIFT R3 BY 3;
    R3 = R3 + R4;                         // count * 24
    R4 = _dl_win2_base;
    JUMP _dl_wdone;
_dl_win3:
    R3 = 3;
    COMP(R0, R3);
    IF NE JUMP _dl_range;
    R3 = DL_STATS_CTL_WORDS;              // window 3: the stats control words
    R4 = _dl_stctl;
_dl_wdone:
    DM(_dl_wbase) = R4;
    R4 = R5 + R6;
    COMP(R4, R3);
    IF GT JUMP _dl_range;
    // the check over w0, w1 and the payload
    R3 = R10;                             // s1
    R4 = R10;                             // s2
    R3 = R14 + R3;
    R4 = R3 + R4;
    R5 = PASS R5;
    IF EQ JUMP _dl_sumdone;
    R15 = I3;                             // payload start
    LCNTR = R5, DO _dl_suml UNTIL LCE;
        R0 = DM(I3, M6);
        R3 = R0 + R3;
_dl_suml: R4 = R3 + R4;
    I3 = R15;
_dl_sumdone:
    R3 = R4 XOR R3;
    // I3 = payload start; the check word follows the payload
    R0 = LSHIFT R5 BY 2;                  // 4 n bytes
    R0 = R15 + R0;
    I2 = R0;
    R0 = DM(I2, M5);
    COMP(R0, R3);
    IF EQ JUMP _dl_good;
    R3 = DM(_dl_nerr);
    R3 = R3 + 1;
    DM(_dl_nerr) = R3;
    JUMP _dl_ack;
_dl_good:
    // copy the payload to the window base + 4 off
    R0 = LSHIFT R6 BY 2;
    R3 = DM(_dl_wbase);
    R0 = R3 + R0;
    I2 = R0;
    R5 = PASS R5;
    IF EQ JUMP _dl_copied;
    LCNTR = R5, DO _dl_copyl UNTIL LCE;
        R0 = DM(I3, M6);
_dl_copyl: DM(I2, M6) = R0;
_dl_copied:
    R0 = FEXT R10 BY 30:2;                // a write of window 3 sets the stats state
    R3 = 3;
    COMP(R0, R3);
    IF EQ JUMP _dl_stw;
_dl_cdone:
    R3 = DM(_dl_cum);
    R3 = R3 + 1;
    DM(_dl_cum) = R3;
    R5 = 0x2000000;
    R5 = R14 AND R5;                      // LAST
    IF EQ JUMP _dl_ack;
    // The code is in place. The copy went through the data cache (write allocate, write back), so first write the dirty lines back to
    // memory: a write-back invalidation of the DM and PM caches together, WB and INV set at the same time (sc58x-2158x-prm p. 8-11).
    // It stalls the core until it is done. Then drop what the instruction caches hold: FLUSH CACHE clears the instruction-conflict
    // cache (p. 4-50), the ICAINV bit of SHL1C_CFG invalidates the L1 instruction cache (p. 8-12, ch. 33). Invalidation and
    // write-back invalidation are not mixed (p. 8-11), and twelve 48-bit instructions follow every cache MMR write (p. 8-9).
    // The operation bits (ICAINV 6, DMCAINV 14, DMCAWB 15, PMCAINV 22, PMCAWB 23) are cleared from the value read: the stock start-up
    // writes the INV bits together with the enables (0x414141), and the manual does not say whether they clear themselves or read back
    // as 1. With C = the register without them, each operation is a write of C with its own bits set, and C is written between them
    // (a 0 to 1 change for an edge trigger, no stale bit for a level trigger). Correct for both.
    .NOCOMPRESS;
    FLUSH CACHE;
    R0 = DM(DL_SHL1C_CFG);
    R3 = 0xFF3F3FBF;
    R0 = R0 AND R3;                       // C
    R3 = 0xC0C000;                        // DMCAWB, DMCAINV, PMCAWB, PMCAINV
    R3 = R0 OR R3;
    DM(DL_SHL1C_CFG) = R3;                // write-back invalidation of the DM and PM caches
    NOP; NOP; NOP; NOP; NOP; NOP; NOP; NOP; NOP; NOP; NOP; NOP;
    DM(DL_SHL1C_CFG) = R0;                // C
    NOP; NOP; NOP; NOP; NOP; NOP; NOP; NOP; NOP; NOP; NOP; NOP;
    R3 = BSET R0 BY 6;                    // ICAINV
    DM(DL_SHL1C_CFG) = R3;
    LCNTR = 40, DO _dl_wait UNTIL LCE;    // the invalidation takes about 32 cycles; keep the bit set that long
        NOP;
_dl_wait: NOP;
    DM(DL_SHL1C_CFG) = R0;                // C
    NOP; NOP; NOP; NOP; NOP; NOP; NOP; NOP; NOP; NOP; NOP; NOP;
    .COMPRESS;
    R3 = 1;
    DM(_dl_status) = R3;
    JUMP _dl_ack;
_dl_range:
    R3 = 3;
    DM(_dl_status) = R3;
    JUMP _dl_ack;
// Window 3 was written: a new clear generation zeroes the window (and restarts the pages), then the window pointer is set (0 when stats are off) and
// copied into the words the services test. R10 and R14 (the chunk's words) stay.
_dl_stw:
    R0 = DM(_dl_stctl + 12);              // word 3: bits 0 to 4 the track whose playhead the voices publish, plus 1 (0: none); bits 29 and 30 the generation of that selection
    R3 = DM(_dk_playhead_wire);
    COMP(R0, R3);
    IF EQ JUMP _dl_stw0;                  // the same selection: the voices' word of this block stays
    DM(_dk_playhead_wire) = R0;
    R4 = 0x1f;
    R5 = R0 AND R4;
    DM(_dk_playhead_sel) = R5;            // the voices read the copy (sdk/dsp/contract/dk_playhead.inc), from the next block on
    R4 = 0x60000000;
    R5 = R0 AND R4;
    DM(_dk_playhead_gen) = R5;
    R5 = 0;
    DM(_dk_playhead) = R5;                // the voices of this block ran under the old selection: this record says "the new one, silent"
    DM(_dk_playhead_age) = R5;
_dl_stw0:
    R3 = DM(_dl_stctl + 4);
    R0 = DM(_dl_stgen);
    COMP(R3, R0);
    IF EQ JUMP _dl_stw1;
    DM(_dl_stgen) = R3;
    R0 = 0;
    DM(_dl_stpage) = R0;
    I3 = _dk_stats;
    LCNTR = 52, DO _dl_stclr UNTIL LCE;           // the window and its 4 private words (104 words)
        DM(I3, M6) = R0;
_dl_stclr: DM(I3, M6) = R0;
_dl_stw1:
    R3 = DM(_dl_stctl);
    R0 = 1;
    R3 = R3 AND R0;
    IF EQ JUMP _dl_stw2;
    R3 = _dk_stats;
_dl_stw2:
    DM(_dl_stptr) = R3;
    R4 = _dv_diag;                        // 0 when core/dsp-voice is not in the image
    R4 = PASS R4;
    IF EQ JUMP _dl_stw3;
    I3 = R4;
    DM(31, I3) = R3;
_dl_stw3:
    R4 = _fx_diag;                        // 0 when core/fx is not in the image
    R4 = PASS R4;
    IF EQ JUMP _dl_cdone;
    I3 = R4;
    DM(7, I3) = R3;
    JUMP _dl_cdone;
_dl_ack:
_dl_out:
    R0 = DM(_dl_stptr);                   // the stats window while stats are on, else 0
    R0 = PASS R0;
    IF EQ JUMP _dl_nost;
    // ---- stats: fold the block (R2 = the record's first word, the stock block delta rotated by 16 bits: not touched) ----
    I3 = R0;
    R3 = DM(0, I3);
    R3 = R3 + 1;
    DM(0, I3) = R3;                       // blocks
    R3 = LSHIFT R2 BY -16;                // the stock block delta: R2 rotated by 16 bits (the rotate-by-immediate form is not in the core's semantics)
    R4 = LSHIFT R2 BY 16;
    R3 = R3 OR R4;
    R4 = DM(1, I3);
    R4 = MAX(R3, R4);
    DM(1, I3) = R4;                       // the largest
    R4 = DM(_dl_stctl + 8);               // the period
    R4 = PASS R4;
    IF EQ JUMP _dl_stnov;
    COMP(R3, R4);
    IF LT JUMP _dl_stnov;
    R4 = DM(2, I3);
    R4 = R4 + 1;
    DM(2, I3) = R4;                       // overruns
_dl_stnov:
    MODIFY(I3, 4) (NW);                   // row 0 (the header is 4 words)
    R5 = 0;
    LCNTR = DL_STATS_ROWS, DO _dl_stfold UNTIL LCE;
        R3 = DM(5, I3);                   // the sum of the block
        R4 = DM(4, I3);
        R4 = MAX(R3, R4);
        DM(4, I3) = R4;                   // the largest block
        DM(5, I3) = R5;
_dl_stfold: MODIFY(I3, 6) (NW);              // the next row (6 words)
    R3 = DM(_dl_xid);
    R3 = PASS R3;
    IF NE JUMP _dl_stadv;                 // a transfer is acknowledged in these words: no page this block
    R5 = DM(_dl_stpage);
    R6 = LSHIFT R5 BY 3;                  // 8 bytes a page
    R0 = DM(_dl_stptr);
    R0 = R0 + R6;
    I3 = R0;
    R10 = DM(I3, M6);
    R11 = DM(I3, M6);
    R3 = LSHIFT R5 BY 16;
    R4 = DM(_dl_stctl + 4);
    R4 = LSHIFT R4 BY 24;
    R3 = R3 OR R4;
    R4 = DL_STATS_MAGIC;
    R3 = R3 OR R4;
    DM(_dk_reply) = R3;                   // the tag
    DM(_dk_reply + 4) = R10;
    DM(_dk_reply + 8) = R11;
    R3 = 1;
    DM(_dl_paged) = R3;
_dl_stadv:
    R5 = DM(_dl_stpage);
    R5 = R5 + 1;
    R3 = DL_STATS_PAGES;
    R4 = 0;
    COMP(R5, R3);
    IF GE R5 = PASS R4;
    DM(_dl_stpage) = R5;
_dl_nost:
    I2 = _dk_reply + DK_REPLY_DIAG_BYTE;  // diagnostic word j is DM(j, I2)
    R0 = DM(_dl_beat);
    R0 = PASS R0;
    IF NE JUMP _dl_zeroed;                // the first block: _dk_reply is not loaded, and not every word of it has a writer
    I3 = _dk_reply;
    LCNTR = DK_REPLY_WORDS, DO _dl_zero UNTIL LCE;
_dl_zero: DM(I3, M6) = R0;
_dl_zeroed:
    R0 = R0 + 1;
    DM(_dl_beat) = R0;
    DM(1, I2) = R0;                       // word 1
    R0 = 0x20D1A6;                        // DL_DG_MAGIC | 32 << 16
    DM(0, I2) = R0;                       // word 0
    R3 = _dv_diag;                        // 0 when core/dsp-voice is not in the image
    R3 = PASS R3;
    IF EQ JUMP _dl_novd;
    I3 = R3;
    I2 = _dk_reply + DK_REPLY_DIAG_BYTE + 8;
    // words 2 to 23 are words 0 to 21 of the sites' table: the registers, the breadcrumb, the counts and the guard's words
    LCNTR = 22, DO _dl_vdl UNTIL LCE;
        R0 = DM(I3, M6);
_dl_vdl: DM(I2, M6) = R0;
    I2 = _dk_reply + DK_REPLY_DIAG_BYTE;
    // A service file from before [dsp.reply] writes whole words into the two records it finds in words 0 and 1 of this table. This core leaves
    // them 0, as loaded, and such a file skips a record of 0.
    R3 = _dv_rec;
    I3 = R3;
    R0 = _dk_step;                        // the module step word, for the site's clear before a module call
    DM(2, I3) = R0;
_dl_novd:
    R3 = _fx_diag;                        // 0 when core/fx is not in the image
    R3 = PASS R3;
    IF EQ JUMP _dl_nofx;
    I3 = R3;
    R0 = DM(0, I3);
    DM(24, I2) = R0;                     // word 24: core/fx's `last`
    R0 = DM(4, I3);
    DM(26, I2) = R0;                     // word 26: module calls of the master route
    R0 = DM(5, I3);
    DM(27, I2) = R0;                     // word 27: module calls of the send route
    R0 = DM(1, I3);
    R4 = 0xffff;
    R0 = R0 AND R4;
    R5 = DM(2, I3);
    R5 = LSHIFT R5 BY 16;
    R0 = R0 OR R5;
    DM(28, I2) = R0;                     // word 28: faults (16 bits) | row of the last fault (byte offset + 1) << 16
    R0 = DM(3, I3);
    DM(31, I2) = R0;                     // word 31: the row switched off last (byte offset + 1)
    R3 = _fx_rec;
    I3 = R3;
    R0 = _dk_step;
    DM(2, I3) = R0;
_dl_nofx:
    R0 = DM(_dk_step);                    // the module step: the last module call of the block stored it (the sites clear it before each call)
    DM(25, I2) = R0;                      // word 25
    R3 = 0;
    DM(_dk_step) = R3;                    // a block without a module call carries 0
    // ---- the playhead: stock's word, ours only while a track is selected ----
    R5 = DM(_dk_playhead_sel);
    R5 = PASS R5;
    IF EQ JUMP _dl_phoff;
    R0 = DM(_dk_playhead);
    R4 = DM(_dk_playhead_gen);            // added in every block, also when no voice published
    R0 = R0 OR R4;
    DM(DK_REPLY_PLAYHEAD_WORD, I4) = R0;
    R5 = 2;
    DM(_dk_playhead_dirty) = R5;
    JUMP _dl_phdone;
_dl_phoff:
    R5 = DM(_dk_playhead_dirty);          // the two blocks after a selection: our word leaves both rings
    R5 = PASS R5;
    IF EQ JUMP _dl_phdone;
    DM(DK_REPLY_PLAYHEAD_WORD, I4) = R3;
    R0 = 1;
    R5 = R5 - R0;
    DM(_dk_playhead_dirty) = R5;
_dl_phdone:
    DM(_dk_playhead) = R3;                // a value that is not renewed never reaches the ColdFire twice
    DM(_dk_playhead_age) = R3;
    R0 = DM(_dk_rec);
    DM(30, I2) = R0;                      // word 30: the record of the block before
    R0 = I4;
    DM(29, I2) = R0;                      // word 29: this block's record
    DM(_dk_rec) = R0;
    // ---- the beat byte (block and fault count): the only byte of the record that every block writes ----
    R0 = DM(_dl_beat);
    R4 = DK_REPLY_BEAT_MASK;
    R0 = R0 AND R4;
    R4 = DM(17, I2);                      // word 17: the machines' guard
    R4 = FEXT R4 BY 0:16;
    R5 = DM(28, I2);                      // word 28: the effects' guard
    R5 = FEXT R5 BY 0:16;
    R4 = R4 + R5;
    R4 = LSHIFT R4 BY DK_REPLY_FAULT_SHIFT;
    R0 = R0 OR R4;
    R3 = I4;
    R4 = DK_REPLY_BEAT_DSP_BYTE;
    R3 = R3 + R4;
    I2 = R3;
    DM(0, I2) = R0 (BW);
    // ---- the targets of the services' `who` byte (DK_WHO_PUT): this record's and the one before's ----
    R0 = DM(_dk_who_at);
    R3 = I4;
    R4 = DK_REPLY_WHO_DSP_BYTE;
    R3 = R3 + R4;
    DM(_dk_who_at) = R3;
    R0 = PASS R0;
    IF EQ R0 = PASS R3;
    DM(_dk_who_at + 4) = R0;
    R0 = _dk_who_at;
    DM(_dl_slots + DK_REPLY_WHO_SLOT) = R0;
    // ---- the acknowledgement, only while a transfer is active ----
    R3 = DM(_dl_xid);
    R3 = PASS R3;
    IF EQ JUMP _dl_noack;
    I3 = _dk_reply + DK_REPLY_ACK_BYTE;
    R4 = DM(_dl_cum);                     // a0: the magic and the chunks taken
    R4 = LSHIFT R4 BY 16;
    R5 = DL_ACK_MAGIC;
    R4 = R5 OR R4;
    DM(0, I3) = R4;
    R4 = DM(_dl_status);                  // a1: xid, status, bad checks
    R4 = LSHIFT R4 BY 8;
    R4 = R3 OR R4;
    R5 = DM(_dl_nerr);
    R5 = LSHIFT R5 BY 16;
    R4 = R5 OR R4;
    DM(1, I3) = R4;
    R3 = DK_REPLY_ACK_OFF;
    R5 = DK_REPLY_ACK_ROWS;
    CALL _dl_rows;
_dl_noack:
    // ---- what was asked for goes into the rows ----
    R3 = DM(_dl_paged);
    R3 = PASS R3;
    IF EQ JUMP _dl_nopage;
    R3 = DK_REPLY_STATS_OFF;
    I3 = _dk_reply + DK_REPLY_STATS_BYTE;
    R5 = DK_REPLY_STATS_ROWS;
    CALL _dl_rows;
_dl_nopage:
    R3 = DM(_dl_asked);
    R3 = PASS R3;
    IF EQ JUMP _dl_packed;
    R3 = DK_REPLY_DIAG_OFF;
    I3 = _dk_reply + DK_REPLY_DIAG_BYTE;
    R5 = DK_REPLY_DIAG_ROWS;
    CALL _dl_rows;
_dl_packed:
    R0 = DM(_dl_svm5);
    M5 = R0;
    R0 = DM(_dl_svm6);
    M6 = R0;
    R0 = DM(_dl_svl2);
    L2 = R0;
    R0 = DM(_dl_svl3);
    L3 = R0;
    R0 = DM(_dl_sv0);
    R3 = DM(_dl_sv3);
    R4 = DM(_dl_sv4);
    R5 = DM(_dl_sv5);
    R6 = DM(_dl_sv6);
#ifdef DL_CHAIN_SLOT
    // A service hangs its own block work on this tail (slot `block_tail`, DN2): the entry is jumped to with M13 = 0, saves every register it
    // uses and ends in `JUMP _dl_chain_ret` (dsp/contract/dk_stub.inc). R10 is free here, the epilogue reloads it from the frame.
    R10 = DM(_dl_slots + DK_SLOT_BLOCK_TAIL);
    R10 = PASS R10;
    IF EQ JUMP _dl_back;
    DM(_dl_svm13) = M13;
    DM(_dl_svi12) = I12;
    M13 = 0;
    I12 = R10;
    JUMP (M13, I12);
_dl_chain_ret:
    M13 = DM(_dl_svm13);
    I12 = DM(_dl_svi12);
    JUMP _dl_back;
#else
    JUMP _dl_back;
#endif

// Packs R5 rows of the words at I3 into the record, from its byte R3 on (dk_reply.inc). One DO loop at a time: the rows count in R5.
// Clobbers R0, R3, R4, R5, I2, I3.
_dl_rows:
    R4 = I4;
    R3 = R3 + R4;
    I2 = R3;
_dl_row:
    LCNTR = DK_REPLY_WORDS_PER_ROW, DO _dl_word UNTIL LCE;
        R0 = DM(I3, M6);
        DK_REPLY_PUT(I2, R0, R3, R4);
_dl_word: MODIFY(I2, DK_REPLY_WORD_STEP) (NW);
    MODIFY(I2, DK_REPLY_ROW_STEP) (NW);         // the next row
    R5 = R5 - 1;
    IF NE JUMP _dl_row;
    RTS;

.SECTION/DM seg_dmda;
.GLOBAL _dl_xid;
.GLOBAL _dl_cum;
.GLOBAL _dl_status;
.GLOBAL _dl_nerr;
.GLOBAL _dk_step;
.VAR _dl_xid = 0;
.VAR _dl_cum = 0;
.VAR _dl_status = 0;
.VAR _dl_nerr = 0;
.VAR _dl_wbase = 0;
.VAR _dl_sv0 = 0;
.VAR _dl_sv3 = 0;
.VAR _dl_sv4 = 0;
.VAR _dl_sv5 = 0;
.VAR _dl_sv6 = 0;
.VAR _dl_svm5 = 0;
.VAR _dl_svm6 = 0;
.VAR _dl_svl2 = 0;
.VAR _dl_svl3 = 0;
#ifdef DL_CHAIN_SLOT
.VAR _dl_svm13 = 0;
.VAR _dl_svi12 = 0;
#endif
.VAR _dl_beat = 0;
.VAR _dl_asked = 0;                        // 1: this block's frame asks for the fault table
.VAR _dl_paged = 0;                        // 1: this block has a page of the stats window
.VAR _dl_stptr = 0;                        // the stats window's byte address while stats are on, else 0
.VAR _dl_stgen = -1;                       // the last clear generation seen (-1: none, the first window 3 write clears the window)
.VAR _dl_stpage = 0;                       // the page the next block sends
// Window 3: the control words (stats on, clear generation, block period, the playhead's track + 1).
.PKDATA _dl_stctl, 16;
// Our row words of the record ([dsp.reply]): the stats page, the fault table and the acknowledgement. The first block zeroes them.
.PKBSS _dk_reply, DK_REPLY_BYTES;
// The addresses DK_WHO_PUT writes: the `who` byte of this record and of the one before.
.PKDATA _dk_who_at, 8;
// The slot block (window 0 words 0 to 15): the hook sites of the image read their dispatch entry here (sdk/dsp/contract/dk_stub.inc). Zero at boot: every site takes the stock path.
.PKDATA _dl_slots, DK_SLOT_BYTES;
// The playhead (sdk/dsp/contract/dk_playhead.inc): the packed position the block's voices publish, the age (note stamp) of the voice that published it,
// the selected track + 1 (a copy of window 3 word 3), and the counter the notes take their stamps from.
.GLOBAL _dk_playhead;
.GLOBAL _dk_playhead_age;
.GLOBAL _dk_playhead_sel;
.GLOBAL _dk_playhead_serial;
.VAR _dk_playhead = 0;
.VAR _dk_playhead_age = 0;
.VAR _dk_playhead_sel = 0;
.VAR _dk_playhead_serial = 0;
.VAR _dk_playhead_gen = 0;                 // the generation of the selection, in bits 29 and 30
.VAR _dk_playhead_wire = 0;                // the last window 3 word 3
.VAR _dk_playhead_dirty = 0;               // blocks that still write 0 over our word after a selection ended
// The module step (fault table word 25): the static word that core/dyndsp exports as `_dk_step`.
.VAR _dk_step = 0;
// The previous block's record address (word 30).
.VAR _dk_rec = 0;
// The stats window: 100 words and 4 private words (zeroed by the first window 3 write, never read before it).
.PKBSS _dk_stats, 416;
