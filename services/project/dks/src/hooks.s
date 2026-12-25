| project.dks, the hooks of the stock project paths (the same code on every device that has the functions: a hook is bound only where the port file lists it). They are `.dks` hooks (`HOOKS` of the service, listed in the port file of the firmware they run on). Each runs in place of 6 or 8 bytes of a stock function: the
| setter's entry, and for the save, the paste and the two clears the exit (just before the rts). The paste and the clears are jobs of the firmware's BgWorker thread that finish their card write and
| listing refresh inside the job, so only their exit tells the service that the slot record is final; the service reads it in the UI task tick. Each
| only RECORDS into `DKRT_PROJECT_PENDING` (`dkrt_svc_project::engine::Pending`, offsets below); the service acts in its tick, in the UI task. None calls anything or waits. Each leaves by
| `jmp` to its tail (`project_t_*`, `[object.externs]` of module.toml): the displaced instructions of the site, then the rest of the stock code.
|
| Pending: +0 slot_val, +4 slot_flag, +8 save_slot, +12 save_flag (longs; a flag is written after its slot and its stamp), +16 clear bitmap and +32 paste bitmap (16 bytes each, byte slot/8, bit slot%8),
| +48 slot_stamp and +52 save_stamp (longs: the live project's stamp at that moment of the setter and of the save exit; 0 when the project is not there yet),
| +56 start_slot, +60 start_flag and +64 start_stamp (the save entry), +68 save_name and +84 start_name (16 bytes each: the live project's name of the same moment as the stamp).
| Registers (tools/coldfire/liveness.py, strict): every routine saves the registers it uses and the condition codes: strict liveness proves none of them dead (it assumes all live at a return and
| at a call), and a few instructions cost less than a wrong assumption.

    .text
    .balignw 4, 0x4e71

| Set bit D1 (a slot 0 to 127) of the bitmap at \base. D0 and A1 are scratch.
    .macro project_set_bit base
    move.l  %d1,%d0
    lsr.l   #3,%d0
    lea     \base,%a1
    adda.l  %d0,%a1
    moveq   #7,%d0
    and.l   %d1,%d0
    bset.b  %d0,(%a1)
    .endm

| Save D0, D1, D2, A0, A1 and the condition codes in a 24 byte frame, and give them back.
    .macro project_save
    lea     -24(%sp),%sp
    movem.l %d0/%d1/%d2/%a0/%a1,(%sp)
    move.w  %sr,%d0                     | the low byte is the condition codes (move from CCR is not in this ISA)
    move.l  %d0,20(%sp)
    .endm
    .macro project_restore
    move.l  20(%sp),%d0
    move.w  %d0,%ccr
    movem.l (%sp),%d0/%d1/%d2/%a0/%a1
    lea     24(%sp),%sp
    .endm

| The live project's data, its save stamp and its name (16 bytes). `*(*project_ptr + 0x10)` is what `Value<project_t>::vfunc_10` returns (`return *(this + 0x10)`); the stamp is the
| word the stamp writer sets (finding 229); the name is where the name writer copies 16 bytes (`data + 0xc`, DT2 1.17 0x40042140, DN2 1.12 0x4003e800, ST 1.42 0x400188c2 [V]),
| which the menu rename calls for the current project (finding 110).
    .equ PROJECT_DATA, 0x10
    .equ PROJECT_STAMP, 0x8
    .equ PROJECT_NAME, 0xc

| A0 = the live project's data, or 0 when a pointer on the way is null. Uses D0 and A0 (saved by `project_save`).
    .macro project_data
    movea.l project_project_ptr,%a0
    move.l  %a0,%d0
    beq.b   9f
    movea.l PROJECT_DATA(%a0),%a0
9:
    .endm

| D0 = the live project's stamp, 0 when the project is not there yet.
    .macro project_stamp
    project_data
    move.l  %a0,%d0
    beq.b   9f
    move.l  PROJECT_STAMP(%a0),%d0
9:
    .endm

| D0 = the live project's stamp and 16 bytes at \name its name, both 0 when the project is not there yet: one read of one moment. Uses A1 too.
    .macro project_stamp_and_name name
    lea     \name,%a1
    project_data
    move.l  %a0,%d0
    beq.b   8f
    move.l  PROJECT_NAME(%a0),(%a1)+
    move.l  PROJECT_NAME+4(%a0),(%a1)+
    move.l  PROJECT_NAME+8(%a0),(%a1)+
    move.l  PROJECT_NAME+12(%a0),(%a1)+
    move.l  PROJECT_STAMP(%a0),%d0
    bra.b   9f
8:  clr.l   (%a1)+
    clr.l   (%a1)+
    clr.l   (%a1)+
    clr.l   (%a1)+
9:
    .endm

| The slot setter `void set(int slot)` (sites and check values: ports/fw/project.toml). 4(sp) = slot (-1: no project). It records the slot and the live stamp of that moment: the setter is the last
| write of a load of the card, so the pair is the loaded project's. The call with the slot that is current is recorded too: the stock setter ignores it, the service does not.
    .globl project_hook_slot
project_hook_slot:
    project_save
    move.l  28(%sp),%d1                 | 4 + 24 of the frame
    move.l  %d1,DKRT_PROJECT_PENDING
    project_stamp
    move.l  %d0,DKRT_PROJECT_PENDING+48
    moveq   #1,%d1
    move.l  %d1,DKRT_PROJECT_PENDING+4
    project_restore
    jmp     project_t_slot

| The entry of the save `int save(Project *, int slot, progress)`: 8(sp) = slot. Only a slot 0 to 127 is recorded, with the live stamp and name of this moment (a load saves the mirror,
| slot 0x80, after it has set the new stamp: that save is not the user's). Stock reads the kits from RAM during the save, so this is the moment the parts are asked.
    .globl project_hook_start
project_hook_start:
    project_save
    move.l  32(%sp),%d1                 | 8 + 24 of the frame
    cmpi.l  #127,%d1
    bhi.b   1f
    move.l  %d1,DKRT_PROJECT_PENDING+56
    project_stamp_and_name DKRT_PROJECT_PENDING+84
    move.l  %d0,DKRT_PROJECT_PENDING+64
    moveq   #1,%d1
    move.l  %d1,DKRT_PROJECT_PENDING+60
1:  project_restore
    jmp     project_t_start

| The save exit, before the rts of the save. D0.b is nonzero when the card write succeeded, D3 = the slot (0x80 on the mirror save). Only a
| successful save of a slot 0 to 127 is recorded. D0 and D3 are untouched.
    .globl project_hook_save
project_hook_save:
    project_save
    tst.b   3(%sp)                      | the saved D0 (D0 itself now holds the condition codes); its low byte is at +3
    beq.b   1f
    cmpi.l  #127,%d3
    bhi.b   1f
    move.l  %d3,DKRT_PROJECT_PENDING+8
    project_stamp_and_name DKRT_PROJECT_PENDING+68
    move.l  %d0,DKRT_PROJECT_PENDING+52
    moveq   #1,%d1
    move.l  %d1,DKRT_PROJECT_PENDING+12
1:  project_restore
    jmp     project_t_save

| The exit of the clear callback of one project, after the card write and the listing refresh. SP is the entry SP - 0x38 (+ 24 of the frame here), so the job
| (the entry's 4(SP)) is at 0x3c(SP) and the slot is **job. The stock function always returns 1; the slot is recorded whatever the card write did.
    .globl project_hook_clear_one
project_hook_clear_one:
    project_save
    movea.l 84(%sp),%a0                 | 0x3c + 24
    movea.l (%a0),%a0
    move.l  (%a0),%d1
    cmpi.l  #127,%d1
    bhi.b   1f
    project_set_bit DKRT_PROJECT_PENDING+16
1:  project_restore
    jmp     project_t_clear_one

| The exit of the clear callback of several projects. SP is the entry SP - 0x34, so the job is at 0x38(SP) (80 here). **job is a vector of 32-bit slots (begin
| at +0, end at +4), read again here: the stock loop has left A2 and D5 at its end. Every slot is recorded whatever the result in D0.b. At most 129 entries are read
| (a vector that is longer, or ends before it begins, is left alone).
    .globl project_hook_clear_many
project_hook_clear_many:
    project_save
    movea.l 80(%sp),%a0                 | 0x38 + 24
    movea.l (%a0),%a0
    movea.l (%a0),%a0
    move.l  4(%a0),%d2
    movea.l (%a0),%a0
    move.l  %d2,%d1
    sub.l   %a0,%d1
    cmpi.l  #516,%d1
    bhi.b   9f
2:  cmp.l   %a0,%d2
    bls.b   9f
    move.l  (%a0)+,%d1
    cmpi.l  #127,%d1
    bhi.b   2b
    project_set_bit DKRT_PROJECT_PENDING+16
    bra.b   2b
9:  project_restore
    jmp     project_t_clear_many

| The paste exit, before the rts: D0.b is nonzero when the copy reached the card write (the write call's own result is discarded and not returned), D6 = the destination slot (also 12(A6)). A paste that did not reach the card write records nothing. D0 and D6 are untouched.
    .globl project_hook_paste
project_hook_paste:
    project_save
    tst.b   3(%sp)                      | the saved D0 (D0 itself now holds the condition codes); its low byte is at +3
    beq.b   1f
    move.l  %d6,%d1
    cmpi.l  #127,%d1
    bhi.b   1f
    project_set_bit DKRT_PROJECT_PENDING+32
1:  project_restore
    jmp     project_t_paste
