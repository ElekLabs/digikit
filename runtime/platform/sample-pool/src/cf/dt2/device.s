| core/sample-pool on the Digitakt II: the device's numbers for pool.c.
| They come from [adapter.sample_pool] of devices/digitakt-ii.toml, through build/gen/sample-pool-dt2.inc (`patchkit gen`).

    .include "sample-pool-dt2.inc"
    .include "device-dt2.inc"

    .section .rodata
    .balign 4
    .globl sp_dev_slot_floor
sp_dev_slot_floor:
    .long   SP_SLOT_FLOOR

| The live kit's pointer, the byte offset of Sound 0 in the kit and the stride of a Sound ([fx] of the device file), then a spare word.
    .globl sp_kit_layout
sp_kit_layout:
    .long   FX_KIT_PTR, FX_SOUND_OFF, FX_SOUND_STRIDE, 0
