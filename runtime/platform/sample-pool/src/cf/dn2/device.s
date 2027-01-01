| core/sample-pool on the Digitone II, ColdFire: the table `sample_port_info` that tells the samples service this image has the flashed part
| of its DDR pool, and the range the pool owns. Magic 'DKSO', version 1, then the range from [adapter.sample_pool] of
| devices/digitone-ii.toml (build/gen/sample-pool-dn2.inc, `patchkit gen`).

    .include "sample-pool-dn2.inc"

    .section .rodata
    .balign 4
    .globl sample_port_info
sample_port_info:
    .long   0x444b534f
    .long   1
    .long   SP_DDR_BASE
    .long   SP_DDR_BYTES
