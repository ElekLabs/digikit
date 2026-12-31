| machines.dks on the Digitakt II (1.17): the ColdFire routines the service's hooks run. The dispatch is the image's (`runtime/platform/rows/src/cf/type-dispatch-dt2.s`).
|
| Each hook is entered by a `jmp.l` that the runtime writes at its firmware site (a hook of a service is raw: no trampoline). The routine takes the whole
| control flow of the site and ends in the stock code either by `jmp dk_tail_<hash of the hook>` (the displaced instructions of the site as in the user's firmware, made by
| the port file) or, when a branch is among them, by `jmp mf_x_*` to an exit that the hook declares in `ports/fw` (`exits`; `dk_exit_<hash>_<n>`, an absolute address the port file resolves:
| the jump changes no register or flag). The aliases `mf_x_*`, `mf_spt` are the `[object.externs]` of module.toml.
| `DKRT_MF_TAB` holds the registry words of the image's `rows_info` (core/rows), bound by `start` (`image_table.rs`); its words give the registry rows and counts and the address of the slot map. Offsets T_* below; the same layout is in hooks-dn2.s and in `image.rs`.
|
| Hook convention: registers the stock site frees are scratch (`ports/fw/machine.toml` lists them per hook); everything else a routine saves.
| The image keeps the dispatch hook (`mf_dispatch` of core/rows: it answers a type of the registry with its row).

    .text
    .balignw 4, 0x4e71

| row layout (bytes), the field order of core/rows' [[registry.field]]
    .equ O_CLONE,  44
    .equ ROWSIZE,  64


| the table (byte offsets of the words of DKRT_MF_TAB; `image.rs` has the same layout)
    .equ T_FIRST, 12
    .equ T_COUNT, 16
    .equ T_ROWS, 24
    .equ T_SLOTMAP, 28

| mfd_row: d0 = index k (< count) -> a0 = &machines.rows[k]. Preserves every other register (not the flags).
mfd_row:
    move.l  %d1,-(%sp)
    move.l  #ROWSIZE,%d1
    muls.l  %d0,%d1
    add.l   DKRT_MF_TAB+T_ROWS,%d1
    movea.l %d1,%a0
    move.l  (%sp)+,%d1
    rts

| clone.5 is the masked test `(type & ~2) == 4` (types 4 and 6): d0 becomes the clone_of of an added type before the stock mask. Site (12 bytes): the test itself,
| `moveq #-3,D1; and.l D1,D0; moveq #4,D1; cmp.l D0,D1; beq.w T`. It continues at T (the table word EQ) when equal, else behind the site.
    .globl mf_clone5
mf_clone5:
    move.l  %a0,-(%sp)
    move.l  %d0,%d1
    sub.l   DKRT_MF_TAB+T_FIRST,%d0
    cmp.l   DKRT_MF_TAB+T_COUNT,%d0
    bcc.s   1f
    bsr.w   mfd_row
    move.l  O_CLONE(%a0),%d1
1:  move.l  %d1,%d0
    movea.l (%sp)+,%a0
    moveq   #-3,%d1                     | the stock test
    and.l   %d1,%d0
    moveq   #4,%d1
    cmp.l   %d0,%d1
    bne.s   2f
    jmp     mf_x_c5_eq
2:  jmp     mf_x_c5_ne

| ---- words 29 and 30: the two places of the frame builder (the vector-191 handler) that ask whether the sample number is to be split into them, and rebuilt from them.
| A track whose machine has parameters on the words (`DKRT_NATIVE_WORDS`, one entry for each run-time type) answers 0, every other track what the stock test (a3) answers.
| Site (6 bytes): `move.l Dn,-(sp); jsr (a3); addq.l #4,sp`; d0 is the result, d0/d1/a0/a1 are free (the site is a call). An interrupt site: no call but the stock one.
| The type is the sound's own: the frame builder's copy of it holds stock types only. The sound is the one the copy names (a sound lock), else the kit's.
    .equ    KIT_SOUNDS, 8           | the sound pointers behind the kit pointer
    .equ    KIT_SOUND, 0x34         | the first sound in the kit
    .equ    SOUND_STRIDE, 0x450
    .equ    SOUND_TYPE, 0xa2
    .macro native_gate track, done
    move.l  \track,%d1
    lea     mf_frame_kit,%a0
    move.l  KIT_SOUNDS(%a0,%d1.l*4),%d0
    bne.s   2f
    tst.l   (%a0)
    beq.s   1f
    movea.l (%a0),%a0
    mulu.w  #SOUND_STRIDE,%d1
    lea     KIT_SOUND(%a0,%d1.l),%a0
    bra.s   3f
2:  movea.l %d0,%a0
3:  mvs.b   SOUND_TYPE(%a0),%d0
    bsr.w   mfn_codes
    beq.s   1f
    clr.l   %d0
    jmp     \done
1:  move.l  \track,-(%sp)
    jsr     (%a3)
    addq.l  #4,%sp
    jmp     \done
    .endm

| mfn_codes: d0 = a machine type -> d1 = its entry of `DKRT_NATIVE_WORDS` (the codes on the two words, 0 for none; the flags say which). Preserves every other register.
    .equ    N_FIRST, 0              | the table: the type of the first entry, the number of entries, the first word, the entries
    .equ    N_COUNT, 4
    .equ    N_WORD, 8               | the first of the two words
    .equ    N_CODES, 12
mfn_codes:
    move.l  %a1,-(%sp)
    lea     DKRT_NATIVE_WORDS,%a1
    move.l  %d0,%d1
    sub.l   N_FIRST(%a1),%d1
    cmp.l   N_COUNT(%a1),%d1
    bcs.s   1f
    moveq   #0,%d1
    bra.s   2f
1:  move.l  N_CODES(%a1,%d1.l*4),%d1
2:  movea.l (%sp)+,%a1
    tst.l   %d1
    rts

    .globl mf_sample_split
mf_sample_split:
    native_gate %d7, mf_x_split

    .globl mf_sample_join
mf_sample_join:
    native_gate %d6, mf_x_join

| ---- type argument of the parameter mapping: `FUN(index, type, filter)` answers the parameter code of a (mirror index 25..34, machine type) pair. For an added type:
| the slots with a descriptor field answer with the entry's field, the two without (29, 30: MANUAL SLICE's Sample Bank / Slot rows, which the stock map holds for its
| owner but no descriptor lists) answer as the clone does (the stack argument is replaced by the clone's type, then the stock code runs); every other index runs the
| stock code. Site (8 bytes): `move.l 0x10(sp),D0; movea.l 0x14(sp),A1` in the middle of the function; a0 = index, d1 live; d0, a1 are reloaded, d2 and a2 are saved by
| the function (they are saved here too).
    .globl mf_typearg
mf_typearg:
    move.l  0x10(%sp),%d0
    sub.l   DKRT_MF_TAB+T_FIRST,%d0
    cmp.l   DKRT_MF_TAB+T_COUNT,%d0
    bcc.s   9f
    lea     -16(%sp),%sp
    movem.l %d1-%d2/%a0/%a2,(%sp)
    move.l  %a0,%d2
    subi.l  #25,%d2
    cmpi.l  #9,%d2
    bhi.s   7f
    lsl.l   #2,%d2
    movea.l DKRT_MF_TAB+T_SLOTMAP,%a2
    move.l  (%a2,%d2.l),%d2
    bpl.s   5f
    bsr.w   mfn_word_code           | d1 = the code of the machine's parameter on this word, 0 for none
    tst.l   %d1
    beq.s   6f
    move.l  %d1,%d0
    movem.l (%sp),%d1-%d2/%a0/%a2   | (d1 and a0 are live at the site)
    lea     16(%sp),%sp
    jmp     mf_x_typearg
5:  bsr.w   mfd_row
    move.l  (%a0,%d2.l),%d0
    movem.l (%sp),%d1-%d2/%a0/%a2
    lea     16(%sp),%sp
    jmp     mf_x_typearg                | the second exit of the stock code, with d0 = the field
6:  bsr.w   mfd_row
    move.l  O_CLONE(%a0),%d0
    movem.l (%sp),%d1-%d2/%a0/%a2
    lea     16(%sp),%sp
    move.l  %d0,0x10(%sp)
    bra.s   9f
7:  movem.l (%sp),%d1-%d2/%a0/%a2
    lea     16(%sp),%sp
9:  jmp     dk_tail_09514a38            | the stock instructions of the site, copied by the runtime from the port file, and on

| mfn_word_code: d0 = index k (< count), a0 = the mirror index (one of the two words) -> d1 = the parameter code on that word of type k, 0 for none. Preserves every other register.
mfn_word_code:
    move.l  %d0,-(%sp)
    add.l   DKRT_MF_TAB+T_FIRST,%d0
    bsr.w   mfn_codes               | the code of the first word in the high half, of the second in the low half
    move.l  (%sp)+,%d0
    cmpa.l  DKRT_NATIVE_WORDS+N_WORD,%a0
    bne.s   1f
    swap    %d1
1:  andi.l  #0xffff,%d1
    rts

| ---- SRC page count (docs/findings/50). The page list of a `ParameterPageView` is a vector of 4-byte entries at view+0x7c (begin) and view+0x80 (end); the current page is
| view+0x90. `SourcePageView` has two entries (the knob page and the sample view). An added machine has ONE SRC page: at the start of `SourcePageView::vfunc_4` the vector is cut
| to SRC_PAGES entries and the page index is 0 when the track's type is an added one, and a stock type gets its two entries back. Site (8 bytes, the first test of the
| function): `tst.l 0x90(A2); beq.w T`; a2 = the view, d2 = the draw context. T (table word SP_ALT) is the knob-page branch; the stock path goes on at site + 8
| (SP_STOCK). SPT is `FUN_4005f6bc` (the type as a signed long, -1 without a track). d0, d1, a0, a1 are free at the site.
    .equ    SRC_PAGES,  1
    .equ    SRC_STOCK,  2           | entries of the stock vector
    .globl mf_srcpage
mf_srcpage:
    move.l  %a2,-(%sp)
    jsr     mf_spt
    addq.l  #4,%sp
    cmp.l   DKRT_MF_TAB+T_FIRST,%d0
    blt.s   1f
    move.l  #SRC_PAGES,-(%sp)
    move.l  %d0,-(%sp)
    jsr     dks_native_page_count
    addq.l  #8,%sp
    move.l  %d0,%d1
    lsl.l   #2,%d1
    add.l   0x7c(%a2),%d1
    move.l  %d1,0x80(%a2)            | existing capacity is two entries; no allocation or vector growth
    cmp.l   0x90(%a2),%d0
    bhi.s   4f
    clr.l   0x90(%a2)
4:  jmp     mf_x_sp_alt
1:  move.l  0x80(%a2),%d0           | any other type: the stock vector again if an added type cut it
    sub.l   0x7c(%a2),%d0
    subq.l  #4 * SRC_PAGES,%d0
    bne.s   2f
    move.l  0x7c(%a2),%d1
    addi.l  #4 * SRC_STOCK,%d1
    move.l  %d1,0x80(%a2)
2:  tst.l   0x90(%a2)
    beq.w   3f
    jmp     mf_x_sp_stock
3:  jmp     mf_x_sp_alt
