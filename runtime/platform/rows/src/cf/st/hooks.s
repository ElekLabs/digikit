| core/rows on the peer-CPU device: the hooks of the readers that index a table by machine id and have no bound of their own to raise (ports/fw/machine.toml; the bounds of the others are patched in module.toml).
|
| (The machine descriptor reader FUN_4007ba62(type) needs no hook here: the dispatch hook of this module answers every type from machines.first on from its registry row, at the reader's entry.)
| mf_gain_index hook before `lea gain_table,A0` of FUN_40097b08(id, sample): d0 = id. The table has one long for each stock type: an id past it reads entry 0 (no stock gain).
| mf_track_type_store  hook (replace) at `move.b (A1),(0,A0,D2*1); move.l D2,D0` of FUN_400a313c: the tracks below MACHINE_TRACKS take any type byte, the others never a signed byte of _ts_first (the first run-time type) or more: the
|              store is skipped (the track keeps its type; a stock type is no better guess).
| mf_kit_sound  hook (replace) at the kit loader's call of the sound loader (`move.l D4,-(SP); move.l D3,-(SP); jsr (A4)` of FUN_400a76a8): d2 = the track, d3 = the sound. The call runs as before; a
|              sound with a run-time type on a track of MACHINE_TRACKS or more answers 0 (not loaded), and the loop gives that track its stock sound. The two arguments stay on the stack for the firmware.
    .include "device-st.inc"
    .text

    .globl mf_gain_index
mf_gain_index:
    cmpi.l  #_gn_stock,%d0
    bcs.s   1f
    moveq   #0,%d0
1:  jmp     _gn_tail

    .globl mf_track_type_store
mf_track_type_store:
    move.b  (%a1),%d0
    cmpi.l  #MACHINE_TRACKS,%d2
    bcs.s   1f
    ext.w   %d0
    ext.l   %d0
    cmpi.l  #_ts_first,%d0
    bge.s   2f
1:  move.b  %d0,(0,%a0,%d2*1)
2:  move.l  %d2,%d0
    jmp     _ts_return

    .globl mf_kit_sound
mf_kit_sound:
    move.l  %d4,-(%sp)
    move.l  %d3,-(%sp)
    jsr     (%a4)
    cmpi.l  #MACHINE_TRACKS,%d2
    bcs.s   1f
    movea.l %d3,%a0
    mvs.b   (0xa2,%a0),%d1
    cmpi.l  #_ts_first,%d1
    blt.s   1f
    moveq   #0,%d0
1:  jmp     _ks_return
