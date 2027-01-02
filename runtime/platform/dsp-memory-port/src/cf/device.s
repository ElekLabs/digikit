| core/dsp-memory-port, ColdFire: the table `memory_port_info` that tells the samples service this image has the flashed road into the
| DSP's memory, and the range of that memory. Magic 'DKMP', version 1, then the base and bytes of [adapter.sample_pool] ddr_base and
| ddr_bytes of devices/digitone-ii.toml (build/gen/dsp-memory-dn2.inc, `patchkit gen`).

    .include "dsp-memory-dn2.inc"

    .section .rodata
    .balign 4
    .globl memory_port_info
memory_port_info:
    .long   0x444b4d50
    .long   1
    .long   DSP_MEMORY_BASE
    .long   DSP_MEMORY_BYTES
