// The LP0 receive port of the DSP's memory on the Digitone II: the block that the flashed part (core/dsp-memory-port, boot-window.s) keeps
// and the page receiver (loaded from the card) works on. It outlives the service: a receiver loaded later finds the port open and goes on
// from the counters here. The flashed object names each word; the receiver imports only `_memory_port_block` and adds these byte offsets.
#ifndef DK_MEMORY_PORT_INC
#define DK_MEMORY_PORT_INC
#define DK_MEMORY_LINK_STATE 4
#define DK_MEMORY_BUFFER 8
#define DK_MEMORY_BOOT_STATUS 12
#define DK_MEMORY_STATUS 16
#define DK_MEMORY_ERROR 20
#define DK_MEMORY_ERROR_COUNT 24
#define DK_MEMORY_RECEIVED 28
#define DK_MEMORY_LAST_TAG 32
#define DK_MEMORY_HANDLE 36
// 1 once the port was opened and the flashed callback registered: once a boot.
#define DK_MEMORY_OPENED 40
// 1 while a receive is submitted: a receiver that starts submits one only when none is.
#define DK_MEMORY_ARMED 44
// The memory of this core, fixed at its build: its first NW32 word address and its 4 KiB pages.
#define DK_MEMORY_BASE 48
#define DK_MEMORY_PAGE_COUNT 52
#endif
